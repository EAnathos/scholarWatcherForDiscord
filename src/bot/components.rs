//! Buttons and modals of the keyword manager and the API key form.

use anyhow::{Result, bail};
use poise::serenity_prelude::{
    self as serenity, ActionRowComponent, ComponentInteraction, CreateActionRow, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, EditInteractionResponse, InputTextStyle,
    ModalInteraction,
};

use super::custom_id::CustomId;
use super::{Data, embeds};
use crate::db::{Guild, WatchChannel};
use crate::i18n::{t, tr};

const KEYWORD_INPUT: &str = "kw_value";
const POSITION_INPUT: &str = "kw_id";
const API_KEY_INPUT: &str = "apikey_value";
const KEYWORD_LEN: std::ops::RangeInclusive<usize> = 2..=200;

pub async fn handle_component(ctx: &serenity::Context, data: &Data, interaction: &ComponentInteraction) -> Result<()> {
    let Ok(custom_id) = interaction.data.custom_id.parse::<CustomId>() else { return Ok(()) };
    let guild = load_guild(data, interaction.guild_id).await?;
    let lang = &guild.language;

    let response = match custom_id {
        CustomId::AddKeyword { watch_channel_id } => {
            let input = CreateInputText::new(
                InputTextStyle::Short,
                t(lang, "commands.keywords.add.input_label"),
                KEYWORD_INPUT,
            )
            .placeholder(t(lang, "commands.keywords.add.input_placeholder"))
            .required(true)
            .min_length(*KEYWORD_LEN.start() as u16)
            .max_length(*KEYWORD_LEN.end() as u16);
            modal(CustomId::AddKeywordModal { watch_channel_id }, t(lang, "commands.keywords.add.modal_title"), input)
        }
        CustomId::RemoveKeyword { watch_channel_id } => {
            let input = CreateInputText::new(
                InputTextStyle::Short,
                t(lang, "commands.keywords.remove.input_label"),
                POSITION_INPUT,
            )
            .placeholder(t(lang, "commands.keywords.remove.input_placeholder"))
            .required(true)
            .min_length(1)
            .max_length(10);
            modal(
                CustomId::RemoveKeywordModal { watch_channel_id },
                t(lang, "commands.keywords.remove.modal_title"),
                input,
            )
        }
        CustomId::KeywordPage { watch_channel_id, page } => {
            let channel = watch_channel(data, &guild, watch_channel_id).await?;
            let page = data.db.keyword_page(channel.id, page).await?;
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(embeds::keywords(&page, lang, Some(&channel.channel_id)))
                    .components(embeds::keyword_buttons(&page, lang, channel.id)),
            )
        }
        _ => return Ok(()),
    };

    interaction.create_response(ctx, response).await?;
    Ok(())
}

pub async fn handle_modal(ctx: &serenity::Context, data: &Data, interaction: &ModalInteraction) -> Result<()> {
    let Ok(custom_id) = interaction.data.custom_id.parse::<CustomId>() else { return Ok(()) };
    let guild = load_guild(data, interaction.guild_id).await?;
    let lang = &guild.language;

    let (content, channel) = match custom_id {
        CustomId::AddKeywordModal { watch_channel_id } => {
            let channel = watch_channel(data, &guild, watch_channel_id).await?;
            let value = input_value(interaction, KEYWORD_INPUT);
            let content = if !KEYWORD_LEN.contains(&value.chars().count()) {
                t(lang, "commands.keywords.add.invalid")
            } else if data.db.add_keyword(channel.id, &value).await? {
                tr(lang, "commands.keywords.add.success", &[("keyword", &value)])
            } else {
                tr(lang, "commands.keywords.add.duplicate", &[("keyword", &value)])
            };
            (content, channel)
        }
        CustomId::RemoveKeywordModal { watch_channel_id } => {
            let channel = watch_channel(data, &guild, watch_channel_id).await?;
            let raw = input_value(interaction, POSITION_INPUT);
            let content = match raw.parse::<i64>() {
                Ok(position) if position >= 1 => {
                    let key = if data.db.remove_keyword_at(channel.id, position).await? {
                        "commands.keywords.remove.success"
                    } else {
                        "commands.keywords.remove.not_found"
                    };
                    tr(lang, key, &[("id", &position.to_string())])
                }
                _ => t(lang, "commands.keywords.remove.invalid"),
            };
            (content, channel)
        }
        CustomId::ApiKeyModal => return save_api_key(ctx, data, interaction, &guild).await,
        _ => return Ok(()),
    };

    // Answer with the refreshed list so the change is visible right away.
    let page = data.db.keyword_page(channel.id, 1).await?;
    let message = CreateInteractionResponseMessage::new()
        .content(content)
        .embed(embeds::keywords(&page, lang, None))
        .ephemeral(true);
    interaction.create_response(ctx, CreateInteractionResponse::Message(message)).await?;
    Ok(())
}

/// Validates the submitted key against SerpApi before storing it encrypted.
async fn save_api_key(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
    guild: &Guild,
) -> Result<()> {
    let lang = &guild.language;
    let api_key = input_value(interaction, API_KEY_INPUT);
    interaction
        .create_response(ctx, CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new().ephemeral(true)))
        .await?;

    let valid = data.serpapi().account(&api_key).await.is_some_and(|account| account.plan_name.is_some());
    let content = if valid {
        data.db.set_serpapi_key(&guild.id, &data.crypto.encrypt(&api_key)?).await?;
        tracing::info!(guild_id = %guild.id, "SerpApi key validated and saved");
        t(lang, "commands.watch.apikey.success")
    } else {
        tracing::warn!(guild_id = %guild.id, "Invalid SerpApi key submitted");
        t(lang, "commands.watch.apikey.invalid")
    };
    interaction.edit_response(ctx, EditInteractionResponse::new().content(content)).await?;
    Ok(())
}

/// Ephemeral generic error, as a first response or a follow-up.
pub async fn report_error(ctx: &serenity::Context, data: &Data, interaction: &serenity::Interaction) {
    let lang = super::guild_lang(data, interaction.guild_id()).await;
    let message = CreateInteractionResponseMessage::new().content(t(&lang, "errors.generic")).ephemeral(true);
    let followup =
        serenity::CreateInteractionResponseFollowup::new().content(t(&lang, "errors.generic")).ephemeral(true);

    let result = match interaction {
        serenity::Interaction::Component(i) => {
            match i.create_response(ctx, CreateInteractionResponse::Message(message)).await {
                Ok(()) => Ok(()),
                Err(_) => i.create_followup(ctx, followup).await.map(|_| ()),
            }
        }
        serenity::Interaction::Modal(i) => {
            match i.create_response(ctx, CreateInteractionResponse::Message(message)).await {
                Ok(()) => Ok(()),
                Err(_) => i.create_followup(ctx, followup).await.map(|_| ()),
            }
        }
        _ => Ok(()),
    };
    if let Err(error) = result {
        tracing::warn!(%error, "Could not report interaction error");
    }
}

fn modal(custom_id: CustomId, title: String, input: CreateInputText) -> CreateInteractionResponse {
    CreateInteractionResponse::Modal(
        CreateModal::new(custom_id.to_string(), title).components(vec![CreateActionRow::InputText(input)]),
    )
}

fn input_value(interaction: &ModalInteraction, input_id: &str) -> String {
    interaction
        .data
        .components
        .iter()
        .flat_map(|row| &row.components)
        .find_map(|component| match component {
            ActionRowComponent::InputText(input) if input.custom_id == input_id => input.value.clone(),
            _ => None,
        })
        .unwrap_or_default()
        .trim()
        .to_owned()
}

async fn load_guild(data: &Data, guild_id: Option<serenity::GuildId>) -> Result<Guild> {
    let Some(guild_id) = guild_id else { bail!("interaction outside a guild") };
    data.db.get_or_create_guild(&guild_id.to_string()).await
}

/// Resolves a watch channel from a custom ID, refusing IDs from another guild.
async fn watch_channel(data: &Data, guild: &Guild, watch_channel_id: i32) -> Result<WatchChannel> {
    match data.db.get_watch_channel_by_id(&guild.id, watch_channel_id).await? {
        Some(channel) => Ok(channel),
        None => bail!("watch channel {watch_channel_id} not found in guild {}", guild.id),
    }
}

//! Typed `custom_id` of buttons and modals, encoded as `action:arg:arg`.

use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomId {
    AddKeyword { watch_channel_id: i32 },
    RemoveKeyword { watch_channel_id: i32 },
    KeywordPage { watch_channel_id: i32, page: i64 },
    AddKeywordModal { watch_channel_id: i32 },
    RemoveKeywordModal { watch_channel_id: i32 },
    ApiKeyModal,
}

impl fmt::Display for CustomId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AddKeyword { watch_channel_id } => write!(f, "kw_add:{watch_channel_id}"),
            Self::RemoveKeyword { watch_channel_id } => write!(f, "kw_remove:{watch_channel_id}"),
            Self::KeywordPage { watch_channel_id, page } => write!(f, "kw_page:{watch_channel_id}:{page}"),
            Self::AddKeywordModal { watch_channel_id } => write!(f, "kw_add_modal:{watch_channel_id}"),
            Self::RemoveKeywordModal { watch_channel_id } => write!(f, "kw_remove_modal:{watch_channel_id}"),
            Self::ApiKeyModal => f.write_str("apikey_set_modal"),
        }
    }
}

impl FromStr for CustomId {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        let parts: Vec<&str> = s.split(':').collect();
        let watch_channel_id = || arg(&parts, 1);

        Ok(match parts[0] {
            "kw_add" => Self::AddKeyword { watch_channel_id: watch_channel_id()? },
            "kw_remove" => Self::RemoveKeyword { watch_channel_id: watch_channel_id()? },
            "kw_page" => Self::KeywordPage { watch_channel_id: watch_channel_id()?, page: arg(&parts, 2)? },
            "kw_add_modal" => Self::AddKeywordModal { watch_channel_id: watch_channel_id()? },
            "kw_remove_modal" => Self::RemoveKeywordModal { watch_channel_id: watch_channel_id()? },
            "apikey_set_modal" => Self::ApiKeyModal,
            _ => return Err(()),
        })
    }
}

fn arg<T: FromStr>(parts: &[&str], index: usize) -> Result<T, ()> {
    parts.get(index).and_then(|p| p.parse().ok()).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips() {
        for id in [
            CustomId::AddKeyword { watch_channel_id: 3 },
            CustomId::RemoveKeyword { watch_channel_id: 3 },
            CustomId::KeywordPage { watch_channel_id: 3, page: 2 },
            CustomId::AddKeywordModal { watch_channel_id: 3 },
            CustomId::RemoveKeywordModal { watch_channel_id: 3 },
            CustomId::ApiKeyModal,
        ] {
            assert_eq!(id.to_string().parse(), Ok(id));
        }
    }

    #[test]
    fn rejects_unknown_or_malformed() {
        assert!("nope:1".parse::<CustomId>().is_err());
        assert!("kw_add".parse::<CustomId>().is_err());
        assert!("kw_add:abc".parse::<CustomId>().is_err());
        assert!("kw_page:1".parse::<CustomId>().is_err());
    }
}

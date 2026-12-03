//! Publication sources. Adding one means adding a [`SourceKind`] variant, a
//! module implementing [`Source`], and a field in [`Sources`]; the compiler
//! points at every `match` to update.

mod antcat;
mod serpapi;

use std::fmt;
use std::str::FromStr;

use anyhow::Result;

pub use antcat::AntCat;
pub use serpapi::{SerpApi, SerpApiAccount};

use crate::db::{Guild, NewArticle};

pub trait Source {
    /// Searches new publications for a guild. Sources that are not keyword-based
    /// (e.g. AntCat) may ignore `keywords`.
    async fn search(&self, guild: &Guild, keywords: &[String]) -> Result<Vec<NewArticle>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, poise::ChoiceParameter)]
pub enum SourceKind {
    #[name = "serpapi"]
    SerpApi,
    #[name = "antcat"]
    AntCat,
}

impl SourceKind {
    pub const ALL: [Self; 2] = [Self::SerpApi, Self::AntCat];

    /// Identifier stored in the database and shown to users.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SerpApi => "serpapi",
            Self::AntCat => "antcat",
        }
    }
}

impl fmt::Display for SourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SourceKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL.into_iter().find(|k| k.as_str() == s).ok_or_else(|| format!("unknown source: {s}"))
    }
}

pub struct Sources {
    pub serpapi: SerpApi,
    pub antcat: AntCat,
}

impl Sources {
    pub async fn search(&self, kind: SourceKind, guild: &Guild, keywords: &[String]) -> Result<Vec<NewArticle>> {
        match kind {
            SourceKind::SerpApi => self.serpapi.search(guild, keywords).await,
            SourceKind::AntCat => self.antcat.search(guild, keywords).await,
        }
    }
}

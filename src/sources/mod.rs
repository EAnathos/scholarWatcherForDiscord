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
    /// Searches new publications for a guild. Sources whose
    /// [`SourceKind::uses_keywords`] is false receive no keywords.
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

    /// Keyword sources are queried once per watch channel with its keywords.
    /// The others are guild-wide feeds, queried once per run and posted to
    /// every channel that enables them.
    pub fn uses_keywords(self) -> bool {
        match self {
            Self::SerpApi => true,
            Self::AntCat => false,
        }
    }

    /// Parses a stored comma-separated list. Unknown names are ignored.
    pub fn parse_list(list: &str) -> Vec<Self> {
        list.split(',').filter_map(|s| s.parse().ok()).collect()
    }

    /// Comma-separated list, as stored in the database.
    pub fn join(kinds: &[Self]) -> String {
        kinds.iter().copied().map(Self::as_str).collect::<Vec<_>>().join(",")
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_joins_lists() {
        assert_eq!(SourceKind::parse_list("serpapi,unknown,antcat"), vec![SourceKind::SerpApi, SourceKind::AntCat]);
        assert_eq!(SourceKind::parse_list(""), vec![]);
        assert_eq!(SourceKind::join(&[SourceKind::AntCat, SourceKind::SerpApi]), "antcat,serpapi");
    }
}

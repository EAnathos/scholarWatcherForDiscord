//! Environment configuration, validated once at startup.

use std::collections::HashMap;

use anyhow::{Context as _, Result, bail};

#[derive(Debug, Clone)]
pub struct Config {
    pub discord_token: String,
    pub discord_app_id: u64,
    pub encryption_key: [u8; 32],
    pub database_url: String,
    pub log_level: LogLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogLevel {
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

impl Config {
    /// Loads `.env` (if present) then validates the process environment.
    pub fn from_env() -> Result<Self> {
        let _ = dotenvy::dotenv();
        Self::from_vars(&std::env::vars().collect())
    }

    pub fn from_vars(vars: &HashMap<String, String>) -> Result<Self> {
        let required = |name: &str| -> Result<String> {
            match vars.get(name).map(|v| v.trim()) {
                Some(v) if !v.is_empty() => Ok(v.to_owned()),
                _ => bail!("missing environment variable {name}"),
            }
        };

        let discord_app_id =
            required("DISCORD_APP_ID")?.parse().context("DISCORD_APP_ID must be a numeric application ID")?;

        let key_hex = required("ENCRYPTION_KEY")?;
        let encryption_key = hex::decode(&key_hex)
            .ok()
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .context("ENCRYPTION_KEY must be 64 hexadecimal characters")?;

        let database_url = required("DATABASE_URL")?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            bail!("DATABASE_URL must be a PostgreSQL connection string");
        }

        let log_level = match vars.get("LOG_LEVEL").map(String::as_str) {
            None | Some("") => LogLevel::default(),
            Some("debug") => LogLevel::Debug,
            Some("info") => LogLevel::Info,
            Some("warn") => LogLevel::Warn,
            Some("error") => LogLevel::Error,
            Some(other) => bail!("LOG_LEVEL must be debug, info, warn or error (got {other})"),
        };

        Ok(Self { discord_token: required("DISCORD_TOKEN")?, discord_app_id, encryption_key, database_url, log_level })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> HashMap<String, String> {
        [
            ("DISCORD_TOKEN", "token"),
            ("DISCORD_APP_ID", "123456789"),
            ("ENCRYPTION_KEY", &"0".repeat(64)),
            ("DATABASE_URL", "postgresql://bot:bot@localhost:5432/scholarwatcher"),
            ("LOG_LEVEL", "info"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
    }

    #[test]
    fn accepts_valid_env() {
        let config = Config::from_vars(&valid()).unwrap();
        assert_eq!(config.discord_app_id, 123_456_789);
        assert_eq!(config.encryption_key, [0; 32]);
    }

    #[test]
    fn defaults_log_level_to_info() {
        let mut vars = valid();
        vars.remove("LOG_LEVEL");
        assert_eq!(Config::from_vars(&vars).unwrap().log_level, LogLevel::Info);
    }

    #[test]
    fn rejects_missing_fields() {
        assert!(Config::from_vars(&HashMap::new()).is_err());
    }

    #[test]
    fn rejects_invalid_encryption_key() {
        let mut vars = valid();
        vars.insert("ENCRYPTION_KEY".into(), "too-short".into());
        assert!(Config::from_vars(&vars).is_err());
        vars.insert("ENCRYPTION_KEY".into(), "z".repeat(64));
        assert!(Config::from_vars(&vars).is_err());
    }

    #[test]
    fn rejects_invalid_log_level() {
        let mut vars = valid();
        vars.insert("LOG_LEVEL".into(), "verbose".into());
        assert!(Config::from_vars(&vars).is_err());
    }

    #[test]
    fn rejects_non_postgres_url() {
        let mut vars = valid();
        vars.insert("DATABASE_URL".into(), "mysql://localhost/db".into());
        assert!(Config::from_vars(&vars).is_err());
    }
}

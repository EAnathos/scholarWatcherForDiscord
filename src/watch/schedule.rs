use std::str::FromStr;

use anyhow::{Result, anyhow};
use chrono::{DateTime, Utc};
use croner::Cron;
use croner::parser::{CronParser, Seconds};

/// A validated cron expression, evaluated in UTC. Accepts 5 fields, or 6 with
/// leading seconds.
#[derive(Debug, Clone)]
pub struct Schedule(Cron);

impl Schedule {
    /// Cron expression running every day at `hour`:00 UTC.
    pub fn daily_at(hour: u8) -> String {
        format!("0 {hour} * * *")
    }

    pub fn next_after(&self, time: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.0.find_next_occurrence(&time, false).ok()
    }
}

impl FromStr for Schedule {
    type Err = anyhow::Error;

    fn from_str(expression: &str) -> Result<Self> {
        CronParser::builder()
            .seconds(Seconds::Optional)
            .build()
            .parse(expression.trim())
            .map(Self)
            .map_err(|e| anyhow!("invalid cron expression {expression:?}: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn computes_next_daily_run() {
        let schedule: Schedule = Schedule::daily_at(4).parse().unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap();
        assert_eq!(schedule.next_after(now), Some(Utc.with_ymd_and_hms(2026, 12, 4, 4, 0, 0).unwrap()));
    }

    #[test]
    fn accepts_optional_seconds() {
        assert!("*/30 * * * * *".parse::<Schedule>().is_ok());
        assert!("0 4 * * 1-5".parse::<Schedule>().is_ok());
    }

    #[test]
    fn rejects_invalid_expressions() {
        for expression in ["", "every day", "61 * * * *", "* * *"] {
            assert!(expression.parse::<Schedule>().is_err(), "{expression:?} should be rejected");
        }
    }
}

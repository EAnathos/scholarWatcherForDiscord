use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use chrono::Utc;
use tokio::task::JoinHandle;

use super::{Runner, Schedule};
use crate::db::Db;

/// One background task per enabled guild, sleeping until its next cron tick.
pub struct Scheduler {
    runner: Arc<Runner>,
    tasks: Mutex<HashMap<String, JoinHandle<()>>>,
}

impl Scheduler {
    pub fn new(runner: Arc<Runner>) -> Self {
        Self { runner, tasks: Mutex::default() }
    }

    pub fn runner(&self) -> &Runner {
        &self.runner
    }

    pub async fn schedule_all(&self, db: &Db) -> Result<()> {
        let guilds = db.enabled_guilds().await?;
        for guild in &guilds {
            if let Err(error) = self.schedule(&guild.id, &guild.cron_schedule) {
                tracing::error!(guild_id = %guild.id, %error, "Could not schedule guild");
            }
        }
        tracing::info!(count = guilds.len(), "Scheduled watch tasks");
        Ok(())
    }

    /// (Re)schedules a guild, replacing any existing task.
    pub fn schedule(&self, guild_id: &str, expression: &str) -> Result<()> {
        let schedule: Schedule = expression.parse()?;
        let runner = Arc::clone(&self.runner);
        let id = guild_id.to_owned();

        let task = tokio::spawn(async move {
            while let Some(next) = schedule.next_after(Utc::now()) {
                let delay = (next - Utc::now()).to_std().unwrap_or_default();
                tokio::time::sleep(delay).await;
                if let Err(error) = runner.run_guild(&id).await {
                    tracing::error!(guild_id = %id, ?error, "Scheduled run failed");
                }
            }
        });

        if let Some(previous) = self.tasks.lock().unwrap().insert(guild_id.to_owned(), task) {
            previous.abort();
        }
        tracing::info!(guild_id, expression, "Scheduled guild watch");
        Ok(())
    }

    pub fn unschedule(&self, guild_id: &str) {
        if let Some(task) = self.tasks.lock().unwrap().remove(guild_id) {
            task.abort();
        }
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        for task in self.tasks.get_mut().unwrap().values() {
            task.abort();
        }
    }
}

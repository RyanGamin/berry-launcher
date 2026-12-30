//! Shared application state for the pure-Rust Berry launcher.

use std::sync::Arc;

use tokio::sync::RwLock;

use crate::core::auth::AccountStore;
use crate::core::config::Settings;
use crate::core::download::ProgressSink;
use crate::core::instance::InstanceStore;
use crate::core::launch::{GameEvent, GameEventSink};
use crate::core::paths::AppPaths;
use crate::error::Result;
use crate::events::{BackendEvent, EventTx};

pub struct AppState {
    pub http: reqwest::Client,
    pub paths: AppPaths,
    pub settings: RwLock<Settings>,
    pub instances: RwLock<InstanceStore>,
    pub accounts: RwLock<AccountStore>,
    pub running: RwLock<Vec<String>>,
}

impl AppState {
    pub fn new(paths: AppPaths) -> Result<Self> {
        paths.ensure()?;

        let settings = Settings::load(&paths)?;
        let mut instances = InstanceStore::load(&paths)?;
        instances.reconcile(&paths)?;
        let accounts = AccountStore::load(&paths)?;

        let http = reqwest::Client::builder()
            .user_agent(crate::USER_AGENT)
            .referer(false)
            .timeout(std::time::Duration::from_secs(120))
            .connect_timeout(std::time::Duration::from_secs(20))
            .pool_max_idle_per_host(16)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                let next = attempt.url();
                let previous = attempt.previous();
                if previous.len() >= 10 {
                    return attempt.error("too many redirects");
                }
                if next.scheme() != "https"
                    || !next.username().is_empty()
                    || next.password().is_some()
                    || previous.last().is_some_and(|source| {
                        let sends_credentials = crate::api::curseforge::accepts_api_key(source)
                            || matches!(
                                source.host_str(),
                                Some(
                                    "login.microsoftonline.com"
                                        | "user.auth.xboxlive.com"
                                        | "xsts.auth.xboxlive.com"
                                        | "api.minecraftservices.com"
                                )
                            );
                        sends_credentials && source.origin() != next.origin()
                    })
                {
                    return attempt.stop();
                }
                attempt.follow()
            }))
            .build()
            .map_err(crate::error::AetherError::from)?;

        Ok(Self {
            http,
            paths,
            settings: RwLock::new(settings),
            instances: RwLock::new(instances),
            accounts: RwLock::new(accounts),
            running: RwLock::new(vec![]),
        })
    }

    pub async fn modrinth_base(&self) -> String {
        self.settings.read().await.modrinth_api_url.clone()
    }

    pub fn progress_sink(&self, tx: EventTx) -> ProgressSink {
        Arc::new(move |progress| {
            tx.send(BackendEvent::Progress(progress));
        })
    }

    pub fn game_sink(&self, tx: EventTx) -> GameEventSink {
        Arc::new(move |event| match event {
            GameEvent::Output(output) => tx.send(BackendEvent::GameOutput(output)),
            GameEvent::Exit(exit) => tx.send(BackendEvent::GameExit(exit)),
        })
    }
}

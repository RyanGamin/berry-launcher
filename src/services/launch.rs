//! Game launching, previewing, and log access services.

use std::sync::Arc;

use crate::core::instance::QuickPlay;
use crate::core::launch::{self, LaunchRequest, LaunchedProcess};
use crate::error::{AetherError, Result};
use crate::events::EventTx;
use crate::services::auth::active_account;
use crate::state::AppState;

pub async fn launch_instance(
    state: &Arc<AppState>,
    tx: EventTx,
    id: String,
    quick_play: Option<QuickPlay>,
) -> Result<LaunchedProcess> {
    let mut instance = state.instances.read().await.get(&id)?.clone();
    if let Some(qp) = quick_play {
        instance.settings.quick_play = qp;
    }

    if state.running.read().await.contains(&id) {
        return Err(AetherError::msg("That instance is already running."));
    }

    let account = active_account(state).await?;
    let settings = state.settings.read().await.clone();

    let result = launch::launch(LaunchRequest {
        http: &state.http,
        paths: &state.paths,
        instance: &instance,
        account: &account,
        settings: &settings,
        sink: state.progress_sink(tx.clone()),
        events: state.game_sink(tx),
        dry_run: false,
    })
    .await?;

    state.running.write().await.push(id.clone());
    {
        let mut store = state.instances.write().await;
        if let Ok(entry) = store.get_mut(&id) {
            entry.last_played = Some(chrono::Utc::now().to_rfc3339());
        }
        let _ = store.save(&state.paths);
    }

    Ok(result)
}

pub async fn preview(state: &Arc<AppState>, id: &str) -> Result<String> {
    let instance = state.instances.read().await.get(id)?.clone();
    let account = active_account(state).await?;
    let settings = state.settings.read().await.clone();

    let result = launch::launch(LaunchRequest {
        http: &state.http,
        paths: &state.paths,
        instance: &instance,
        account: &account,
        settings: &settings,
        sink: crate::core::download::silent(),
        events: launch::silent_events(),
        dry_run: true,
    })
    .await?;

    let quoted = result
        .arguments
        .iter()
        .map(|a| {
            let mut s = a.clone();
            if !account.access_token.is_empty() && s.contains(&account.access_token) {
                s = s.replace(&account.access_token, "****");
            }
            if let Some(rt) = &account.refresh_token {
                if !rt.is_empty() && s.contains(rt) {
                    s = s.replace(rt, "****");
                }
            }
            if let Some(idx) = s.find("token:") {
                s.replace_range(idx + 6.., "****");
            }
            if s.contains(' ') {
                format!("\"{s}\"")
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    Ok(format!("{} {}", result.command, quoted))
}

pub async fn logs(state: &Arc<AppState>, id: &str, lines: usize) -> Result<Option<String>> {
    launch::read_latest_log(&state.paths, id, lines)
}

pub async fn mark_stopped(state: &Arc<AppState>, id: &str) -> Vec<String> {
    let mut running = state.running.write().await;
    running.retain(|e| e != id);
    running.clone()
}

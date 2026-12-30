//! Authentication services for Microsoft device-code and offline profiles.

use std::sync::Arc;

use crate::core::auth::microsoft::{self, DeviceCodeInfo};
use crate::core::auth::{offline, Account, AccountKind, AccountStore};
use crate::core::config;
use crate::error::{AetherError, Result};
use crate::events::{BackendEvent, EventTx};
use crate::state::AppState;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicAccount {
    pub uuid: String,
    pub username: String,
    pub kind: AccountKind,
    pub skin_url: Option<String>,
    pub active: bool,
}

pub fn public_list(store: &AccountStore) -> Vec<PublicAccount> {
    store
        .accounts
        .iter()
        .map(|a| PublicAccount {
            uuid: a.uuid.clone(),
            username: a.username.clone(),
            kind: a.kind,
            skin_url: a.skin_url.clone(),
            active: store.active.as_deref() == Some(a.uuid.as_str()),
        })
        .collect()
}

async fn fill_missing_skins(state: &AppState) {
    let pending: Vec<Account> = {
        let store = state.accounts.read().await;
        store
            .accounts
            .iter()
            .filter(|account| account.skin_url.is_none())
            .cloned()
            .collect()
    };
    if pending.is_empty() {
        return;
    }

    let lookups = pending.iter().map(|account| async move {
        let skin = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            microsoft::skin_for_account(&state.http, account),
        )
        .await
        .ok()
        .and_then(|outcome| outcome.ok())
        .flatten();
        (account.uuid.clone(), skin)
    });
    let results = futures::future::join_all(lookups).await;

    let updates: Vec<(String, String)> = results
        .into_iter()
        .filter_map(|(uuid, skin)| skin.map(|skin| (uuid, skin)))
        .collect();
    if updates.is_empty() {
        return;
    }

    let mut store = state.accounts.write().await;
    let mut changed = false;
    for (uuid, skin) in updates {
        if let Some(existing) = store.accounts.iter_mut().find(|a| a.uuid == uuid) {
            if existing.skin_url.is_none() {
                existing.skin_url = Some(skin);
                changed = true;
            }
        }
    }
    if changed {
        if let Err(error) = store.save(&state.paths) {
            log::warn!("failed to persist back-filled skin urls: {error}");
        }
    }
}

pub async fn list_accounts(state: &Arc<AppState>) -> Vec<PublicAccount> {
    fill_missing_skins(state).await;
    let store = state.accounts.read().await;
    public_list(&store)
}

pub fn legacy_url() -> String {
    microsoft::legacy_sign_in_url().to_string()
}

pub async fn login_microsoft_legacy(
    state: &Arc<AppState>,
    redirect: String,
) -> Result<PublicAccount> {
    let account = microsoft::complete_legacy_login(&state.http, &redirect).await?;

    let mut store = state.accounts.write().await;
    save_refresh_token(&account).await?;
    let mut updated = store.clone();
    updated.active = Some(account.uuid.clone());
    updated.upsert(account.clone());
    updated.save(&state.paths)?;
    *store = updated;

    Ok(PublicAccount {
        uuid: account.uuid,
        username: account.username,
        kind: account.kind,
        skin_url: account.skin_url,
        active: true,
    })
}

pub async fn login_microsoft(state: &Arc<AppState>, tx: EventTx) -> Result<PublicAccount> {
    let client_id = config::microsoft_client_id()?;

    let http = state.http.clone();
    let account = microsoft::login(&http, &client_id, move |info: &DeviceCodeInfo| {
        tx.send(BackendEvent::DeviceCode(info.clone()));
    })
    .await?;

    let mut store = state.accounts.write().await;
    save_refresh_token(&account).await?;
    let mut updated = store.clone();
    updated.active = Some(account.uuid.clone());
    updated.upsert(account.clone());
    updated.save(&state.paths)?;
    *store = updated;

    Ok(PublicAccount {
        uuid: account.uuid,
        username: account.username,
        kind: account.kind,
        skin_url: account.skin_url,
        active: true,
    })
}

pub async fn login_offline(
    state: &Arc<AppState>,
    username: String,
    set_active: bool,
) -> Result<PublicAccount> {
    let account = offline::create(&username)?;
    let mut store = state.accounts.write().await;
    if set_active {
        store.active = Some(account.uuid.clone());
    }
    store.upsert(account.clone());
    store.save(&state.paths)?;

    Ok(PublicAccount {
        uuid: account.uuid,
        username: account.username,
        kind: account.kind,
        skin_url: account.skin_url,
        active: set_active,
    })
}

pub async fn set_active(state: &Arc<AppState>, uuid: String) -> Result<Vec<PublicAccount>> {
    let mut store = state.accounts.write().await;
    if !store.accounts.iter().any(|a| a.uuid == uuid) {
        return Err(AetherError::NotFound("that account".into()));
    }
    store.active = Some(uuid);
    store.save(&state.paths)?;
    Ok(public_list(&store))
}

pub async fn logout(state: &Arc<AppState>, uuid: String) -> Result<Vec<PublicAccount>> {
    let mut store = state.accounts.write().await;
    if store
        .accounts
        .iter()
        .any(|a| a.uuid == uuid && a.kind == AccountKind::Microsoft)
    {
        credential_task(uuid.clone(), |entry| match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error),
        })
        .await?;
    }
    let mut updated = store.clone();
    updated.accounts.retain(|a| a.uuid != uuid);
    if updated.active.as_deref() == Some(uuid.as_str()) {
        updated.active = updated.accounts.first().map(|a| a.uuid.clone());
    }
    updated.save(&state.paths)?;
    *store = updated;
    Ok(public_list(&store))
}

pub async fn active_account(state: &AppState) -> Result<Account> {
    // Serialize refresh with login and logout so a rotated credential cannot
    // be overwritten or reintroduced by an older request.
    let mut store = state.accounts.write().await;
    let mut account = store
        .active_account()
        .cloned()
        .ok_or_else(|| AetherError::Auth("No account selected. Sign in first.".into()))?;
    if !account.is_expired() {
        return Ok(account);
    }

    account.refresh_token =
        Some(credential_task(account.uuid.clone(), |entry| entry.get_password()).await?);
    let refreshed = if account.legacy_auth {
        microsoft::refresh_legacy_account(&state.http, &account).await?
    } else {
        let client_id = config::microsoft_client_id()?;
        microsoft::refresh_account(&state.http, &client_id, &account).await?
    };
    if refreshed.uuid != account.uuid {
        return Err(AetherError::Auth(
            "The refreshed profile did not match this account.".into(),
        ));
    }
    save_refresh_token(&refreshed).await?;
    let mut updated = store.clone();
    updated.upsert(refreshed.clone());
    updated.save(&state.paths)?;
    *store = updated;
    Ok(refreshed)
}

async fn save_refresh_token(account: &Account) -> Result<()> {
    let refresh = account
        .refresh_token
        .clone()
        .ok_or_else(|| AetherError::Auth("Microsoft did not issue a refresh token.".into()))?;
    credential_task(account.uuid.clone(), move |entry| {
        entry.set_password(&refresh)
    })
    .await
}

async fn credential_task<T: Send + 'static>(
    uuid: String,
    action: impl FnOnce(keyring::Entry) -> keyring::Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(move || {
        prepare_credential_store()?;
        let entry = keyring::Entry::new("Berry Launcher Microsoft", &uuid)?;
        action(entry)
    })
    .await
    .map_err(|_| AetherError::Auth("The credential-store operation was interrupted.".into()))?
    .map_err(|error| {
        AetherError::Auth(
            match error {
                keyring::Error::NoEntry => "No Microsoft credential found. Sign in again.",
                _ => "The OS credential store is unavailable or locked. Unlock it and try again.",
            }
            .into(),
        )
    })
}

fn prepare_credential_store() -> keyring::Result<()> {
    if keyring::get_default_store().is_some() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    use apple_native_keyring_store::keychain::Store;
    #[cfg(target_os = "linux")]
    use dbus_secret_service_keyring_store::Store;
    #[cfg(target_os = "windows")]
    use windows_native_keyring_store::Store;
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    {
        keyring::set_default_store(Store::new_with_configuration(
            &std::collections::HashMap::new(),
        )?);
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    Err(keyring::Error::NotSupportedByStore(
        "Berry requires a supported OS credential store.".into(),
    ))
}

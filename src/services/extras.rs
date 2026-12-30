//! Remaining launcher services: scan, servers, worlds/backups, screenshots,
//! launcher import, java, versions, settings, app info, skin, and OS reveal/open.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crate::api::modrinth::ModrinthClient;
use crate::core::auth::{Account, AccountKind};
use crate::core::backups::{self, Backup, Restored, World};
use crate::core::config::Settings;
use crate::core::import::{self, ImportCandidate, ImportScan, ImportSource};
use crate::core::instance::{game_dir, Instance, LoaderKind};
use crate::core::java::{self, JavaRuntime};
use crate::core::minecraft::{self, loader};
use crate::core::scan::{
    apply_provenance, collect_archives, finish, scan_archive, FileReport, Provenance,
    ProvenanceStatus, ScanReport,
};
use crate::core::screenshots::{self, Screenshot};
use crate::core::servers::{self, ServerEntry, ServerList};
use crate::core::skin::{self, SkinVariant, SkinView};
use crate::error::{AetherError, Result};
use crate::events::EventTx;
use crate::services::auth::{active_account, PublicAccount};
use crate::state::AppState;

// ---- Security scan ---------------------------------------------------------

pub async fn scan_instance(state: &Arc<AppState>, id: &str) -> Result<ScanReport> {
    let instance = state.instances.read().await.get(id)?.clone();
    let dir = game_dir(&state.paths, &instance);
    let started = Instant::now();

    let root = dir.clone();
    let scanned = tokio::task::spawn_blocking(move || {
        collect_archives(&root)
            .into_iter()
            .map(|p| scan_archive(&p, &root))
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| AetherError::msg(format!("The scan could not run: {e}")))?;

    let mut files: Vec<FileReport> = scanned.into_iter().filter_map(Result::ok).collect();
    let hashes: Vec<String> = files.iter().map(|f| f.sha1.clone()).collect();
    let known = lookup_provenance(state, &hashes).await;
    let checked = known.is_some();
    if let Some(known) = known {
        apply_provenance(&mut files, &known);
    }
    Ok(finish(files, started, checked))
}

async fn lookup_provenance(
    state: &AppState,
    hashes: &[String],
) -> Option<HashMap<String, Provenance>> {
    if hashes.is_empty() {
        return Some(HashMap::new());
    }
    let client = ModrinthClient::new(state.http.clone(), state.modrinth_base().await);
    let found = client.versions_from_hashes_batched(hashes).await.ok()?;
    let versions: HashMap<String, crate::api::modrinth::Version> = found
        .into_iter()
        .map(|(h, v)| (h.to_uppercase(), v))
        .collect();
    let mut ids: Vec<String> = versions.values().map(|v| v.project_id.clone()).collect();
    ids.sort();
    ids.dedup();
    let titles: HashMap<String, String> = client
        .projects_batched(&ids)
        .await
        .into_iter()
        .map(|p| (p.id, p.title))
        .collect();
    Some(
        versions
            .into_iter()
            .map(|(h, v)| {
                let label = if v.version_number.is_empty() {
                    v.name
                } else {
                    format!("{} {}", v.name, v.version_number)
                };
                let project = titles.get(&v.project_id).cloned();
                (
                    h,
                    Provenance {
                        status: ProvenanceStatus::Verified,
                        project,
                        version: Some(label),
                        project_id: Some(v.project_id),
                    },
                )
            })
            .collect(),
    )
}

// ---- Servers ---------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ServerListFile {
    pub path: String,
    pub exists: bool,
    pub servers: Vec<ServerEntry>,
}

pub async fn servers_list(state: &Arc<AppState>, id: &str) -> Result<ServerListFile> {
    let instance = state.instances.read().await.get(id)?.clone();
    let path = ServerList::path_in(&game_dir(&state.paths, &instance));
    match servers::read(&path)? {
        Some(list) => Ok(ServerListFile {
            path: path.display().to_string(),
            exists: true,
            servers: list.servers,
        }),
        None => Ok(ServerListFile {
            path: path.display().to_string(),
            exists: false,
            servers: vec![],
        }),
    }
}

pub async fn servers_save(
    state: &Arc<AppState>,
    id: &str,
    servers_in: Vec<ServerEntry>,
) -> Result<ServerListFile> {
    let instance = state.instances.read().await.get(id)?.clone();
    let path = ServerList::path_in(&game_dir(&state.paths, &instance));
    let list = ServerList {
        servers: servers_in,
    };
    servers::write(&path, &list)?;
    Ok(ServerListFile {
        path: path.display().to_string(),
        exists: true,
        servers: list.servers,
    })
}

// ---- Worlds & Backups ------------------------------------------------------

#[derive(Debug, Clone)]
pub struct WorldsOverview {
    pub saves_path: String,
    pub backups_path: String,
    pub worlds: Vec<World>,
    pub backups: Vec<Backup>,
}

fn build_overview(game: &Path, instance_dir: &Path) -> Result<WorldsOverview> {
    Ok(WorldsOverview {
        saves_path: backups::saves_dir(game).to_string_lossy().to_string(),
        backups_path: backups::backups_dir(instance_dir)
            .to_string_lossy()
            .to_string(),
        worlds: backups::worlds(game)?,
        backups: backups::list(instance_dir)?,
    })
}

async fn ensure_stopped(state: &AppState, id: &str) -> Result<()> {
    if state.running.read().await.iter().any(|e| e == id) {
        return Err(AetherError::msg(
            "Minecraft is playing this instance. Close the game first.",
        ));
    }
    Ok(())
}

pub async fn worlds_overview(state: &Arc<AppState>, id: &str) -> Result<WorldsOverview> {
    let instance = state.instances.read().await.get(id)?.clone();
    build_overview(
        &game_dir(&state.paths, &instance),
        &state.paths.instance_dir(id),
    )
}

pub async fn world_backup_create(
    state: &Arc<AppState>,
    id: &str,
    world: String,
) -> Result<WorldsOverview> {
    ensure_stopped(state, id).await?;
    let instance = state.instances.read().await.get(id)?.clone();
    let game = game_dir(&state.paths, &instance);
    let inst_dir = state.paths.instance_dir(id);
    tokio::task::spawn_blocking(move || {
        backups::create(&game, &inst_dir, &world)?;
        build_overview(&game, &inst_dir)
    })
    .await
    .map_err(|e| AetherError::msg(format!("Backup failed: {e}")))?
}

pub async fn world_backup_restore(
    state: &Arc<AppState>,
    id: &str,
    file: String,
) -> Result<Restored> {
    ensure_stopped(state, id).await?;
    let instance = state.instances.read().await.get(id)?.clone();
    let game = game_dir(&state.paths, &instance);
    let inst_dir = state.paths.instance_dir(id);
    tokio::task::spawn_blocking(move || backups::restore(&game, &inst_dir, &file))
        .await
        .map_err(|e| AetherError::msg(format!("Restore failed: {e}")))?
}

pub async fn world_backup_delete(
    state: &Arc<AppState>,
    id: &str,
    file: String,
) -> Result<WorldsOverview> {
    let instance = state.instances.read().await.get(id)?.clone();
    let game = game_dir(&state.paths, &instance);
    let inst_dir = state.paths.instance_dir(id);
    tokio::task::spawn_blocking(move || {
        backups::remove(&inst_dir, &file)?;
        build_overview(&game, &inst_dir)
    })
    .await
    .map_err(|e| AetherError::msg(format!("Delete failed: {e}")))?
}

// ---- Screenshots -----------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ScreenshotsFile {
    pub path: String,
    pub exists: bool,
    pub screenshots: Vec<Screenshot>,
}

pub async fn screenshots_list(state: &Arc<AppState>, id: &str) -> Result<ScreenshotsFile> {
    let instance = state.instances.read().await.get(id)?.clone();
    let game = game_dir(&state.paths, &instance);
    let path = screenshots::dir(&game);
    Ok(ScreenshotsFile {
        exists: path.is_dir(),
        screenshots: screenshots::list(&game)?,
        path: path.to_string_lossy().to_string(),
    })
}

pub async fn screenshot_delete(
    state: &Arc<AppState>,
    id: &str,
    name: &str,
) -> Result<ScreenshotsFile> {
    let instance = state.instances.read().await.get(id)?.clone();
    let game = game_dir(&state.paths, &instance);
    let path = screenshots::dir(&game);
    screenshots::remove(&game, name)?;
    Ok(ScreenshotsFile {
        exists: path.is_dir(),
        screenshots: screenshots::list(&game)?,
        path: path.to_string_lossy().to_string(),
    })
}

// ---- Importer --------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ImportRequest {
    pub source: ImportSource,
    pub name: String,
    pub path: String,
    pub game_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ImportFailure {
    pub name: String,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct ImportOutcome {
    pub imported: Vec<Instance>,
    pub failed: Vec<ImportFailure>,
}

pub async fn import_scan(state: &Arc<AppState>) -> Result<ImportScan> {
    let mut scan = tokio::task::spawn_blocking(import::scan)
        .await
        .map_err(|_| AetherError::msg("The scan was cancelled."))?;
    if scan.candidates.iter().any(|c| c.wants_latest().is_some()) {
        if let Ok(manifest) =
            minecraft::manifest::fetch_manifest(&state.http, &state.paths, false).await
        {
            for c in &mut scan.candidates {
                match c.wants_latest() {
                    Some(true) if !manifest.latest.release.is_empty() => {
                        c.game_version = Some(manifest.latest.release.clone());
                    }
                    Some(false) if !manifest.latest.snapshot.is_empty() => {
                        c.game_version = Some(manifest.latest.snapshot.clone());
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(scan)
}

pub async fn import_inspect(path: String) -> Result<Vec<ImportCandidate>> {
    let pb = PathBuf::from(&path);
    tokio::task::spawn_blocking(move || import::inspect(&pb))
        .await
        .map_err(|_| AetherError::msg("Inspection was cancelled."))?
}

pub async fn import_instances(
    state: &Arc<AppState>,
    tx: EventTx,
    requests: Vec<ImportRequest>,
) -> ImportOutcome {
    let mut imported = vec![];
    let mut failed = vec![];
    for req in requests {
        match import_one(state, tx.clone(), req.clone()).await {
            Ok(inst) => imported.push(inst),
            Err(e) => failed.push(ImportFailure {
                name: req.name,
                error: e.to_string(),
            }),
        }
    }
    ImportOutcome { imported, failed }
}

async fn import_one(state: &Arc<AppState>, tx: EventTx, req: ImportRequest) -> Result<Instance> {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(AetherError::msg("Give your instance a name."));
    }
    let from = PathBuf::from(&req.path);
    if !from.is_dir() {
        return Err(AetherError::msg("The chosen game folder does not exist."));
    }
    let mut instance = Instance::new(name, &req.game_version, req.loader);
    instance.loader_version = req.loader_version.clone();
    {
        let s = state.settings.read().await;
        instance.settings.memory_min = s.default_memory_min;
        instance.settings.memory_max = s.default_memory_max;
    }
    let inst_dir = state.paths.instance_dir(&instance.id);
    let game_root = game_dir(&state.paths, &instance);
    std::fs::create_dir_all(&game_root)?;
    for sub in ["mods", "resourcepacks", "shaderpacks", "saves", "logs"] {
        std::fs::create_dir_all(game_root.join(sub))?;
    }
    instance.icon = crate::services::instance::resolve_icon(req.icon, &inst_dir.join("icon.png"));
    import::copy_game_folder(
        &from,
        &game_root,
        req.source,
        state.progress_sink(tx.clone()),
    )
    .inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&inst_dir);
    })?;

    if instance.loader != LoaderKind::Vanilla {
        let lv = match instance.loader_version.clone() {
            Some(v) => v,
            None => {
                let vers = loader::list_loader_versions(
                    &state.http,
                    instance.loader,
                    &instance.game_version,
                )
                .await?;
                vers.iter()
                    .find(|v| v.stable)
                    .or_else(|| vers.first())
                    .map(|v| v.version.clone())
                    .ok_or_else(|| AetherError::msg("No loader build available."))?
            }
        };
        let java_path = match instance.loader {
            LoaderKind::Forge | LoaderKind::NeoForge => {
                match java::detect(&state.paths, None, 17).await {
                    Some(r) => r.as_path(),
                    None => java::install(
                        &state.http,
                        &state.paths,
                        17,
                        state.progress_sink(tx.clone()),
                    )
                    .await?
                    .as_path(),
                }
            }
            _ => PathBuf::from("java"),
        };
        instance.loader_version = Some(lv.clone());
        if let Err(e) = loader::install_loader(
            &state.http,
            &state.paths,
            &game_root,
            instance.loader,
            &instance.game_version,
            &lv,
            &java_path,
            state.progress_sink(tx),
        )
        .await
        {
            let _ = std::fs::remove_dir_all(&inst_dir);
            return Err(AetherError::msg(format!("Could not set up loader: {e}")));
        }
    }

    let mut store = state.instances.write().await;
    store.instances.push(instance.clone());
    store.persist(&state.paths, &instance.id)?;
    Ok(instance)
}

// ---- Java ------------------------------------------------------------------

pub async fn java_list(state: &Arc<AppState>) -> Vec<JavaRuntime> {
    java::list(&state.paths).await
}

pub async fn java_install(state: &Arc<AppState>, tx: EventTx, major: u32) -> Result<JavaRuntime> {
    java::install(&state.http, &state.paths, major, state.progress_sink(tx)).await
}

// ---- Versions --------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct VersionOption {
    pub id: String,
    pub version_type: String,
    pub latest_release: bool,
}

pub async fn versions_list(
    state: &Arc<AppState>,
    include_snapshots: bool,
) -> Result<Vec<VersionOption>> {
    let manifest = minecraft::manifest::fetch_manifest(&state.http, &state.paths, false).await?;
    Ok(manifest
        .versions
        .iter()
        .filter(|v| include_snapshots || v.version_type == "release")
        .map(|v| VersionOption {
            latest_release: v.id == manifest.latest.release,
            id: v.id.clone(),
            version_type: v.version_type.clone(),
        })
        .collect())
}

pub async fn loader_versions(
    state: &Arc<AppState>,
    kind: LoaderKind,
    game_version: &str,
) -> Result<Vec<loader::LoaderVersion>> {
    loader::list_loader_versions(&state.http, kind, game_version).await
}

// ---- Settings & AppInfo ----------------------------------------------------

#[derive(Debug, Clone)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub instances_dir: String,
    pub java_dir: String,
    pub cache_dir: String,
    pub modrinth_api_url: String,
}

pub async fn settings_get(state: &Arc<AppState>) -> Settings {
    state.settings.read().await.clone()
}

pub async fn settings_save(state: &Arc<AppState>, settings: Settings) -> Result<Settings> {
    {
        let mut cur = state.settings.write().await;
        *cur = settings.clone();
    }
    settings.save(&state.paths)?;
    Ok(settings)
}

pub async fn app_info(state: &Arc<AppState>) -> AppInfo {
    AppInfo {
        name: "Berry".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        data_dir: state.paths.root.to_string_lossy().to_string(),
        instances_dir: state.paths.instances_dir().to_string_lossy().to_string(),
        java_dir: state.paths.java_dir().to_string_lossy().to_string(),
        cache_dir: state.paths.cache_dir().to_string_lossy().to_string(),
        modrinth_api_url: state.modrinth_base().await,
    }
}

// ---- Skin ------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SkinCurrentResponse {
    pub account: Option<PublicAccount>,
    pub skin: SkinView,
}

fn public_of(a: &Account) -> PublicAccount {
    PublicAccount {
        uuid: a.uuid.clone(),
        username: a.username.clone(),
        kind: a.kind,
        skin_url: a.skin_url.clone(),
        active: true,
    }
}

async fn current_skin(state: &AppState, account: &Account) -> SkinView {
    if account.kind == AccountKind::Offline || account.access_token.is_empty() {
        return SkinView {
            skin_url: account.skin_url.clone(),
            variant: None,
            cape_url: None,
        };
    }
    skin::fetch_view(&state.http, &account.access_token)
        .await
        .unwrap_or_else(|_| SkinView {
            skin_url: account.skin_url.clone(),
            variant: None,
            cape_url: None,
        })
}

pub async fn skin_current(state: &Arc<AppState>) -> Result<SkinCurrentResponse> {
    if state.accounts.read().await.active_account().is_none() {
        return Ok(SkinCurrentResponse {
            account: None,
            skin: SkinView::default(),
        });
    }
    let account = active_account(state).await?;
    let skin = current_skin(state, &account).await;
    Ok(SkinCurrentResponse {
        account: Some(public_of(&account)),
        skin,
    })
}

pub async fn skin_upload(
    state: &Arc<AppState>,
    path: String,
    variant: SkinVariant,
) -> Result<SkinCurrentResponse> {
    let account = active_account(state)
        .await
        .map_err(|_| AetherError::Auth("Sign in with a Microsoft account first.".into()))?;
    if account.kind == AccountKind::Offline {
        return Err(AetherError::Auth(
            "Offline profiles can't upload skins — Mojang only accepts them for online accounts."
                .into(),
        ));
    }
    let uploaded = skin::upload(
        &state.http,
        &account.access_token,
        Path::new(&path),
        variant,
    )
    .await?;
    let saved = {
        let mut store = state.accounts.write().await;
        if let Some(entry) = store.accounts.iter_mut().find(|a| a.uuid == account.uuid) {
            entry.skin_url = match uploaded {
                Some(url) => Some(url),
                None => entry
                    .skin_url
                    .clone()
                    .map(|url| skin::skin_preview_url(&url)),
            };
        }
        store.save(&state.paths)?;
        store.active_account().cloned()
    };
    let account = saved.unwrap_or(account);
    let skin = current_skin(state, &account).await;
    Ok(SkinCurrentResponse {
        account: Some(public_of(&account)),
        skin,
    })
}

// ---- OS Reveal / Open URL --------------------------------------------------

pub fn reveal_path(path: &str) -> Result<()> {
    let p = Path::new(path);
    if !p.exists() {
        let _ = std::fs::create_dir_all(p);
    }
    open::that(path).map_err(|e| AetherError::msg(e.to_string()))
}

pub fn open_url(url: &str) -> Result<()> {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(AetherError::msg(
            "Only http:// and https:// URLs are allowed.",
        ));
    }
    open::that(url).map_err(|e| AetherError::msg(e.to_string()))
}

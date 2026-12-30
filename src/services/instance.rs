//! Instance lifecycle, content management, and modpack import/export services.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::core::instance::{self, game_dir, InstalledProject, Instance, LoaderKind};
use crate::core::minecraft::loader;
use crate::core::modpack;
use crate::core::path_security::{canonical_path_is_within, is_safe_filename};
use crate::core::{java, launch};
use crate::error::{AetherError, Result};
use crate::events::EventTx;
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInstanceArgs {
    pub name: String,
    pub game_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    pub icon: Option<String>,
    pub group: Option<String>,
    pub tags: Vec<String>,
    pub install_loader: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentEntry {
    pub name: String,
    pub path: String,
    pub enabled: bool,
    pub size: u64,
    pub kind: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub title: Option<String>,
    pub icon_url: Option<String>,
}

pub async fn list(state: &Arc<AppState>) -> Vec<launch::InstanceSummary> {
    let store = state.instances.read().await;
    store
        .instances
        .iter()
        .map(|i| launch::summarize(&state.paths, i))
        .collect()
}

pub async fn get(state: &Arc<AppState>, id: &str) -> Result<Instance> {
    Ok(state.instances.read().await.get(id)?.clone())
}

pub(crate) fn resolve_icon(icon: Option<String>, target: &Path) -> Option<String> {
    let icon = icon?;
    let source = PathBuf::from(&icon);
    if !source.is_file() {
        return Some(icon);
    }
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::copy(&source, target) {
        Ok(_) => Some(target.to_string_lossy().to_string()),
        Err(error) => {
            log::warn!("icon: could not copy {}: {error}", source.display());
            Some(icon)
        }
    }
}

pub async fn create(
    state: &Arc<AppState>,
    tx: EventTx,
    args: CreateInstanceArgs,
) -> Result<Instance> {
    let name = args.name.trim();
    if name.is_empty() {
        return Err(AetherError::msg("Give your instance a name."));
    }

    let mut instance = Instance::new(name, &args.game_version, args.loader);
    instance.icon = resolve_icon(
        args.icon,
        &state.paths.instance_dir(&instance.id).join("icon.png"),
    );
    instance.group = args.group;
    instance.tags = args.tags;
    instance.loader_version = args.loader_version.clone();

    {
        let settings = state.settings.read().await;
        instance.settings.memory_min = settings.default_memory_min;
        instance.settings.memory_max = settings.default_memory_max;
    }

    let dir = game_dir(&state.paths, &instance);
    std::fs::create_dir_all(&dir)?;
    for sub in ["mods", "resourcepacks", "shaderpacks", "saves", "logs"] {
        std::fs::create_dir_all(dir.join(sub))?;
    }

    if args.install_loader && instance.loader != LoaderKind::Vanilla {
        let loader_version = match instance.loader_version.clone() {
            Some(v) => v,
            None => {
                let versions = loader::list_loader_versions(
                    &state.http,
                    instance.loader,
                    &instance.game_version,
                )
                .await?;
                versions
                    .iter()
                    .find(|v| v.stable)
                    .or_else(|| versions.first())
                    .map(|v| v.version.clone())
                    .ok_or_else(|| {
                        AetherError::msg(format!(
                            "No {} build is available for Minecraft {}.",
                            instance.loader.as_str(),
                            instance.game_version
                        ))
                    })?
            }
        };

        let java_path = match instance.loader {
            LoaderKind::Forge | LoaderKind::NeoForge => java::detect(&state.paths, None, 17)
                .await
                .map(|r| r.as_path())
                .ok_or_else(|| AetherError::msg("Installing Forge requires Java 17 or newer."))?,
            _ => PathBuf::from("java"),
        };

        loader::install_loader(
            &state.http,
            &state.paths,
            &dir,
            instance.loader,
            &instance.game_version,
            &loader_version,
            &java_path,
            state.progress_sink(tx),
        )
        .await?;

        instance.loader_version = Some(loader_version);
    }

    {
        let mut store = state.instances.write().await;
        store.instances.push(instance.clone());
        store.persist(&state.paths, &instance.id)?;
    }
    Ok(instance)
}

pub async fn update(state: &Arc<AppState>, mut instance: Instance) -> Result<Instance> {
    if let Some(icon) = &instance.icon {
        if PathBuf::from(icon).is_file() {
            let target = state.paths.instance_dir(&instance.id).join("icon.png");
            if *icon != target.to_string_lossy() {
                instance.icon = resolve_icon(Some(icon.clone()), &target);
            }
        }
    }

    let mut store = state.instances.write().await;
    *store.get_mut(&instance.id)? = instance.clone();
    store.persist(&state.paths, &instance.id)?;
    Ok(instance)
}

pub async fn rename(state: &Arc<AppState>, id: &str, name: String) -> Result<Instance> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(AetherError::msg("The instance name can't be empty."));
    }
    let mut store = state.instances.write().await;
    let instance = {
        let entry = store.get_mut(id)?;
        entry.name = name;
        entry.clone()
    };
    store.persist(&state.paths, id)?;
    Ok(instance)
}

pub async fn duplicate(state: &Arc<AppState>, id: &str, name: Option<String>) -> Result<Instance> {
    let source = state.instances.read().await.get(id)?.clone();

    let mut copy = source.clone();
    copy.id = instance::new_id();
    copy.name = name.unwrap_or_else(|| format!("{} (copy)", source.name));
    copy.created = chrono::Utc::now().to_rfc3339();
    copy.last_played = None;
    copy.play_time_secs = 0;

    copy_game_dir(
        &game_dir(&state.paths, &source),
        &state.paths.instance_game_dir(&copy.id),
    )?;

    copy.icon = resolve_icon(
        copy.icon.clone(),
        &state.paths.instance_dir(&copy.id).join("icon.png"),
    );

    {
        let mut store = state.instances.write().await;
        store.instances.push(copy.clone());
        store.persist(&state.paths, &copy.id)?;
    }
    Ok(copy)
}

fn copy_game_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let skip = [
        "logs",
        "crash-reports",
        "screenshots",
        ".cache",
        "instance.json",
    ];
    for entry in walkdir::WalkDir::new(from).into_iter().filter_entry(|e| {
        !(e.depth() == 1 && skip.contains(&e.file_name().to_string_lossy().as_ref()))
    }) {
        let entry = entry.map_err(|e| AetherError::msg(e.to_string()))?;
        let relative = entry
            .path()
            .strip_prefix(from)
            .map_err(|_| AetherError::msg("invalid path"))?;
        let target = to.join(relative);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub async fn delete(state: &Arc<AppState>, id: &str, delete_files: bool) -> Result<()> {
    if id.is_empty()
        || id == "."
        || id == ".."
        || id.chars().any(|c| matches!(c, '/' | '\\' | ':'))
        || id.chars().any(char::is_control)
    {
        return Err(AetherError::msg("Invalid instance id."));
    }

    let mut store = state.instances.write().await;
    store.get(id)?;
    if delete_files {
        let dir = state.paths.instance_dir(id);
        if dir.exists() {
            let instances_root = state.paths.instances_dir().canonicalize()?;
            let canonical_dir = dir.canonicalize()?;
            if canonical_dir.parent() != Some(instances_root.as_path()) {
                return Err(AetherError::msg(
                    "The instance folder resolves outside the launcher data directory.",
                ));
            }
            std::fs::remove_dir_all(&dir)?;
        }
    }
    store.instances.retain(|i| i.id != id);
    store.save(&state.paths)?;
    Ok(())
}

pub async fn install_loader(
    state: &Arc<AppState>,
    tx: EventTx,
    id: &str,
    loader_version: Option<String>,
) -> Result<Instance> {
    let (instance, dir) = {
        let store = state.instances.read().await;
        let instance = store.get(id)?.clone();
        let dir = game_dir(&state.paths, &instance);
        (instance, dir)
    };
    if instance.loader == LoaderKind::Vanilla {
        return Err(AetherError::msg(
            "Vanilla instances don't need a loader installed.",
        ));
    }

    let resolved = match loader_version {
        Some(v) => v,
        None => {
            let versions =
                loader::list_loader_versions(&state.http, instance.loader, &instance.game_version)
                    .await?;
            versions
                .iter()
                .find(|v| v.stable)
                .or_else(|| versions.first())
                .map(|v| v.version.clone())
                .ok_or_else(|| {
                    AetherError::msg(format!(
                        "No {} build is available for Minecraft {}.",
                        instance.loader.as_str(),
                        instance.game_version
                    ))
                })?
        }
    };

    let java_path = match instance.loader {
        LoaderKind::Forge | LoaderKind::NeoForge => java::detect(&state.paths, None, 17)
            .await
            .map(|r| r.as_path())
            .ok_or_else(|| AetherError::msg("Installing Forge requires Java 17 or newer."))?,
        _ => PathBuf::from("java"),
    };

    loader::install_loader(
        &state.http,
        &state.paths,
        &dir,
        instance.loader,
        &instance.game_version,
        &resolved,
        &java_path,
        state.progress_sink(tx),
    )
    .await?;

    let mut updated = instance;
    updated.loader_version = Some(resolved);
    {
        let mut store = state.instances.write().await;
        store.get_mut(id)?.loader_version = updated.loader_version.clone();
        store.persist(&state.paths, id)?;
    }
    Ok(updated)
}

fn content_kind(folder: &str) -> &'static str {
    match folder {
        "resourcepacks" => "resourcepack",
        "shaderpacks" => "shader",
        "datapacks" => "datapack",
        _ => "mod",
    }
}

fn filename_matches(tracked: &str, file_name: &str) -> bool {
    tracked
        .rsplit('/')
        .next()
        .map(|name| name == file_name)
        .unwrap_or(false)
}

fn is_managed_content_file(root: &Path, path: &Path) -> bool {
    let (Ok(canonical_root), Ok(canonical_path)) = (root.canonicalize(), path.canonicalize())
    else {
        return false;
    };
    let Some(parent) = canonical_path.parent() else {
        return false;
    };
    if !canonical_path.starts_with(&canonical_root) {
        return false;
    }
    let Some(name) = canonical_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let base_name = name.strip_suffix(".disabled").unwrap_or(name);
    if !base_name.to_ascii_lowercase().ends_with(".jar")
        && !base_name.to_ascii_lowercase().ends_with(".zip")
    {
        return false;
    }
    ["mods", "resourcepacks", "shaderpacks", "datapacks"]
        .iter()
        .any(|folder| {
            let folder = canonical_root.join(folder);
            folder.canonicalize().ok().as_deref() == Some(parent)
                && canonical_path_is_within(&canonical_root, &folder)
        })
}

pub async fn content(state: &Arc<AppState>, id: &str) -> Result<Vec<ContentEntry>> {
    let instance = state.instances.read().await.get(id)?.clone();
    let dir = game_dir(&state.paths, &instance);

    let mut out = vec![];
    for folder in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
        let Ok(entries) = std::fs::read_dir(dir.join(folder)) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.starts_with('.') {
                continue;
            }
            let base = file_name.trim_end_matches(".disabled");
            if !base.ends_with(".jar") && !base.ends_with(".zip") {
                continue;
            }
            let tracked = instance.installed_projects.iter().find(|p| {
                p.project_type != "modpack"
                    && p.files
                        .iter()
                        .any(|f| filename_matches(f, &file_name) || filename_matches(f, base))
            });
            out.push(ContentEntry {
                name: file_name.clone(),
                path: entry.path().to_string_lossy().to_string(),
                enabled: !file_name.ends_with(".disabled"),
                size: entry.metadata().map(|m| m.len()).unwrap_or(0),
                kind: content_kind(folder).to_string(),
                project_id: tracked.map(|p| p.project_id.clone()),
                version_id: tracked.map(|p| p.version_id.clone()),
                title: tracked.map(|p| p.title.clone()),
                icon_url: tracked.and_then(|p| p.icon_url.clone()),
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

pub async fn toggle_content(
    state: &Arc<AppState>,
    id: &str,
    path: &str,
    enabled: bool,
) -> Result<String> {
    let instance = state.instances.read().await.get(id)?.clone();
    let root = game_dir(&state.paths, &instance);
    let source = PathBuf::from(path);
    if !source.is_file() || !is_managed_content_file(&root, &source) {
        return Err(AetherError::msg("That file isn't part of this instance."));
    }
    let source = source.canonicalize()?;
    let target = if enabled {
        PathBuf::from(
            source
                .to_string_lossy()
                .trim_end_matches(".disabled")
                .to_string(),
        )
    } else {
        PathBuf::from(format!("{}.disabled", source.to_string_lossy()))
    };
    if !canonical_path_is_within(&root, target.parent().unwrap_or(&root)) {
        return Err(AetherError::msg("That file isn't part of this instance."));
    }
    if target.exists() {
        return Err(AetherError::msg("A file with that name already exists."));
    }
    std::fs::rename(&source, &target)?;
    Ok(target.to_string_lossy().to_string())
}

pub async fn delete_content(state: &Arc<AppState>, id: &str, path: &str) -> Result<()> {
    let instance = state.instances.read().await.get(id)?.clone();
    let root = game_dir(&state.paths, &instance);
    let target = PathBuf::from(path);
    if !target.is_file() || !is_managed_content_file(&root, &target) {
        return Err(AetherError::msg("That file isn't part of this instance."));
    }
    std::fs::remove_file(target)?;
    Ok(())
}

pub async fn import_files(
    state: &Arc<AppState>,
    id: &str,
    paths: Vec<String>,
    folder: String,
) -> Result<usize> {
    let instance = state.instances.read().await.get(id)?.clone();
    if !matches!(
        folder.as_str(),
        "mods" | "resourcepacks" | "shaderpacks" | "datapacks"
    ) {
        return Err(AetherError::msg("Unsupported content folder."));
    }
    let game_root = game_dir(&state.paths, &instance);
    let dest_dir = game_root.join(folder);
    std::fs::create_dir_all(&dest_dir)?;
    if !canonical_path_is_within(&game_root, &dest_dir) {
        return Err(AetherError::msg(
            "The content folder resolves outside this instance.",
        ));
    }

    let mut copied = 0;
    for path in paths {
        let source = PathBuf::from(&path);
        if !source.is_file() {
            continue;
        }
        let Some(name) = source.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if !is_safe_filename(&name)
            || (!name.to_ascii_lowercase().ends_with(".jar")
                && !name.to_ascii_lowercase().ends_with(".zip"))
        {
            continue;
        }
        let dest = dest_dir.join(&name);
        if dest.exists() {
            continue;
        }
        std::fs::copy(&source, dest)?;
        copied += 1;
    }
    Ok(copied)
}

pub async fn paths(state: &Arc<AppState>, id: &str) -> Result<HashMap<String, String>> {
    let instance = state.instances.read().await.get(id)?.clone();
    let root = game_dir(&state.paths, &instance);
    let mut map = HashMap::new();
    map.insert("game".into(), root.to_string_lossy().to_string());
    map.insert(
        "instance".into(),
        state.paths.instance_dir(id).to_string_lossy().to_string(),
    );
    map.insert(
        "logs".into(),
        state
            .paths
            .instance_dir(id)
            .join("logs")
            .to_string_lossy()
            .to_string(),
    );
    for folder in ["mods", "resourcepacks", "shaderpacks", "saves"] {
        map.insert(
            folder.into(),
            root.join(folder).to_string_lossy().to_string(),
        );
    }
    Ok(map)
}

pub fn modpack_preview(path: &Path) -> Result<modpack::ModpackPreview> {
    match modpack::read_index(path) {
        Ok(index) => Ok(index.preview()),
        Err(_) => Ok(crate::core::cfpack::read_manifest(path)?.preview()),
    }
}

pub async fn modpack_import(
    state: &Arc<AppState>,
    tx: EventTx,
    path: String,
    name: Option<String>,
) -> Result<Instance> {
    let pack = PathBuf::from(&path);
    let index = match modpack::read_index(&pack) {
        Ok(index) => index,
        Err(_) => {
            return crate::services::discover::install_cf_pack(state, tx, pack, None, name).await;
        }
    };
    let (loader, loader_version) = index.loader_info();
    let game_version = index.game_version();

    let mut instance = Instance::new(
        name.unwrap_or_else(|| index.name.clone()),
        &game_version,
        loader,
    );
    instance.loader_version = loader_version.clone();
    instance.notes = index.summary.clone();

    let dir = game_dir(&state.paths, &instance);
    std::fs::create_dir_all(&dir)?;

    if let Some(version) = loader_version.as_deref() {
        if loader != LoaderKind::Vanilla {
            let java_path = match loader {
                LoaderKind::Forge | LoaderKind::NeoForge => java::detect(&state.paths, None, 17)
                    .await
                    .map(|r| r.as_path())
                    .unwrap_or_else(|| PathBuf::from("java")),
                _ => PathBuf::from("java"),
            };
            loader::install_loader(
                &state.http,
                &state.paths,
                &dir,
                loader,
                &game_version,
                version,
                &java_path,
                state.progress_sink(tx.clone()),
            )
            .await?;
        }
    }

    let concurrency = state.settings.read().await.concurrent_downloads;
    let mut projects = modpack::install(
        &state.http,
        &state.modrinth_base().await,
        &pack,
        &dir,
        concurrency,
        state.progress_sink(tx),
    )
    .await?;

    projects.push(InstalledProject {
        project_id: String::new(),
        version_id: index.version_id.clone(),
        title: index.name.clone(),
        icon_url: None,
        project_type: "modpack".into(),
        files: vec![],
        installed_at: Some(chrono::Utc::now().to_rfc3339()),
    });
    instance.installed_projects = projects;

    {
        let mut store = state.instances.write().await;
        store.instances.push(instance.clone());
        store.persist(&state.paths, &instance.id)?;
    }
    Ok(instance)
}

pub async fn modpack_export(state: &Arc<AppState>, id: &str, target: &str) -> Result<String> {
    let instance = state.instances.read().await.get(id)?.clone();
    let dir = game_dir(&state.paths, &instance);
    modpack::export(
        &PathBuf::from(target),
        &instance.name,
        instance.notes.clone(),
        &instance.game_version,
        instance.loader,
        instance.loader_version.as_deref(),
        &dir,
        &instance.installed_projects,
    )?;
    Ok(target.to_string())
}

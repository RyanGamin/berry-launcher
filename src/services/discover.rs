//! Modrinth & CurseForge browsing, installation, dependency resolution, and update services.

use std::path::PathBuf;
use std::sync::Arc;

use crate::api::curseforge::CurseForgeClient;
use crate::api::modrinth::{
    ModrinthClient, Project, ResolvedFile, SearchFilters, SearchResponse, Tag, Version,
};
use crate::core::download::{download_many, DownloadSpec, Progress, ProgressSink};
use crate::core::instance::{content_dir, game_dir, InstalledProject, Instance, LoaderKind};
use crate::core::path_security::{destination_is_within, is_safe_filename};
use crate::core::{cfpack, java, minecraft::loader, modpack};
use crate::error::{AetherError, Result};
use crate::events::EventTx;
use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub project_id: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub current_version_id: String,
    pub latest_version_id: String,
    pub latest_version_name: String,
    pub changelog: Option<String>,
    pub project_type: String,
}

async fn mr_client(state: &AppState) -> ModrinthClient {
    ModrinthClient::new(state.http.clone(), state.modrinth_base().await)
}

fn cf_client(state: &AppState) -> CurseForgeClient {
    CurseForgeClient::new(state.http.clone())
}

fn use_cf(source: Option<&str>, id: &str) -> bool {
    id.starts_with("cf:") || source == Some("curseforge")
}

pub async fn search(
    state: &Arc<AppState>,
    filters: SearchFilters,
    source: &str,
    limit: u32,
    offset: u32,
) -> Result<SearchResponse> {
    if source == "curseforge" {
        return cf_client(state).search(&filters, limit, offset).await;
    }
    mr_client(state).await.search(&filters, limit, offset).await
}

pub async fn project_detail(state: &Arc<AppState>, id: &str) -> Result<(Project, Vec<Version>)> {
    if use_cf(None, id) {
        let cf = cf_client(state);
        let project = cf.project(id).await?;
        let versions = cf.versions(id, &[], &[]).await.unwrap_or_default();
        return Ok((project, versions));
    }
    let mr = mr_client(state).await;
    let project = mr.project(id).await?;
    let versions = mr.versions(id, &[], &[]).await.unwrap_or_default();
    Ok((project, versions))
}

pub async fn tags(state: &Arc<AppState>, kind: &str) -> Result<Vec<Tag>> {
    mr_client(state).await.tags(kind).await
}

pub async fn dependencies(
    state: &Arc<AppState>,
    instance_id: &str,
    version_id: &str,
) -> Result<Vec<ResolvedFile>> {
    let instance = state.instances.read().await.get(instance_id)?.clone();
    if version_id.starts_with("cf:") {
        let cf = cf_client(state);
        let version = cf.version(version_id).await?;
        return Ok(cf
            .resolve_dependencies(
                &version,
                instance.loader.modrinth_name(),
                &instance.game_version,
                4,
            )
            .await
            .unwrap_or_default());
    }
    let mr = mr_client(state).await;
    let version = mr.version(version_id).await?;
    Ok(mr
        .resolve_dependencies(
            &version,
            instance.loader.modrinth_name(),
            &instance.game_version,
            4,
        )
        .await
        .unwrap_or_default())
}

fn loader_query(instance: &Instance, project_type: &str) -> Option<String> {
    if matches!(project_type, "resourcepack" | "shader") {
        return None;
    }
    match instance.loader {
        LoaderKind::Vanilla => None,
        kind => Some(kind.modrinth_name().to_string()),
    }
}

async fn resolve_version_mr(
    client: &ModrinthClient,
    project_id: &str,
    project_type: &str,
    instance: &Instance,
    version_id: Option<String>,
) -> Result<Version> {
    if let Some(id) = version_id {
        return client.version(&id).await;
    }
    let gvs = vec![instance.game_version.clone()];
    let loaders: Vec<String> = loader_query(instance, project_type).into_iter().collect();
    let mut versions = client.versions(project_id, &gvs, &loaders).await?;
    if versions.is_empty() && !loaders.is_empty() {
        versions = client.versions(project_id, &gvs, &[]).await?;
    }
    if versions.is_empty() {
        versions = client.versions(project_id, &[], &[]).await?;
    }
    versions
        .into_iter()
        .next()
        .ok_or_else(|| AetherError::msg("No compatible version of that project was found."))
}

async fn resolve_version_cf(
    client: &CurseForgeClient,
    project_id: &str,
    project_type: &str,
    instance: &Instance,
    version_id: Option<String>,
) -> Result<Version> {
    if let Some(id) = version_id {
        return client.version(&id).await;
    }
    let gvs = vec![instance.game_version.clone()];
    let loaders: Vec<String> = loader_query(instance, project_type).into_iter().collect();
    let mut versions = client.versions(project_id, &gvs, &loaders).await?;
    if versions.is_empty() && !loaders.is_empty() {
        versions = client.versions(project_id, &gvs, &[]).await?;
    }
    if versions.is_empty() {
        versions = client.versions(project_id, &[], &[]).await?;
    }
    versions
        .into_iter()
        .next()
        .ok_or_else(|| AetherError::msg("No compatible version of that project was found."))
}

async fn install_resolved(
    state: &Arc<AppState>,
    tx: EventTx,
    instance_id: &str,
    resolved: Vec<ResolvedFile>,
    replace_project: bool,
) -> Result<Vec<InstalledProject>> {
    let root = {
        let store = state.instances.read().await;
        let instance = store.get(instance_id)?.clone();
        game_dir(&state.paths, &instance)
    };
    let concurrency = state.settings.read().await.concurrent_downloads;
    let sink: ProgressSink = state.progress_sink(tx);

    let mut specs = vec![];
    let mut records = vec![];

    for file in &resolved {
        if !is_safe_filename(&file.filename) {
            return Err(AetherError::msg(
                "The provider returned an unsafe file name.",
            ));
        }
        let folder = content_dir(&root, &file.project_type);
        let dest = folder.join(&file.filename);
        let mut spec = DownloadSpec::new(file.url.clone(), &dest)
            .within(&root)
            .with_size(file.size)
            .with_label(file.title.clone());
        if let Some(sha1) = &file.sha1 {
            spec = spec.with_sha1(sha1.clone());
        }
        for (k, v) in crate::api::curseforge::download_headers(&file.url) {
            spec = spec.with_header(k, v);
        }
        specs.push(spec);

        records.push(InstalledProject {
            project_id: file.project_id.clone(),
            version_id: file.version_id.clone(),
            title: file.title.clone(),
            icon_url: file.icon_url.clone(),
            project_type: file.project_type.clone(),
            files: vec![file.filename.clone()],
            installed_at: Some(chrono::Utc::now().to_rfc3339()),
        });
    }

    sink(Progress::new(
        "install",
        format!(
            "Installing {} file{}…",
            specs.len(),
            if specs.len() == 1 { "" } else { "s" }
        ),
    ));

    download_many(
        state.http.clone(),
        specs,
        concurrency,
        "install",
        sink.clone(),
    )
    .await?;

    {
        let mut store = state.instances.write().await;
        let entry = store.get_mut(instance_id)?;
        for record in &records {
            if replace_project {
                if let Some(prev) = entry
                    .installed_projects
                    .iter()
                    .position(|p| p.project_id == record.project_id)
                {
                    let old = entry.installed_projects.remove(prev);
                    for f in old.files {
                        if !is_safe_filename(&f) {
                            continue;
                        }
                        let path = content_dir(&root, &old.project_type).join(f);
                        if destination_is_within(&root, &path) && path.is_file() {
                            let _ = std::fs::remove_file(path);
                        }
                    }
                }
            }
            entry.installed_projects.retain(|p| {
                !(p.project_id == record.project_id && p.version_id == record.version_id)
            });
            entry.installed_projects.push(record.clone());
        }
        store.persist(&state.paths, instance_id)?;
    }

    sink(Progress {
        stage: "install".into(),
        label: "Installation complete".into(),
        current: 1,
        total: 1,
        files_done: 1,
        files_total: 1,
        finished: true,
    });
    Ok(records)
}

pub async fn install_project(
    state: &Arc<AppState>,
    tx: EventTx,
    instance_id: &str,
    project_id: &str,
    version_id: Option<String>,
) -> Result<String> {
    let instance = state.instances.read().await.get(instance_id)?.clone();
    let already: Vec<String> = instance
        .installed_projects
        .iter()
        .map(|p| p.project_id.clone())
        .collect();
    let loader_name = instance.loader.modrinth_name().to_string();

    let (title, resolved) = if project_id.starts_with("cf:") {
        let cf = cf_client(state);
        let project = cf.project(project_id).await?;
        if project.project_type == "modpack" {
            return Err(AetherError::msg(
                "Modpacks create their own instance — use the pack installer instead.",
            ));
        }
        let version = resolve_version_cf(
            &cf,
            project_id,
            &project.project_type,
            &instance,
            version_id,
        )
        .await?;
        let mut res = vec![cf.primary_file(&version).await?];
        for dep in cf
            .resolve_dependencies(&version, &loader_name, &instance.game_version, 4)
            .await
            .unwrap_or_default()
        {
            if dep.project_id != project_id && !already.contains(&dep.project_id) {
                res.push(dep);
            }
        }
        (project.title, res)
    } else {
        let mr = mr_client(state).await;
        let project = mr.project(project_id).await?;
        if project.project_type == "modpack" {
            return Err(AetherError::msg(
                "Modpacks create their own instance — use the pack installer instead.",
            ));
        }
        let version = resolve_version_mr(
            &mr,
            project_id,
            &project.project_type,
            &instance,
            version_id,
        )
        .await?;
        let mut res = vec![mr.primary_file(&version).await?];
        for dep in mr
            .resolve_dependencies(&version, &loader_name, &instance.game_version, 4)
            .await
            .unwrap_or_default()
        {
            if dep.project_id != project_id && !already.contains(&dep.project_id) {
                res.push(dep);
            }
        }
        (project.title, res)
    };

    install_resolved(state, tx, instance_id, resolved, true).await?;
    Ok(title)
}

pub async fn install_modpack(
    state: &Arc<AppState>,
    tx: EventTx,
    project_id: &str,
    version_id: Option<String>,
    name: Option<String>,
) -> Result<Instance> {
    if project_id.starts_with("cf:") {
        let cf = cf_client(state);
        let project = cf.project(project_id).await?;
        let version = match version_id {
            Some(id) => cf.version(&id).await?,
            None => cf
                .versions(project_id, &[], &[])
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| AetherError::msg("That modpack has no published versions."))?,
        };
        let file = cf.primary_file(&version).await?;
        let mut base = file.filename.replace('/', "_");
        if base.to_ascii_lowercase().ends_with(".zip") {
            base.truncate(base.len() - 4);
        }
        let pack_path = state.paths.cache_dir().join(format!("{base}.zip"));
        let mut spec = DownloadSpec::new(file.url.clone(), &pack_path)
            .with_size(file.size)
            .with_label("modpack");
        if let Some(sha1) = file.sha1.clone().filter(|s| !s.is_empty()) {
            spec = spec.with_sha1(sha1);
        }
        for (h, v) in crate::api::curseforge::download_headers(&file.url) {
            spec = spec.with_header(h, v);
        }
        download_many(
            state.http.clone(),
            vec![spec],
            1,
            "modpack",
            state.progress_sink(tx.clone()),
        )
        .await?;
        return install_cf_pack(state, tx, pack_path, Some((&project, &version)), name).await;
    }

    let mr = mr_client(state).await;
    let project = mr.project(project_id).await?;
    let version = match version_id {
        Some(id) => mr.version(&id).await?,
        None => mr
            .versions(project_id, &[], &[])
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| AetherError::msg("That modpack has no published versions."))?,
    };
    let file = mr.primary_file(&version).await?;
    let mut base = file.filename.replace('/', "_");
    if base.to_ascii_lowercase().ends_with(".mrpack") {
        base.truncate(base.len() - 7);
    }
    let pack_path = state.paths.cache_dir().join(format!("{base}.mrpack"));
    let mut spec = DownloadSpec::new(file.url.clone(), &pack_path)
        .with_size(file.size)
        .with_label("modpack");
    if let Some(sha1) = file.sha1.clone().filter(|s| !s.is_empty()) {
        spec = spec.with_sha1(sha1);
    }
    download_many(
        state.http.clone(),
        vec![spec],
        1,
        "modpack",
        state.progress_sink(tx.clone()),
    )
    .await?;

    let index = modpack::read_index(&pack_path)?;
    let (loader, loader_version) = index.loader_info();
    let game_version = index.game_version();

    let mut instance = Instance::new(
        name.unwrap_or_else(|| project.title.clone()),
        &game_version,
        loader,
    );
    instance.icon = project.icon_url.clone();
    instance.loader_version = loader_version.clone();
    instance.notes = Some(project.description.clone());

    let dir = game_dir(&state.paths, &instance);
    std::fs::create_dir_all(&dir)?;

    if let Some(lv) = loader_version.as_deref() {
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
                lv,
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
        &pack_path,
        &dir,
        concurrency,
        state.progress_sink(tx),
    )
    .await?;

    projects.push(InstalledProject {
        project_id: project.id.clone(),
        version_id: version.id.clone(),
        title: project.title.clone(),
        icon_url: project.icon_url.clone(),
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

pub(crate) async fn install_cf_pack(
    state: &Arc<AppState>,
    tx: EventTx,
    pack_path: PathBuf,
    meta: Option<(&Project, &Version)>,
    name: Option<String>,
) -> Result<Instance> {
    let manifest = cfpack::read_manifest(&pack_path)?;
    let (loader, loader_version) = manifest.loader_info();
    let game_version = manifest.minecraft.version.clone();

    let display_name = name
        .or_else(|| meta.map(|(p, _)| p.title.clone()))
        .unwrap_or_else(|| manifest.name.clone());
    let mut instance = Instance::new(display_name, &game_version, loader);
    instance.icon = meta.and_then(|(p, _)| p.icon_url.clone());
    instance.loader_version = loader_version.clone();
    instance.notes = meta.map(|(p, _)| p.description.clone());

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
    let mut projects = cfpack::install(
        &state.http,
        &manifest,
        &pack_path,
        &dir,
        concurrency,
        state.progress_sink(tx),
    )
    .await?;

    if let Some((project, version)) = meta {
        if let Some(record) = projects
            .iter_mut()
            .find(|p| p.project_type == "modpack" && p.project_id.is_empty())
        {
            record.project_id = project.id.clone();
            record.version_id = version.id.clone();
            record.title = project.title.clone();
            record.icon_url = project.icon_url.clone();
        }
    }
    instance.installed_projects = projects;

    {
        let mut store = state.instances.write().await;
        store.instances.push(instance.clone());
        store.persist(&state.paths, &instance.id)?;
    }
    Ok(instance)
}

pub async fn check_updates(state: &Arc<AppState>, instance_id: &str) -> Result<Vec<UpdateInfo>> {
    let instance = state.instances.read().await.get(instance_id)?.clone();
    let mr = mr_client(state).await;
    let cf = cf_client(state);

    let mut updates = vec![];
    for installed in &instance.installed_projects {
        if installed.project_id.is_empty() {
            continue;
        }
        let is_cf = installed.project_id.starts_with("cf:");

        if installed.project_type == "modpack" {
            let (project, versions) = if is_cf {
                let (Ok(p), Ok(v)) = (
                    cf.project(&installed.project_id).await,
                    cf.versions(&installed.project_id, &[], &[]).await,
                ) else {
                    continue;
                };
                (p, v)
            } else {
                let (Ok(p), Ok(v)) = (
                    mr.project(&installed.project_id).await,
                    mr.versions(&installed.project_id, &[], &[]).await,
                ) else {
                    continue;
                };
                (p, v)
            };
            if let Some(latest) = versions.into_iter().next() {
                if latest.id != installed.version_id {
                    updates.push(UpdateInfo {
                        project_id: installed.project_id.clone(),
                        title: project.title,
                        icon_url: project.icon_url,
                        current_version_id: installed.version_id.clone(),
                        latest_version_id: latest.id,
                        latest_version_name: latest.version_number,
                        changelog: latest.changelog,
                        project_type: installed.project_type.clone(),
                    });
                }
            }
            continue;
        }

        let gvs = vec![instance.game_version.clone()];
        let loaders: Vec<String> = loader_query(&instance, &installed.project_type)
            .into_iter()
            .collect();
        let mut versions = if is_cf {
            match cf.versions(&installed.project_id, &gvs, &loaders).await {
                Ok(v) => v,
                Err(_) => continue,
            }
        } else {
            match mr.versions(&installed.project_id, &gvs, &loaders).await {
                Ok(v) => v,
                Err(_) => continue,
            }
        };
        let Some(latest) = versions.drain(..).next() else {
            continue;
        };
        if latest.id == installed.version_id {
            continue;
        }
        let title = if is_cf {
            cf.project(&installed.project_id)
                .await
                .map(|p| p.title)
                .unwrap_or_else(|_| installed.title.clone())
        } else {
            mr.project(&installed.project_id)
                .await
                .map(|p| p.title)
                .unwrap_or_else(|_| installed.title.clone())
        };
        updates.push(UpdateInfo {
            project_id: installed.project_id.clone(),
            title,
            icon_url: installed.icon_url.clone(),
            current_version_id: installed.version_id.clone(),
            latest_version_id: latest.id,
            latest_version_name: latest.version_number,
            changelog: latest.changelog,
            project_type: installed.project_type.clone(),
        });
    }
    Ok(updates)
}

pub async fn apply_update(
    state: &Arc<AppState>,
    tx: EventTx,
    instance_id: &str,
    version_id: &str,
) -> Result<()> {
    let file = if version_id.starts_with("cf:") {
        let cf = cf_client(state);
        let version = cf.version(version_id).await?;
        cf.primary_file(&version).await?
    } else {
        let mr = mr_client(state).await;
        let version = mr.version(version_id).await?;
        mr.primary_file(&version).await?
    };
    install_resolved(state, tx, instance_id, vec![file], true).await?;
    Ok(())
}

pub async fn update_all(state: &Arc<AppState>, tx: EventTx, instance_id: &str) -> Result<usize> {
    let updates = check_updates(state, instance_id).await?;
    let count = updates.len();
    for u in updates {
        apply_update(state, tx.clone(), instance_id, &u.latest_version_id).await?;
    }
    Ok(count)
}

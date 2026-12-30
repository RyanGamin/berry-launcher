//! Main `eframe::App` host coordinating Berry's Tokio backend, GPU liquid glass
//! scene parameters, silk tab transitions, 3D parallax spring, and all screens.

use std::collections::HashMap;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use egui::{Color32, FontData, FontDefinitions, FontFamily, Pos2, Rect, Stroke, Vec2};

use crate::api::modrinth::{Project, SearchFilters, Version};
use crate::appearance::{AccentPalette, AccentTheme, BerryAppearance};
use crate::core::backups::Restored;
use crate::core::config::Settings;
use crate::core::download::Progress;
use crate::core::import::ImportCandidate;
use crate::core::instance::{Instance, LoaderKind, QuickPlay};
use crate::core::java::JavaRuntime;
use crate::core::launch::InstanceSummary;
use crate::core::paths::AppPaths;
use crate::core::scan::ScanReport;
use crate::core::servers::ServerEntry;
use crate::core::skin::SkinVariant;
use crate::events::{BackendEvent, EventTx, FilePickTag, ToastKind, UiMessage};
use crate::gpu::{mask_window_corners, paint_backdrop, paint_foreground_petals, FrameSceneParams};
use crate::services;
use crate::services::auth::PublicAccount;
use crate::services::discover::UpdateInfo;
use crate::services::extras::{
    AppInfo, ImportRequest, ScreenshotsFile, SkinCurrentResponse, VersionOption, WorldsOverview,
};
use crate::services::instance::{ContentEntry, CreateInstanceArgs};
use crate::state::AppState;
use crate::ui::art::{ArtAssets, BLOCK_TOKENS};
use crate::ui::motion::{Spring1D, Spring2D, TabTransition};
use crate::ui::{dialogs, discover, home, instance_detail, library, project_detail, topbar};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Home,
    Library,
    Discover,
    InstanceDetail(String),
    ProjectDetail(String),
}

/// Lightweight page tab tag for silky directional overlapping transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind {
    Home,
    Library,
    Discover,
    InstanceDetail,
    ProjectDetail,
}

impl PageKind {
    pub fn order(self) -> f32 {
        match self {
            Self::Home => 0.0,
            Self::Library | Self::InstanceDetail => 1.0,
            Self::Discover | Self::ProjectDetail => 2.0,
        }
    }

    pub fn scrim_target(self) -> f32 {
        match self {
            Self::Home => 0.0,
            Self::Library => 0.62,
            Self::Discover => 0.72,
            Self::InstanceDetail | Self::ProjectDetail => 0.78,
        }
    }
}

#[derive(Debug, Clone)]
pub struct InstallDialogState {
    pub project_id: String,
    pub title: String,
    pub project_type: String,
    pub version_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub kind: ToastKind,
    pub message: String,
    pub expires_at: Instant,
}

pub struct BerryApp {
    pub rt: tokio::runtime::Runtime,
    pub state: Arc<AppState>,
    pub rx: mpsc::Receiver<BackendEvent>,
    pub tx: EventTx,
    pub art: ArtAssets,

    // Appearance & GPU animations
    pub appearance: BerryAppearance,
    pub current_palette: AccentPalette,
    pub prev_bg_idx: usize,
    pub curr_bg_idx: usize,
    pub bg_blend: f32,
    pub start_time: Instant,
    pub parallax_spring: Spring2D,
    pub tab_pan_spring: Spring1D,
    pub scrim_spring: Spring1D,

    // Navigation and directional crossfade
    pub page: Page,
    pub page_transition: TabTransition<PageKind>,
    pub featured_id: Option<String>,

    // Data state
    pub instances: Vec<InstanceSummary>,
    pub accounts: Vec<PublicAccount>,
    pub running: Vec<String>,
    pub settings: Option<Settings>,
    pub settings_draft: Option<Settings>,
    pub app_info: Option<AppInfo>,
    pub java_runtimes: Vec<JavaRuntime>,
    pub java_installing: bool,
    pub mc_versions: Vec<VersionOption>,

    // Library state
    pub library_search: String,
    pub library_grid: bool,
    pub library_loader_filter: usize,

    // Discover state
    pub discover_initialized: bool,
    pub discover_source: String,
    pub discover_query: String,
    pub discover_type_idx: usize,
    pub discover_sort_idx: usize,
    discover_submitted_query: String,
    pub discover_feed: discover::Feed,

    // Project detail state
    pub project_detail: Option<Project>,
    pub project_detail_versions: Vec<Version>,
    pub project_detail_loading: bool,
    pub project_detail_error: Option<String>,

    // Instance detail state
    pub detail_instance: Option<Instance>,
    pub detail_draft: Option<Instance>,
    pub detail_content: Vec<ContentEntry>,
    pub detail_paths: HashMap<String, String>,
    pub detail_tab: usize,
    pub detail_content_filter: usize,
    pub detail_launch_preview: Option<String>,
    pub detail_updates: Vec<UpdateInfo>,
    pub detail_updates_loading: bool,
    pub detail_servers: Vec<ServerEntry>,
    pub new_server_name: String,
    pub new_server_ip: String,
    pub detail_worlds: Option<WorldsOverview>,
    pub detail_screenshots: Option<ScreenshotsFile>,
    pub console_lines: HashMap<String, Vec<(bool, String)>>,

    // Modals & Popups
    pub account_menu_open: bool,
    pub settings_open: bool,
    pub settings_tab: usize,
    pub sign_in_open: bool,
    pub sign_in_tab: usize,
    pub sign_in_device_open: bool,
    pub legacy_redirect: String,
    pub offline_username: String,
    pub login_busy: bool,
    pub login_error: Option<String>,
    pub device_code: Option<crate::core::auth::microsoft::DeviceCodeInfo>,

    pub skin_open: bool,
    pub skin_variant_idx: usize,
    pub skin_state: Option<SkinCurrentResponse>,

    pub new_inst_open: bool,
    pub new_inst_name: String,
    pub new_inst_version: String,
    pub new_inst_loader_idx: usize,
    pub new_inst_icon: Option<String>,
    pub new_inst_busy: bool,

    pub import_open: bool,
    pub import_candidates: Vec<ImportCandidate>,
    pub import_selected: Vec<bool>,
    pub import_busy: bool,

    pub install_dialog: Option<InstallDialogState>,
    pub install_target_id: Option<String>,
    pub install_pack_name: String,

    pub scan_open: bool,
    pub scan_loading: bool,
    pub scan_report: Option<ScanReport>,
    pub scan_error: Option<String>,

    pub quick_menu_id: Option<String>,
    pub confirm_delete_id: Option<(String, String)>,

    pub active_progress: Option<Progress>,
    pub toasts: Vec<ToastItem>,
    pub next_toast_id: u64,

    // Optional live visual capture hook (active only when BERRY_CAPTURE_PNG is set)
    capture_path: Option<String>,
    capture_optics: Option<f32>,
    capture_frames: u32,
    capture_requested: bool,
}

impl BerryApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        install_clean_visuals(&cc.egui_ctx);

        if let Some(rs) = &cc.wgpu_render_state {
            crate::gpu::init(rs);
        } else {
            log::warn!("wgpu render state unavailable — liquid glass shaders disabled");
        }

        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("berry-tokio")
            .build()
            .expect("failed to start Tokio runtime");

        let paths = AppPaths::discover();
        let mut appearance = BerryAppearance::load(&paths);
        let capture_path = std::env::var("BERRY_CAPTURE_PNG")
            .ok()
            .filter(|s| !s.is_empty());
        let capture_optics = capture_path.as_ref().and_then(|_| {
            std::env::var("BERRY_CAPTURE_OPTICS")
                .ok()?
                .parse::<f32>()
                .ok()
                .filter(|phase| phase.is_finite())
        });
        if capture_optics.is_some() && std::env::var_os("BERRY_CAPTURE_STRAIGHT_RAYS").is_some() {
            appearance.refraction = 0.0;
        }
        let capture_modal = std::env::var("BERRY_CAPTURE_MODAL").ok();
        if let Ok(theme_env) = std::env::var("BERRY_CAPTURE_THEME") {
            let next_accent = match theme_env.to_lowercase().as_str() {
                "rose" => Some(AccentTheme::Rose),
                "lilac" => Some(AccentTheme::Lilac),
                "sky" => Some(AccentTheme::Sky),
                "mint" => Some(AccentTheme::Mint),
                "berry" => Some(AccentTheme::Berry),
                _ => None,
            };
            if let Some(a) = next_accent {
                appearance.accent = a;
            }
        }
        let state = Arc::new(AppState::new(paths).expect("failed to initialize Aether AppState"));

        let (raw_tx, rx) = mpsc::channel();
        let tx = EventTx::new(raw_tx, Some(cc.egui_ctx.clone()));
        let art = ArtAssets::load(&cc.egui_ctx);

        let initial_bg = appearance.accent.bg_index();
        let initial_palette = appearance.accent.palette();

        let app = Self {
            rt,
            state,
            rx,
            tx,
            art,
            appearance,
            current_palette: initial_palette,
            prev_bg_idx: initial_bg,
            curr_bg_idx: initial_bg,
            bg_blend: 1.0,
            start_time: Instant::now(),
            parallax_spring: Spring2D::new(0.0, 0.0, 38.0, 12.5),
            tab_pan_spring: Spring1D::new(-1.0, 155.0, 24.0),
            scrim_spring: Spring1D::new(0.0, 190.0, 26.0),
            page: Page::Home,
            page_transition: TabTransition::new(PageKind::Home),
            featured_id: None,
            instances: vec![],
            accounts: vec![],
            running: vec![],
            settings: None,
            settings_draft: None,
            app_info: None,
            java_runtimes: vec![],
            java_installing: false,
            mc_versions: vec![],
            library_search: String::new(),
            library_grid: true,
            library_loader_filter: 0,
            discover_initialized: false,
            discover_source: "modrinth".into(),
            discover_query: String::new(),
            discover_type_idx: 0,
            discover_sort_idx: 0,
            discover_submitted_query: String::new(),
            discover_feed: discover::Feed::default(),
            project_detail: None,
            project_detail_versions: vec![],
            project_detail_loading: false,
            project_detail_error: None,
            detail_instance: None,
            detail_draft: None,
            detail_content: vec![],
            detail_paths: HashMap::new(),
            detail_tab: 0,
            detail_content_filter: 0,
            detail_launch_preview: None,
            detail_updates: vec![],
            detail_updates_loading: false,
            detail_servers: vec![],
            new_server_name: String::new(),
            new_server_ip: String::new(),
            detail_worlds: None,
            detail_screenshots: None,
            console_lines: HashMap::new(),
            account_menu_open: false,
            settings_open: false,
            settings_tab: 0,
            sign_in_open: false,
            sign_in_tab: 0,
            sign_in_device_open: false,
            legacy_redirect: String::new(),
            offline_username: String::new(),
            login_busy: false,
            login_error: None,
            device_code: None,
            skin_open: false,
            skin_variant_idx: 0,
            skin_state: None,
            new_inst_open: false,
            new_inst_name: String::new(),
            new_inst_version: "1.21.4".into(),
            new_inst_loader_idx: 1,
            new_inst_icon: Some(BLOCK_TOKENS[0].into()),
            new_inst_busy: false,
            import_open: false,
            import_candidates: vec![],
            import_selected: vec![],
            import_busy: false,
            install_dialog: None,
            install_target_id: None,
            install_pack_name: String::new(),
            scan_open: false,
            scan_loading: false,
            scan_report: None,
            scan_error: None,
            quick_menu_id: None,
            confirm_delete_id: None,
            active_progress: None,
            toasts: vec![],
            next_toast_id: 1,
            capture_path,
            capture_optics,
            capture_frames: 0,
            capture_requested: false,
        };
        let mut app = app;
        if let Some(modal) = capture_modal.as_deref() {
            match modal {
                "settings" => app.settings_open = true,
                "signin" => app.sign_in_open = true,
                _ => {}
            }
        }
        app.bootstrap_loads();
        if app.capture_path.is_some() {
            if let Ok(project) = std::env::var("BERRY_CAPTURE_PROJECT") {
                app.open_project_detail(&project);
            }
        }
        app
    }

    fn bootstrap_loads(&self) {
        self.refresh_instances();
        self.refresh_accounts();
        self.refresh_settings();
        self.refresh_java();
        self.load_versions();
    }

    pub fn active_account(&self) -> Option<&PublicAccount> {
        self.accounts
            .iter()
            .find(|a| a.active)
            .or_else(|| self.accounts.first())
    }

    pub fn set_accent(&mut self, next: AccentTheme) {
        if self.appearance.accent == next {
            return;
        }
        let prev_idx = self.curr_bg_idx;
        let next_idx = next.bg_index();
        self.appearance.accent = next;
        if prev_idx != next_idx {
            self.prev_bg_idx = prev_idx;
            self.curr_bg_idx = next_idx;
            self.bg_blend = 0.0;
        }
        self.appearance.save(&self.state.paths);
    }

    pub fn page_kind(&self) -> PageKind {
        match self.page {
            Page::Home => PageKind::Home,
            Page::Library => PageKind::Library,
            Page::Discover => PageKind::Discover,
            Page::InstanceDetail(_) => PageKind::InstanceDetail,
            Page::ProjectDetail(_) => PageKind::ProjectDetail,
        }
    }

    pub fn navigate(&mut self, next: Page) {
        let next_kind = match &next {
            Page::Home => PageKind::Home,
            Page::Library => PageKind::Library,
            Page::Discover => PageKind::Discover,
            Page::InstanceDetail(_) => PageKind::InstanceDetail,
            Page::ProjectDetail(_) => PageKind::ProjectDetail,
        };
        let dir = if next_kind.order() >= self.page_kind().order() {
            1.0
        } else {
            -1.0
        };
        self.page = next;
        self.page_transition.switch_to(next_kind, dir);
        self.tab_pan_spring.target = match next_kind {
            PageKind::Home => -1.0,
            PageKind::Library | PageKind::InstanceDetail => 0.0,
            PageKind::Discover | PageKind::ProjectDetail => 1.0,
        };
        self.scrim_spring.target = next_kind.scrim_target();
    }

    pub fn push_toast(&mut self, kind: ToastKind, message: impl Into<String>) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastItem {
            id,
            kind,
            message: message.into(),
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    // ---- Async service dispatchers -----------------------------------------

    pub fn refresh_instances(&self) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let list = services::instance::list(&state).await;
            tx.ui(UiMessage::InstancesLoaded(list));
            let running = state.running.read().await.clone();
            tx.ui(UiMessage::RunningUpdated(running));
        });
    }

    pub fn refresh_accounts(&self) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let accts = services::auth::list_accounts(&state).await;
            tx.ui(UiMessage::AccountsLoaded(accts));
        });
    }

    pub fn refresh_settings(&self) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let s = services::extras::settings_get(&state).await;
            let info = services::extras::app_info(&state).await;
            tx.ui(UiMessage::SettingsLoaded(s));
            tx.ui(UiMessage::AppInfoLoaded(info));
        });
    }

    pub fn refresh_java(&self) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let runtimes = services::extras::java_list(&state).await;
            tx.ui(UiMessage::JavaLoaded(runtimes));
        });
    }

    pub fn install_java(&mut self, major: u32) {
        self.java_installing = true;
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = services::extras::java_install(&state, tx.clone(), major)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::JavaInstalled(res));
        });
    }

    pub fn load_versions(&self) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let inc = state.settings.read().await.show_snapshots;
            if let Ok(vers) = services::extras::versions_list(&state, inc).await {
                tx.ui(UiMessage::VersionsLoaded(vers));
            }
        });
    }

    pub fn save_settings(&self) {
        let Some(draft) = self.settings_draft.clone() else {
            return;
        };
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match services::extras::settings_save(&state, draft).await {
                Ok(s) => {
                    tx.ui(UiMessage::SettingsLoaded(s));
                    tx.toast(ToastKind::Success, "Launcher settings saved");
                }
                Err(e) => tx.toast(ToastKind::Error, e.to_string()),
            }
        });
    }

    pub fn start_legacy_microsoft_login(&mut self) {
        self.login_busy = true;
        self.login_error = None;
        let redirect = self.legacy_redirect.trim().to_string();
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match services::auth::login_microsoft_legacy(&state, redirect).await {
                Ok(acct) => tx.ui(UiMessage::AccountLoggedIn(acct)),
                Err(e) => tx.ui(UiMessage::AccountLoginFailed(e.to_string())),
            }
        });
    }

    pub fn start_microsoft_login(&mut self) {
        self.login_busy = true;
        self.login_error = None;
        self.device_code = None;
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match services::auth::login_microsoft(&state, tx.clone()).await {
                Ok(acct) => tx.ui(UiMessage::AccountLoggedIn(acct)),
                Err(e) => tx.ui(UiMessage::AccountLoginFailed(e.to_string())),
            }
        });
    }

    pub fn start_offline_login(&mut self) {
        self.login_busy = true;
        self.login_error = None;
        let name = self.offline_username.trim().to_string();
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match services::auth::login_offline(&state, name, true).await {
                Ok(acct) => tx.ui(UiMessage::AccountLoggedIn(acct)),
                Err(e) => tx.ui(UiMessage::AccountLoginFailed(e.to_string())),
            }
        });
    }

    pub fn set_active_account(&self, uuid: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let uuid = uuid.to_string();
        self.rt.spawn(async move {
            match services::auth::set_active(&state, uuid).await {
                Ok(list) => tx.ui(UiMessage::AccountsLoaded(list)),
                Err(e) => tx.toast(ToastKind::Error, e.to_string()),
            }
        });
    }

    pub fn logout_account(&self, uuid: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let uuid = uuid.to_string();
        self.rt.spawn(async move {
            match services::auth::logout(&state, uuid).await {
                Ok(list) => tx.ui(UiMessage::AccountsLoaded(list)),
                Err(e) => tx.toast(ToastKind::Error, e.to_string()),
            }
        });
    }

    pub fn open_skin_dialog(&mut self) {
        self.skin_open = true;
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = services::extras::skin_current(&state)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::SkinLoaded(res));
        });
    }

    pub fn pick_skin_upload(&self, variant: SkinVariant) {
        let tx = self.tx.clone();
        let state = self.state.clone();
        self.rt.spawn(async move {
            let picked = rfd::AsyncFileDialog::new()
                .add_filter("PNG Skin", &["png"])
                .pick_file()
                .await;
            if let Some(f) = picked {
                let res = services::extras::skin_upload(
                    &state,
                    f.path().to_string_lossy().to_string(),
                    variant,
                )
                .await
                .map_err(|e| e.to_string());
                tx.ui(UiMessage::SkinUploaded(res));
            }
        });
    }

    pub fn open_new_instance(&mut self) {
        self.new_inst_open = true;
        self.new_inst_name.clear();
        if self.new_inst_version.is_empty() {
            self.new_inst_version = self
                .mc_versions
                .first()
                .map(|v| v.id.clone())
                .unwrap_or_else(|| "1.21.4".into());
        }
    }

    pub fn create_new_instance(&mut self) {
        self.new_inst_busy = true;
        let loader = match self.new_inst_loader_idx {
            1 => LoaderKind::Fabric,
            2 => LoaderKind::Quilt,
            3 => LoaderKind::Forge,
            4 => LoaderKind::NeoForge,
            _ => LoaderKind::Vanilla,
        };
        let args = CreateInstanceArgs {
            name: self.new_inst_name.clone(),
            game_version: self.new_inst_version.clone(),
            loader,
            loader_version: None,
            icon: self.new_inst_icon.clone(),
            group: None,
            tags: vec![],
            install_loader: loader != LoaderKind::Vanilla,
        };
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = services::instance::create(&state, tx.clone(), args)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::InstanceCreated(res));
        });
    }

    pub fn open_instance(&mut self, id: &str) {
        self.detail_tab = 0;
        self.detail_updates.clear();
        self.detail_launch_preview = None;
        self.navigate(Page::InstanceDetail(id.to_string()));
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            if let Ok(inst) = services::instance::get(&state, &id).await {
                let content = services::instance::content(&state, &id)
                    .await
                    .unwrap_or_default();
                let paths = services::instance::paths(&state, &id)
                    .await
                    .unwrap_or_default();
                tx.ui(UiMessage::InstanceDetailLoaded {
                    instance: inst,
                    content,
                    paths,
                });
            }
        });
    }

    pub fn on_detail_tab_selected(&mut self, id: &str, tab: usize) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        match tab {
            2 => {
                self.rt.spawn(async move {
                    let res = services::extras::servers_list(&state, &id)
                        .await
                        .map_err(|e| e.to_string());
                    tx.ui(UiMessage::ServersLoaded {
                        instance_id: id,
                        result: res,
                    });
                });
            }
            3 => {
                self.rt.spawn(async move {
                    let res = services::extras::worlds_overview(&state, &id)
                        .await
                        .map_err(|e| e.to_string());
                    tx.ui(UiMessage::WorldsLoaded {
                        instance_id: id,
                        result: res,
                    });
                });
            }
            4 => {
                self.rt.spawn(async move {
                    let res = services::extras::screenshots_list(&state, &id)
                        .await
                        .map_err(|e| e.to_string());
                    tx.ui(UiMessage::ScreenshotsLoaded {
                        instance_id: id,
                        result: res,
                    });
                });
            }
            5 => self.load_logs(&id),
            _ => {}
        }
    }

    pub fn save_instance_update(&self, inst: Instance) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = services::instance::update(&state, inst)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::InstanceUpdated(res));
        });
    }

    pub fn duplicate_instance(&self, id: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            match services::instance::duplicate(&state, &id, None).await {
                Ok(c) => {
                    tx.toast(ToastKind::Success, format!("Duplicated {}", c.name));
                    tx.send(BackendEvent::RefreshInstances);
                }
                Err(e) => tx.toast(ToastKind::Error, e.to_string()),
            }
        });
    }

    pub fn delete_instance(&self, id: &str, delete_files: bool) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            let res = services::instance::delete(&state, &id, delete_files)
                .await
                .map(|_| id)
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::InstanceDeleted(res));
        });
    }

    pub fn launch_instance(&self, id: &str, quick_play: Option<QuickPlay>) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            match services::launch::launch_instance(&state, tx.clone(), id.clone(), quick_play)
                .await
            {
                Ok(_) => {
                    let name = state
                        .instances
                        .read()
                        .await
                        .get(&id)
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|_| "Minecraft".into());
                    tx.ui(UiMessage::LaunchStarted { id, name });
                }
                Err(e) => tx.ui(UiMessage::LaunchFailed(e.to_string())),
            }
        });
    }

    pub fn preview_launch_command(&self, id: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            let cmd = services::launch::preview(&state, &id)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::LaunchPreview { id, command: cmd });
        });
    }

    pub fn load_logs(&self, id: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            if let Ok(text) = services::launch::logs(&state, &id, 400).await {
                tx.ui(UiMessage::LogsLoaded { id, text });
            }
        });
    }

    pub fn check_instance_updates(&mut self, id: &str) {
        self.detail_updates_loading = true;
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            let res = services::discover::check_updates(&state, &id)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::UpdatesChecked {
                instance_id: id,
                updates: res,
            });
        });
    }

    pub fn update_all_projects(&self, id: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            let res = services::discover::update_all(&state, tx.clone(), &id)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::UpdatesApplied {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn toggle_content_file(&self, id: &str, path: &str, enabled: bool) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let (id, path) = (id.to_string(), path.to_string());
        self.rt.spawn(async move {
            let res = services::instance::toggle_content(&state, &id, &path, enabled)
                .await
                .map(|_| "Updated".into())
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::ContentChanged {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn delete_content_file(&self, id: &str, path: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let (id, path) = (id.to_string(), path.to_string());
        self.rt.spawn(async move {
            let res = services::instance::delete_content(&state, &id, &path)
                .await
                .map(|_| "Removed file".into())
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::ContentChanged {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn save_servers(&self, id: &str, servers: Vec<ServerEntry>) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            let res = services::extras::servers_save(&state, &id, servers)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::ServersSaved {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn create_world_backup(&self, id: &str, world: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let (id, world) = (id.to_string(), world.to_string());
        self.rt.spawn(async move {
            let res = services::extras::world_backup_create(&state, &id, world)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::WorldsLoaded {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn restore_world_backup(&self, id: &str, file: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let (id, file) = (id.to_string(), file.to_string());
        self.rt.spawn(async move {
            let res: Result<Restored, String> =
                services::extras::world_backup_restore(&state, &id, file)
                    .await
                    .map_err(|e| e.to_string());
            tx.ui(UiMessage::WorldRestoreDone {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn delete_world_backup(&self, id: &str, file: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let (id, file) = (id.to_string(), file.to_string());
        self.rt.spawn(async move {
            let res = services::extras::world_backup_delete(&state, &id, file)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::WorldsLoaded {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn delete_screenshot(&self, id: &str, name: &str) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let (id, name) = (id.to_string(), name.to_string());
        self.rt.spawn(async move {
            let res = services::extras::screenshot_delete(&state, &id, &name)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::ScreenshotsLoaded {
                instance_id: id,
                result: res,
            });
        });
    }

    pub fn restart_discover(&mut self) {
        self.discover_initialized = true;
        self.discover_submitted_query = self.discover_query.trim().to_string();
        self.discover_feed.reset();
        self.request_discover_batch(0);
    }

    pub fn load_more_discover(&mut self) {
        if !self.discover_feed.loading {
            if let Some(offset) = self.discover_feed.next_offset {
                self.request_discover_batch(offset);
            }
        }
    }

    fn request_discover_batch(&mut self, offset: u32) {
        self.discover_feed.seq += 1;
        let seq = self.discover_feed.seq;
        self.discover_feed.loading = true;
        self.discover_feed.error = None;
        let pt = discover::PROJECT_TYPES[self.discover_type_idx]
            .1
            .to_string();
        let index = match self.discover_sort_idx {
            1 => "downloads",
            2 => "updated",
            3 => "newest",
            _ => "relevance",
        };
        let filters = SearchFilters {
            query: self.discover_submitted_query.clone(),
            project_type: Some(pt),
            index: Some(index.into()),
            ..Default::default()
        };
        let source = self.discover_source.clone();
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = services::discover::search(
                &state,
                filters,
                &source,
                discover::RESULT_BATCH_SIZE,
                offset,
            )
            .await
            .map_err(|e| e.to_string());
            tx.ui(UiMessage::DiscoverSearchDone {
                seq,
                offset,
                result: res,
            });
        });
    }

    pub fn open_project_detail(&mut self, id: &str) {
        self.project_detail_loading = true;
        self.project_detail_error = None;
        self.project_detail = None;
        self.project_detail_versions.clear();
        self.navigate(Page::ProjectDetail(id.to_string()));
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            match services::discover::project_detail(&state, &id).await {
                Ok((proj, vers)) => tx.ui(UiMessage::ProjectDetailLoaded {
                    id,
                    project: Ok(proj),
                    versions: vers,
                }),
                Err(e) => tx.ui(UiMessage::ProjectDetailLoaded {
                    id,
                    project: Err(e.to_string()),
                    versions: vec![],
                }),
            }
        });
    }

    pub fn open_install_dialog(&mut self, project_id: String, title: String, project_type: String) {
        self.open_install_dialog_version(project_id, title, project_type, None);
    }

    pub fn open_install_dialog_version(
        &mut self,
        project_id: String,
        title: String,
        project_type: String,
        version_id: Option<String>,
    ) {
        self.install_pack_name = title.clone();
        self.install_target_id = self
            .featured_id
            .clone()
            .or_else(|| self.instances.first().map(|s| s.id.clone()));
        self.install_dialog = Some(InstallDialogState {
            project_id,
            title,
            project_type,
            version_id,
        });
    }

    pub fn confirm_install_project(
        &self,
        inst_id: String,
        project_id: String,
        version_id: Option<String>,
    ) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = services::discover::install_project(
                &state,
                tx.clone(),
                &inst_id,
                &project_id,
                version_id,
            )
            .await
            .map_err(|e| e.to_string());
            tx.ui(UiMessage::ProjectInstalled(res));
        });
    }

    pub fn confirm_install_modpack(
        &self,
        project_id: String,
        version_id: Option<String>,
        name: String,
    ) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        let opt_name = if name.trim().is_empty() {
            None
        } else {
            Some(name.trim().to_string())
        };
        self.rt.spawn(async move {
            let res = services::discover::install_modpack(
                &state,
                tx.clone(),
                &project_id,
                version_id,
                opt_name,
            )
            .await
            .map_err(|e| e.to_string());
            tx.ui(UiMessage::ModpackCreated(res));
        });
    }

    pub fn run_scan(&mut self, id: &str) {
        self.scan_open = true;
        self.scan_loading = true;
        self.scan_error = None;
        self.scan_report = None;
        let state = self.state.clone();
        let tx = self.tx.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            let res = services::extras::scan_instance(&state, &id)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::ScanDone {
                instance_id: id,
                report: res,
            });
        });
    }

    pub fn open_import_dialog(&mut self) {
        self.import_open = true;
        self.scan_launchers();
    }

    pub fn scan_launchers(&self) {
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = services::extras::import_scan(&state)
                .await
                .map_err(|e| e.to_string());
            tx.ui(UiMessage::ImportScanDone(res));
        });
    }

    pub fn run_import_selected(&mut self) {
        self.import_busy = true;
        let reqs: Vec<ImportRequest> = self
            .import_candidates
            .iter()
            .zip(self.import_selected.iter())
            .filter(|(_, sel)| **sel)
            .map(|(c, _)| ImportRequest {
                source: c.kind,
                name: c.name.clone(),
                path: c.path.clone(),
                game_version: c.game_version.clone().unwrap_or_else(|| "1.21.4".into()),
                loader: c.loader.unwrap_or(LoaderKind::Vanilla),
                loader_version: c.loader_version.clone(),
                icon: c.icon.clone(),
            })
            .collect();
        let state = self.state.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let outcome = services::extras::import_instances(&state, tx.clone(), reqs).await;
            tx.ui(UiMessage::ImportComplete(Ok(outcome)));
        });
    }

    // ---- Native file pickers (`rfd`) ---------------------------------------

    pub fn pick_instance_icon(&self, edit_id: Option<String>) {
        let tx = self.tx.clone();
        let tag = match edit_id {
            Some(id) => FilePickTag::InstanceIconEdit(id),
            None => FilePickTag::InstanceIconNew,
        };
        self.rt.spawn(async move {
            if let Some(f) = rfd::AsyncFileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
                .await
            {
                tx.ui(UiMessage::FilePicked {
                    tag,
                    paths: vec![f.path().to_string_lossy().to_string()],
                });
            }
        });
    }

    pub fn pick_import_modpack(&self) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Some(f) = rfd::AsyncFileDialog::new()
                .add_filter("Modpack", &["mrpack", "zip"])
                .pick_file()
                .await
            {
                tx.ui(UiMessage::FilePicked {
                    tag: FilePickTag::ImportModpack,
                    paths: vec![f.path().to_string_lossy().to_string()],
                });
            }
        });
    }

    pub fn pick_import_folder(&self) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Some(f) = rfd::AsyncFileDialog::new().pick_folder().await {
                tx.ui(UiMessage::FilePicked {
                    tag: FilePickTag::ImportFolder,
                    paths: vec![f.path().to_string_lossy().to_string()],
                });
            }
        });
    }

    pub fn pick_import_content_files(&self, inst_id: &str, folder: &str) {
        let tx = self.tx.clone();
        let (inst_id, folder) = (inst_id.to_string(), folder.to_string());
        self.rt.spawn(async move {
            if let Some(files) = rfd::AsyncFileDialog::new()
                .add_filter("Minecraft content", &["jar", "zip"])
                .pick_files()
                .await
            {
                tx.ui(UiMessage::FilePicked {
                    tag: FilePickTag::ImportContentFiles(inst_id, folder),
                    paths: files
                        .into_iter()
                        .map(|f| f.path().to_string_lossy().to_string())
                        .collect(),
                });
            }
        });
    }

    pub fn pick_export_modpack(&self, inst_id: &str) {
        let tx = self.tx.clone();
        let inst_id = inst_id.to_string();
        self.rt.spawn(async move {
            if let Some(f) = rfd::AsyncFileDialog::new()
                .set_file_name("berry-pack.mrpack")
                .add_filter("Modrinth Pack", &["mrpack"])
                .save_file()
                .await
            {
                tx.ui(UiMessage::FilePicked {
                    tag: FilePickTag::ExportModpack(inst_id),
                    paths: vec![f.path().to_string_lossy().to_string()],
                });
            }
        });
    }

    pub fn pick_java_exe(&self) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Some(f) = rfd::AsyncFileDialog::new().pick_file().await {
                tx.ui(UiMessage::FilePicked {
                    tag: FilePickTag::JavaExecutable,
                    paths: vec![f.path().to_string_lossy().to_string()],
                });
            }
        });
    }

    pub fn reveal_path(&mut self, path: &str) {
        if let Err(e) = services::extras::reveal_path(path) {
            self.push_toast(ToastKind::Error, e.to_string());
        }
    }

    pub fn open_url(&mut self, url: &str) {
        if let Err(e) = services::extras::open_url(url) {
            self.push_toast(ToastKind::Error, e.to_string());
        }
    }

    // ---- Event drain -------------------------------------------------------

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                BackendEvent::Progress(p) => {
                    if p.finished {
                        self.active_progress = None;
                    } else {
                        self.active_progress = Some(p);
                    }
                }
                BackendEvent::GameOutput(out) => {
                    let buf = self.console_lines.entry(out.instance_id).or_default();
                    buf.push((
                        matches!(out.stream, crate::core::launch::OutputStream::Stderr),
                        out.line,
                    ));
                    if buf.len() > 2000 {
                        let drop_n = buf.len() - 2000;
                        buf.drain(0..drop_n);
                    }
                }
                BackendEvent::GameExit(exit) => {
                    self.running.retain(|e| e != &exit.instance_id);
                    let state = self.state.clone();
                    let id = exit.instance_id.clone();
                    self.rt.spawn(async move {
                        let _ = services::launch::mark_stopped(&state, &id).await;
                    });
                    self.push_toast(
                        ToastKind::Info,
                        format!(
                            "Game closed (code {})",
                            exit.code
                                .map(|c| c.to_string())
                                .unwrap_or_else(|| "?".into())
                        ),
                    );
                }
                BackendEvent::DeviceCode(info) => {
                    self.device_code = Some(info);
                }
                BackendEvent::Toast { kind, message } => self.push_toast(kind, message),
                BackendEvent::RefreshInstances => self.refresh_instances(),
                BackendEvent::RefreshAccounts => self.refresh_accounts(),
                BackendEvent::RefreshJava => self.refresh_java(),
                BackendEvent::RefreshSettings => self.refresh_settings(),
                BackendEvent::ImageLoaded {
                    key,
                    width,
                    height,
                    rgba,
                } => {
                    self.art.insert_loaded(ctx, key, width, height, rgba);
                }
                BackendEvent::ImageFailed { key } => self.art.mark_failed(key),
                BackendEvent::Ui(msg) => self.handle_ui_msg(msg),
            }
        }
        let now = Instant::now();
        self.toasts.retain(|t| t.expires_at > now);
    }

    fn handle_ui_msg(&mut self, msg: UiMessage) {
        match msg {
            UiMessage::InstancesLoaded(list) => {
                if self.featured_id.is_none()
                    || !list
                        .iter()
                        .any(|s| Some(&s.id) == self.featured_id.as_ref())
                {
                    self.featured_id = list.first().map(|s| s.id.clone());
                }
                self.instances = list;
            }
            UiMessage::InstanceDetailLoaded {
                instance,
                content,
                paths,
            } => {
                self.detail_draft = Some(instance.clone());
                self.detail_instance = Some(instance);
                self.detail_content = content;
                self.detail_paths = paths;
            }
            UiMessage::AccountsLoaded(list) => self.accounts = list,
            UiMessage::AccountLoggedIn(acct) => {
                self.login_busy = false;
                self.sign_in_open = false;
                self.sign_in_device_open = false;
                self.device_code = None;
                self.legacy_redirect.clear();
                self.offline_username.clear();
                self.push_toast(
                    ToastKind::Success,
                    format!("Signed in as {}", acct.username),
                );
                self.refresh_accounts();
            }
            UiMessage::AccountLoginFailed(e) => {
                self.login_busy = false;
                self.login_error = Some(e);
            }
            UiMessage::SettingsLoaded(s) => {
                self.settings_draft = Some(s.clone());
                self.settings = Some(s);
            }
            UiMessage::AppInfoLoaded(info) => self.app_info = Some(info),
            UiMessage::JavaLoaded(rts) => self.java_runtimes = rts,
            UiMessage::JavaInstalled(res) => {
                self.java_installing = false;
                match res {
                    Ok(rt) => {
                        self.push_toast(ToastKind::Success, format!("Java {} installed", rt.major));
                        self.refresh_java();
                    }
                    Err(e) => self.push_toast(ToastKind::Error, e),
                }
            }
            UiMessage::VersionsLoaded(vers) => self.mc_versions = vers,
            UiMessage::LoaderVersionsLoaded { .. } => {}
            UiMessage::DiscoverSearchDone {
                seq,
                offset,
                result,
            } => {
                self.discover_feed.receive(seq, offset, result);
            }
            UiMessage::ProjectDetailLoaded {
                project, versions, ..
            } => {
                self.project_detail_loading = false;
                match project {
                    Ok(p) => {
                        self.project_detail = Some(p);
                        self.project_detail_versions = versions;
                    }
                    Err(e) => self.project_detail_error = Some(e),
                }
            }
            UiMessage::ProjectInstalled(res) => match res {
                Ok(title) => {
                    self.push_toast(ToastKind::Success, format!("Installed {title}"));
                    self.refresh_instances();
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::ModpackCreated(res) => match res {
                Ok(inst) => {
                    self.push_toast(ToastKind::Success, format!("Created modpack {}", inst.name));
                    self.refresh_instances();
                    self.open_instance(&inst.id);
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::InstanceCreated(res) => {
                self.new_inst_busy = false;
                match res {
                    Ok(inst) => {
                        self.new_inst_open = false;
                        self.featured_id = Some(inst.id.clone());
                        self.push_toast(ToastKind::Success, format!("Created {}", inst.name));
                        self.refresh_instances();
                    }
                    Err(e) => self.push_toast(ToastKind::Error, e),
                }
            }
            UiMessage::InstanceUpdated(res) => match res {
                Ok(inst) => {
                    self.detail_draft = Some(inst.clone());
                    self.detail_instance = Some(inst);
                    self.push_toast(ToastKind::Success, "Instance settings saved");
                    self.refresh_instances();
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::InstanceDeleted(res) => match res {
                Ok(_) => {
                    self.push_toast(ToastKind::Success, "Instance deleted");
                    self.refresh_instances();
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::LaunchStarted { id, name } => {
                if !self.running.contains(&id) {
                    self.running.push(id);
                }
                self.push_toast(ToastKind::Success, format!("Launching {name}…"));
            }
            UiMessage::LaunchFailed(e) => self.push_toast(ToastKind::Error, e),
            UiMessage::LaunchPreview { command, .. } => match command {
                Ok(cmd) => self.detail_launch_preview = Some(cmd),
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::LogsLoaded { id, text } => {
                let buf = self.console_lines.entry(id).or_default();
                buf.clear();
                if let Some(t) = text {
                    for line in t.lines() {
                        buf.push((line.contains("ERROR"), line.to_string()));
                    }
                }
            }
            UiMessage::RunningUpdated(list) => self.running = list,
            UiMessage::UpdatesChecked { updates, .. } => {
                self.detail_updates_loading = false;
                match updates {
                    Ok(u) => {
                        let count = u.len();
                        self.detail_updates = u;
                        self.push_toast(
                            ToastKind::Info,
                            if count == 0 {
                                "All projects up to date".into()
                            } else {
                                format!("{count} update(s) available")
                            },
                        );
                    }
                    Err(e) => self.push_toast(ToastKind::Error, e),
                }
            }
            UiMessage::UpdatesApplied {
                instance_id,
                result,
            } => match result {
                Ok(n) => {
                    self.detail_updates.clear();
                    self.push_toast(ToastKind::Success, format!("Updated {n} project(s)"));
                    self.open_instance(&instance_id);
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::ScanDone { report, .. } => {
                self.scan_loading = false;
                match report {
                    Ok(r) => self.scan_report = Some(r),
                    Err(e) => self.scan_error = Some(e),
                }
            }
            UiMessage::ServersLoaded { result, .. } | UiMessage::ServersSaved { result, .. } => {
                match result {
                    Ok(sf) => self.detail_servers = sf.servers,
                    Err(e) => self.push_toast(ToastKind::Error, e),
                }
            }
            UiMessage::WorldsLoaded { result, .. } => match result {
                Ok(ov) => self.detail_worlds = Some(ov),
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::WorldRestoreDone {
                instance_id,
                result,
            } => match result {
                Ok(r) => {
                    self.push_toast(ToastKind::Success, format!("Restored {}", r.world));
                    self.on_detail_tab_selected(&instance_id, 3);
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::ScreenshotsLoaded { result, .. } => match result {
                Ok(sf) => self.detail_screenshots = Some(sf),
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::ImportScanDone(res) => match res {
                Ok(scan) => {
                    self.import_selected = vec![false; scan.candidates.len()];
                    self.import_candidates = scan.candidates;
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::ImportInspectDone(res) => {
                if let Ok(cands) = res {
                    for c in cands {
                        self.import_candidates.push(c);
                        self.import_selected.push(true);
                    }
                }
            }
            UiMessage::ImportComplete(res) => {
                self.import_busy = false;
                match res {
                    Ok(out) => {
                        self.push_toast(
                            ToastKind::Success,
                            format!("Imported {} instance(s)", out.imported.len()),
                        );
                        self.refresh_instances();
                        if out.failed.is_empty() {
                            self.import_open = false;
                        }
                    }
                    Err(e) => self.push_toast(ToastKind::Error, e),
                }
            }
            UiMessage::ModpackPreviewDone(_) => {}
            UiMessage::SkinLoaded(res) => {
                if let Ok(s) = res {
                    self.skin_state = Some(s);
                }
            }
            UiMessage::SkinUploaded(res) => match res {
                Ok(s) => {
                    self.skin_state = Some(s);
                    self.push_toast(ToastKind::Success, "Skin updated!");
                    self.refresh_accounts();
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
            UiMessage::FilePicked { tag, paths } => self.handle_file_picked(tag, paths),
            UiMessage::DependenciesLoaded { .. } => {}
            UiMessage::ContentChanged {
                instance_id,
                result,
            } => match result {
                Ok(m) => {
                    self.push_toast(ToastKind::Info, m);
                    let state = self.state.clone();
                    let tx = self.tx.clone();
                    self.rt.spawn(async move {
                        if let Ok(inst) = services::instance::get(&state, &instance_id).await {
                            let content = services::instance::content(&state, &instance_id)
                                .await
                                .unwrap_or_default();
                            let paths = services::instance::paths(&state, &instance_id)
                                .await
                                .unwrap_or_default();
                            tx.ui(UiMessage::InstanceDetailLoaded {
                                instance: inst,
                                content,
                                paths,
                            });
                        }
                    });
                }
                Err(e) => self.push_toast(ToastKind::Error, e),
            },
        }
    }

    fn handle_file_picked(&mut self, tag: FilePickTag, paths: Vec<String>) {
        let Some(first) = paths.first().cloned() else {
            return;
        };
        match tag {
            FilePickTag::InstanceIconNew => self.new_inst_icon = Some(first),
            FilePickTag::InstanceIconEdit(_) => {
                if let Some(d) = &mut self.detail_draft {
                    d.icon = Some(first);
                }
            }
            FilePickTag::ImportModpack => {
                let state = self.state.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let res = services::instance::modpack_import(&state, tx.clone(), first, None)
                        .await
                        .map_err(|e| e.to_string());
                    tx.ui(UiMessage::ModpackCreated(res));
                });
            }
            FilePickTag::ImportFolder => {
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let res = services::extras::import_inspect(first)
                        .await
                        .map_err(|e| e.to_string());
                    tx.ui(UiMessage::ImportInspectDone(res));
                });
            }
            FilePickTag::ImportContentFiles(id, folder) => {
                let state = self.state.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let res = services::instance::import_files(&state, &id, paths, folder)
                        .await
                        .map(|n| format!("Imported {n} file(s)"))
                        .map_err(|e| e.to_string());
                    tx.ui(UiMessage::ContentChanged {
                        instance_id: id,
                        result: res,
                    });
                });
            }
            FilePickTag::ExportModpack(id) => {
                let state = self.state.clone();
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    match services::instance::modpack_export(&state, &id, &first).await {
                        Ok(_) => tx.toast(ToastKind::Success, "Exported .mrpack"),
                        Err(e) => tx.toast(ToastKind::Error, e.to_string()),
                    }
                });
            }
            FilePickTag::JavaExecutable => {
                if let Some(d) = &mut self.settings_draft {
                    d.java_path = Some(first);
                }
            }
            FilePickTag::SkinUpload => {}
        }
    }

    fn draw_page_kind(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        kind: PageKind,
        alpha: f32,
        offset_x: f32,
    ) {
        if alpha <= 0.01 {
            return;
        }
        match kind {
            PageKind::Home => home::draw(self, ui, rect, alpha, offset_x),
            PageKind::Library => library::draw(self, ui, rect, alpha, offset_x),
            PageKind::Discover => discover::draw(self, ui, rect, alpha, offset_x),
            PageKind::InstanceDetail => instance_detail::draw(self, ui, rect, alpha, offset_x),
            PageKind::ProjectDetail => project_detail::draw(self, ui, rect, alpha, offset_x),
        }
    }
}

impl eframe::App for BerryApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
        let time = self.start_time.elapsed().as_secs_f32();
        self.drain_events(ctx);

        // Native frameless window edge/corner resize handles (outer 6px)
        self.handle_window_resize(ctx);

        // 4. Single-contour liquid glass modals, progress pill & toasts
        // (capture screenshot handling lives below after draw_all)

        // Native drag-and-drop content files onto Instance Detail!
        let dropped: Vec<_> = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            if let Some(inst) = &self.detail_instance {
                let paths: Vec<String> = dropped
                    .into_iter()
                    .filter_map(|f| f.path.map(|p| p.to_string_lossy().to_string()))
                    .collect();
                if !paths.is_empty() {
                    let id = inst.id.clone();
                    let state = self.state.clone();
                    let tx = self.tx.clone();
                    self.rt.spawn(async move {
                        let res =
                            services::instance::import_files(&state, &id, paths, "mods".into())
                                .await
                                .map(|n| format!("Dropped {n} file(s)"))
                                .map_err(|e| e.to_string());
                        tx.ui(UiMessage::ContentChanged {
                            instance_id: id,
                            result: res,
                        });
                    });
                }
            }
        }

        // Smooth palette interpolation across accent switches (~550ms feel)
        let target_pal = self.appearance.accent.palette();
        self.current_palette = self
            .current_palette
            .lerp(target_pal, (dt * 7.2).clamp(0.0, 1.0));

        // Smooth AI background cross-fade (~650ms)
        if self.bg_blend < 1.0 {
            self.bg_blend = (self.bg_blend + dt * 1.65).min(1.0);
        }

        // 3D Parallax damped mouse tracking
        let screen = ctx.screen_rect();
        let mouse_pos = ctx.input(|i| i.pointer.hover_pos().unwrap_or(screen.center()));
        let mx = ((mouse_pos.x / screen.width().max(1.0)) * 2.0 - 1.0).clamp(-1.0, 1.0);
        let my = ((mouse_pos.y / screen.height().max(1.0)) * 2.0 - 1.0).clamp(-1.0, 1.0);
        let par_mul = if self.appearance.parallax_3d {
            (self.appearance.parallax_strength / 100.0).clamp(0.0, 1.5)
        } else {
            0.0
        };
        self.parallax_spring.set_target(mx * par_mul, my * par_mul);
        self.parallax_spring.update(dt);
        let panning = self.tab_pan_spring.update(dt);
        let shading = self.scrim_spring.update(dt);

        // Request smooth continuous refresh when petals, cross-fades, or springs are active
        if self.appearance.petals || self.bg_blend < 1.0 || panning || shading {
            ctx.request_repaint();
        } else if self.appearance.parallax_3d {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        let (hue_shift_rad, sat_mul) = self.appearance.accent.custom_hue_shift_rad();
        let custom_mode = matches!(self.appearance.accent, AccentTheme::Custom(_));

        // 1. Background pass: Cherry Grove + theme crossfade + 3D parallax + Kawase blur
        let scene = FrameSceneParams {
            time,
            prev_bg: self.prev_bg_idx,
            curr_bg: self.curr_bg_idx,
            bg_blend: self.bg_blend,
            parallax_offset: self.parallax_spring.array(),
            tab_pan: self.tab_pan_spring.value,
            parallax_enabled: self.appearance.parallax_3d,
            tint_strength: self.appearance.tint,
            grove_sky: self.appearance.grove_sky,
            blur_px: self.appearance.blur,
            glass_profile: self.appearance.glass_profile,
            tint_glass: self.appearance.tint_glass,
            refraction_mul: self.appearance.refraction / 100.0,
            page_scrim: self.scrim_spring.value,
            petals_enabled: self.appearance.petals,
            custom_mode,
            hue_shift_rad,
            sat_mul,
            palette: self.current_palette,
        };
        paint_backdrop(
            &ctx.layer_painter(egui::LayerId::background()),
            screen,
            scene,
        );

        // 2. Central frameless canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if let Some(phase) = self.capture_optics {
                    draw_optics_probe(ui.painter(), screen, phase);
                    return;
                }
                let gutter_x = (screen.width() * 0.042).clamp(28.0, 62.0);
                let top_y = (screen.height() * 0.032).clamp(18.0, 30.0);
                let bar_rect = Rect::from_min_max(
                    Pos2::new(screen.min.x + gutter_x, screen.min.y + top_y),
                    Pos2::new(screen.max.x - gutter_x, screen.min.y + top_y + 52.0),
                );
                // The navigation owns its hit-testing layer while pages overlap.
                egui::Area::new(egui::Id::new("berry_topbar"))
                    .order(egui::Order::Middle)
                    .fixed_pos(bar_rect.min)
                    .sense(egui::Sense::hover())
                    .show(ctx, |bar_ui| {
                        bar_ui.set_min_size(bar_rect.size());
                        topbar::draw(self, bar_ui, bar_rect);
                    });

                let content_rect = Rect::from_min_max(
                    Pos2::new(screen.min.x + gutter_x, bar_rect.max.y + 20.0),
                    Pos2::new(screen.max.x - gutter_x, screen.max.y - 28.0),
                );

                let (outgoing, incoming) = self.page_transition.poses(Instant::now());
                if let Some((previous, pose)) = outgoing {
                    ctx.request_repaint();
                    let mut old_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(previous as u8)
                            .max_rect(content_rect)
                            .disabled(),
                    );
                    self.draw_page_kind(&mut old_ui, content_rect, previous, pose.alpha, pose.x);
                }

                let current = self.page_kind();
                let mut page_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(current as u8)
                        .max_rect(content_rect),
                );
                self.draw_page_kind(
                    &mut page_ui,
                    content_rect,
                    current,
                    incoming.alpha,
                    incoming.x,
                );
                if current != self.page_kind() {
                    ctx.request_repaint();
                }
            });

        // 3. Soft translucent foreground depth petals (when 3D parallax + petals enabled)
        if self.appearance.petals && self.appearance.parallax_3d {
            paint_foreground_petals(
                &ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("berry_fg_petals"),
                )),
                screen,
                true,
            );
        }

        // 4. Single-contour liquid glass modals, progress pill & toasts
        dialogs::draw_all(self, ctx);
        mask_window_corners(
            &ctx.layer_painter(egui::LayerId::new(
                egui::Order::Debug,
                egui::Id::new("window_corners"),
            )),
            screen,
        );

        // Optional live screenshot verification hook (inactive during normal launches)
        if let Some(path) = self.capture_path.clone() {
            if !self.project_detail_loading {
                self.capture_frames += 1;
            }
            ctx.request_repaint();
            if self.capture_frames == 30 && !self.capture_requested {
                self.capture_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let captured = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = captured {
                let (w, h) = (img.width() as u32, img.height() as u32);
                let mut raw = Vec::with_capacity((w * h * 4) as usize);
                for px in &img.pixels {
                    raw.extend_from_slice(&px.to_array());
                }
                if let Some(buf) = image::RgbaImage::from_raw(w, h, raw) {
                    if let Err(e) = buf.save(&path) {
                        log::error!("Failed to save capture PNG {path}: {e}");
                    } else {
                        log::info!("Saved live capture PNG {path} ({w}x{h})");
                    }
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// Native capture fixture. The graphics are egui meshes painted before the
/// lens, so a wallpaper-only snapshot cannot pass the optics comparison.
fn draw_optics_probe(painter: &egui::Painter, screen: egui::Rect, phase: f32) {
    use crate::gpu::{paint_liquid_glass, GlassKind};
    use crate::ui::widgets::bold_font;
    use egui::{pos2, vec2, Align2, Color32, Rect, Stroke};

    let center = screen.center();
    let field = Rect::from_center_size(center, vec2(790.0, 360.0));
    let background = painter.with_clip_rect(field);
    painter.rect_filled(field, 0.0, Color32::from_rgb(21, 23, 37));
    let colors = [
        Color32::from_rgb(255, 91, 122),
        Color32::from_rgb(95, 231, 215),
        Color32::from_rgb(255, 223, 124),
    ];
    for i in 0..20 {
        let x = field.min.x - 55.0 + i as f32 * 47.0 + phase.rem_euclid(47.0);
        background.line_segment(
            [pos2(x, field.max.y), pos2(x + 110.0, field.min.y)],
            Stroke::new(10.0, colors[i % colors.len()]),
        );
    }
    for i in -1..=1 {
        background.text(
            center + vec2(phase, i as f32 * 82.0),
            Align2::CENTER_CENTER,
            "MOVING BACKDROP",
            bold_font(43.0),
            Color32::WHITE,
        );
    }
    let lens = Rect::from_center_size(center, vec2(436.0, 236.0));
    paint_liquid_glass(
        painter,
        lens,
        66.0,
        GlassKind::Panel,
        0.0,
        0.0,
        1.0,
        0.12,
        0.18,
    );
}

impl BerryApp {
    fn handle_window_resize(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let screen = ctx.screen_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let m = 6.0;
        let left = pos.x - screen.min.x <= m;
        let right = screen.max.x - pos.x <= m;
        let top = pos.y - screen.min.y <= m;
        let bottom = screen.max.y - pos.y <= m;

        use egui::ResizeDirection::*;
        let dir = match (left, right, top, bottom) {
            (true, _, true, _) => Some(NorthWest),
            (_, true, true, _) => Some(NorthEast),
            (true, _, _, true) => Some(SouthWest),
            (_, true, _, true) => Some(SouthEast),
            (true, _, _, _) => Some(West),
            (_, true, _, _) => Some(East),
            (_, _, true, _) => Some(North),
            (_, _, _, true) => Some(South),
            _ => None,
        };
        if let Some(d) = dir {
            ctx.set_cursor_icon(match d {
                NorthWest | SouthEast => egui::CursorIcon::ResizeNwSe,
                NorthEast | SouthWest => egui::CursorIcon::ResizeNeSw,
                North | South => egui::CursorIcon::ResizeVertical,
                East | West => egui::CursorIcon::ResizeHorizontal,
            });
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "DMSansRegular".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/DMSans_400Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "DMSansBold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/DMSans_700Bold.ttf"
        ))),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "DMSansRegular".to_owned());
    fonts
        .families
        .entry(FontFamily::Name("DMSansBold".into()))
        .or_default()
        .insert(0, "DMSansBold".to_owned());
    ctx.set_fonts(fonts);
}

fn install_clean_visuals(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::TRANSPARENT;
    v.window_stroke = Stroke::NONE;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 142, 196, 90);
    v.selection.stroke = Stroke::NONE;
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.open.bg_stroke = Stroke::NONE;
    // Sleek minimal floating scrollbars with NO black corner!
    ctx.style_mut(|s| {
        s.visuals = v;
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.floating_width = 6.0;
        s.spacing.scroll.bar_width = 6.0;
        s.spacing.scroll.handle_min_length = 28.0;
        s.spacing.button_padding = Vec2::ZERO;
    });
}

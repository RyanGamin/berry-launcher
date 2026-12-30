//! Typed async event bus between the Tokio backend and the native `egui` UI.

use std::sync::mpsc;

use crate::core::auth::microsoft::DeviceCodeInfo;
use crate::core::download::Progress;
use crate::core::launch::{GameExit, GameOutput};

#[derive(Debug, Clone)]
pub enum BackendEvent {
    Progress(Progress),
    GameOutput(GameOutput),
    GameExit(GameExit),
    DeviceCode(DeviceCodeInfo),
    Toast {
        kind: ToastKind,
        message: String,
    },
    RefreshInstances,
    RefreshAccounts,
    RefreshJava,
    RefreshSettings,
    ImageLoaded {
        key: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    ImageFailed {
        key: String,
    },
    /// Generic typed action results sent from background tasks back to UI state.
    Ui(UiMessage),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub enum UiMessage {
    InstancesLoaded(Vec<crate::core::launch::InstanceSummary>),
    InstanceDetailLoaded {
        instance: crate::core::instance::Instance,
        content: Vec<crate::services::instance::ContentEntry>,
        paths: std::collections::HashMap<String, String>,
    },
    AccountsLoaded(Vec<crate::services::auth::PublicAccount>),
    AccountLoggedIn(crate::services::auth::PublicAccount),
    AccountLoginFailed(String),
    SettingsLoaded(crate::core::config::Settings),
    AppInfoLoaded(crate::services::extras::AppInfo),
    JavaLoaded(Vec<crate::core::java::JavaRuntime>),
    JavaInstalled(Result<crate::core::java::JavaRuntime, String>),
    VersionsLoaded(Vec<crate::services::extras::VersionOption>),
    LoaderVersionsLoaded {
        loader: String,
        game_version: String,
        versions: Vec<crate::core::minecraft::loader::LoaderVersion>,
    },
    DiscoverSearchDone {
        seq: u64,
        offset: u32,
        result: Result<crate::api::modrinth::SearchResponse, String>,
    },
    ProjectDetailLoaded {
        id: String,
        project: Result<crate::api::modrinth::Project, String>,
        versions: Vec<crate::api::modrinth::Version>,
    },
    ProjectInstalled(Result<String, String>),
    ModpackCreated(Result<crate::core::instance::Instance, String>),
    InstanceCreated(Result<crate::core::instance::Instance, String>),
    InstanceUpdated(Result<crate::core::instance::Instance, String>),
    InstanceDeleted(Result<String, String>),
    LaunchStarted {
        id: String,
        name: String,
    },
    LaunchFailed(String),
    LaunchPreview {
        id: String,
        command: Result<String, String>,
    },
    LogsLoaded {
        id: String,
        text: Option<String>,
    },
    RunningUpdated(Vec<String>),
    UpdatesChecked {
        instance_id: String,
        updates: Result<Vec<crate::services::discover::UpdateInfo>, String>,
    },
    UpdatesApplied {
        instance_id: String,
        result: Result<usize, String>,
    },
    ScanDone {
        instance_id: String,
        report: Result<crate::core::scan::ScanReport, String>,
    },
    ServersLoaded {
        instance_id: String,
        result: Result<crate::services::extras::ServerListFile, String>,
    },
    ServersSaved {
        instance_id: String,
        result: Result<crate::services::extras::ServerListFile, String>,
    },
    WorldsLoaded {
        instance_id: String,
        result: Result<crate::services::extras::WorldsOverview, String>,
    },
    WorldRestoreDone {
        instance_id: String,
        result: Result<crate::core::backups::Restored, String>,
    },
    ScreenshotsLoaded {
        instance_id: String,
        result: Result<crate::services::extras::ScreenshotsFile, String>,
    },
    ImportScanDone(Result<crate::core::import::ImportScan, String>),
    ImportInspectDone(Result<Vec<crate::core::import::ImportCandidate>, String>),
    ImportComplete(Result<crate::services::extras::ImportOutcome, String>),
    ModpackPreviewDone(Result<crate::core::modpack::ModpackPreview, String>),
    SkinLoaded(Result<crate::services::extras::SkinCurrentResponse, String>),
    SkinUploaded(Result<crate::services::extras::SkinCurrentResponse, String>),
    FilePicked {
        tag: FilePickTag,
        paths: Vec<String>,
    },
    DependenciesLoaded {
        version_id: String,
        deps: Result<Vec<crate::api::modrinth::ResolvedFile>, String>,
    },
    ContentChanged {
        instance_id: String,
        result: Result<String, String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilePickTag {
    InstanceIconNew,
    InstanceIconEdit(String),
    ImportModpack,
    ImportContentFiles(String, String),
    ImportFolder,
    ExportModpack(String),
    SkinUpload,
    JavaExecutable,
}

#[derive(Clone)]
pub struct EventTx {
    tx: mpsc::Sender<BackendEvent>,
    ctx: Option<egui::Context>,
}

impl EventTx {
    pub fn new(tx: mpsc::Sender<BackendEvent>, ctx: Option<egui::Context>) -> Self {
        Self { tx, ctx }
    }

    pub fn send(&self, event: BackendEvent) {
        let _ = self.tx.send(event);
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    pub fn ui(&self, msg: UiMessage) {
        self.send(BackendEvent::Ui(msg));
    }

    pub fn toast(&self, kind: ToastKind, message: impl Into<String>) {
        self.send(BackendEvent::Toast {
            kind,
            message: message.into(),
        });
    }
}

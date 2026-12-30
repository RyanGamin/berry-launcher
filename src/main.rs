//! Binary entry point for Berry — 100% pure-Rust GPU liquid glass Minecraft launcher.

use berry_lib::ui::{app::BerryApp, art};

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp_secs()
        .init();

    let icon = art::load_window_icon();
    let viewport = egui::ViewportBuilder::default()
        .with_title("Berry Launcher")
        .with_app_id("berry-launcher")
        .with_decorations(false)
        .with_transparent(true)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([920.0, 620.0])
        .with_icon(icon);

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        vsync: true,
        multisampling: 0,
        ..Default::default()
    };

    eframe::run_native(
        "Berry",
        options,
        Box::new(|cc| Ok(Box::new(BerryApp::new(cc)))),
    )
}

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod desktop;
#[cfg(debug_assertions)]
mod dev;
mod ui;

fn main() -> eframe::Result {
    // Debug builds: `FITA_DEV_WINDOW=900x1400` for taller screenshots.
    #[cfg(debug_assertions)]
    let size = dev::window_size().unwrap_or([900.0, 600.0]);
    #[cfg(not(debug_assertions))]
    let size = [900.0, 600.0];
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Fita")
            .with_inner_size(size)
            .with_min_inner_size([600.0, 400.0])
            // Taskbar/window icon (the macOS .app and Windows .exe carry their
            // own: assets/icon/fita.icns, fita.ico).
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/fita-256.png"))
                    .expect("bundled icon is a valid PNG"),
            ),
        ..Default::default()
    };
    // macOS: the header doubles as the title bar (content under a transparent
    // title bar, traffic lights kept). See `App::header`.
    #[cfg(target_os = "macos")]
    let options = eframe::NativeOptions {
        viewport: options
            .viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..options
    };

    eframe::run_native(
        "Fita",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

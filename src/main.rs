// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod desktop;
#[cfg(debug_assertions)]
mod dev;
mod ui;

fn main() -> eframe::Result {
    // Debug builds: `BAIXAVIDEO_DEV_WINDOW=900x1400` for taller screenshots.
    #[cfg(debug_assertions)]
    let size = dev::window_size().unwrap_or([900.0, 600.0]);
    #[cfg(not(debug_assertions))]
    let size = [900.0, 600.0];
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("baixavideo")
            .with_inner_size(size)
            .with_min_inner_size([600.0, 400.0]),
        ..Default::default()
    };

    eframe::run_native(
        "baixavideo",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

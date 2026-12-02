use std::{
    sync::mpsc::{self, Receiver},
    thread,
};

use baixavideo::engine::{binaries, binaries::Binaries, paths, ytdlp};
use eframe::egui;

/// Messages from background threads to the UI.
enum Event {
    EngineReady {
        bins: Binaries,
        yt_dlp_version: Option<String>,
    },
    EngineFailed(String),
}

enum Engine {
    Preparing,
    Ready {
        bins: Binaries,
        yt_dlp_version: Option<String>,
    },
    Failed(String),
}

/// Top-level application state.
pub struct App {
    url: String,
    engine: Engine,
    events: Receiver<Event>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, events) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();

        // Unpack the bundled binaries and run `yt-dlp --version` once: on
        // macOS the first run of a new yt-dlp takes ~15 s while the system
        // scans it, so do it now rather than on the user's first download.
        thread::spawn(move || {
            let event = match binaries::prepare(&paths::cache_dir()) {
                Ok(bins) => Event::EngineReady {
                    yt_dlp_version: ytdlp::version(&bins).ok(),
                    bins,
                },
                Err(e) => Event::EngineFailed(e.to_string()),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });

        Self {
            url: String::new(),
            engine: Engine::Preparing,
            events,
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| match &self.engine {
            Engine::Preparing => {
                ui.spinner();
                ui.label("Preparing the downloader… (the first launch can take up to a minute)");
            }
            Engine::Ready {
                bins,
                yt_dlp_version,
            } => {
                let check = |found: bool| if found { "✔" } else { "✘" };
                ui.weak(format!(
                    "yt-dlp {} · ffmpeg {} · QuickJS {}{}",
                    yt_dlp_version.as_deref().unwrap_or("?"),
                    check(bins.ffmpeg_dir.is_some()),
                    check(bins.qjs.is_some()),
                    if bins.is_bundled() {
                        ""
                    } else {
                        " · using tools from PATH"
                    },
                ));
            }
            Engine::Failed(message) => {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("Downloader unavailable: {message}"),
                );
            }
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(event) = self.events.try_recv() {
            self.engine = match event {
                Event::EngineReady {
                    bins,
                    yt_dlp_version,
                } => Engine::Ready {
                    bins,
                    yt_dlp_version,
                },
                Event::EngineFailed(message) => Engine::Failed(message),
            };
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(2.0);
            self.status_bar(ui);
            ui.add_space(2.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("baixavideo");
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.url)
                        .hint_text("Paste a video URL…")
                        .desired_width(ui.available_width() - 110.0),
                );
                // Wired up in M2.
                ui.add_enabled(false, egui::Button::new("Download"));
            });

            ui.add_space(12.0);
            ui.weak(format!("v{}", env!("CARGO_PKG_VERSION")));
        });
    }
}

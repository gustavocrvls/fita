use eframe::egui;

/// Top-level application state.
#[derive(Default)]
pub struct App {
    url: String,
}

impl App {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::default()
    }
}

impl eframe::App for App {
    // M1+: drain worker events in `logic()`, which also runs while the window is hidden.

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("baixavideo");
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.url)
                        .hint_text("Paste a video URL…")
                        .desired_width(ui.available_width() - 110.0),
                );
                // Wired up in M1/M2.
                ui.add_enabled(false, egui::Button::new("Download"));
            });

            ui.add_space(12.0);
            ui.weak(format!("v{}", env!("CARGO_PKG_VERSION")));
        });
    }
}

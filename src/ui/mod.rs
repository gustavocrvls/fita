//! Drawing code. Each panel renders from borrowed state and returns the
//! actions the user took; `App` applies them.

pub mod downloads;
pub mod fmt;
pub mod history;
pub mod preview;
pub mod settings;
pub mod theme;

use eframe::egui;

pub use theme::card;

/// Fonts, colors and spacing for the whole app (see `theme`).
pub fn setup_style(ctx: &egui::Context) {
    theme::apply(ctx);
}

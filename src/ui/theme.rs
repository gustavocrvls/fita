//! The look: Geist for content, Geist Mono for labels, numbers and chrome.
//! Near-black, hairline borders, square corners, one accent color.
//!
//! Fonts are embedded (OFL, see `assets/fonts/OFL-Geist.txt`), so the app
//! looks the same everywhere and needs nothing installed.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke,
    TextStyle,
};

// ---- palette -------------------------------------------------------------

pub const BG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0b);
pub const PANEL: Color32 = Color32::from_rgb(0x10, 0x10, 0x12);
pub const FIELD: Color32 = Color32::from_rgb(0x06, 0x06, 0x07);
pub const RAISED: Color32 = Color32::from_rgb(0x17, 0x17, 0x1a);
pub const LINE: Color32 = Color32::from_rgb(0x24, 0x24, 0x28);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x36, 0x36, 0x3c);
pub const TEXT: Color32 = Color32::from_rgb(0xed, 0xed, 0xef);
pub const MUTED: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x95);
pub const FAINT: Color32 = Color32::from_rgb(0x56, 0x56, 0x5e);
/// The one accent: selection, progress, primary buttons, "done".
pub const ACCENT: Color32 = Color32::from_rgb(0xd4, 0xff, 0x3a);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0b);
pub const ERROR: Color32 = Color32::from_rgb(0xff, 0x5f, 0x57);

const RADIUS: u8 = 2;

// ---- fonts ---------------------------------------------------------------

const MEDIUM: &str = "medium";
const MONO_MEDIUM: &str = "mono-medium";

pub fn medium() -> FontFamily {
    FontFamily::Name(MEDIUM.into())
}

pub fn mono_medium() -> FontFamily {
    FontFamily::Name(MONO_MEDIUM.into())
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "geist",
            &include_bytes!("../../assets/fonts/Geist-Regular.ttf")[..],
        ),
        (
            "geist-medium",
            &include_bytes!("../../assets/fonts/Geist-Medium.ttf")[..],
        ),
        (
            "geist-mono",
            &include_bytes!("../../assets/fonts/GeistMono-Regular.ttf")[..],
        ),
        (
            "geist-mono-medium",
            &include_bytes!("../../assets/fonts/GeistMono-Medium.ttf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    // egui's own fonts stay as fallbacks for symbols and emoji Geist lacks.
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    let family = |first: &[&str]| {
        let mut list: Vec<String> = first.iter().map(|s| s.to_string()).collect();
        list.extend(fallbacks.iter().cloned());
        list
    };
    fonts
        .families
        .insert(FontFamily::Proportional, family(&["geist"]));
    fonts
        .families
        .insert(FontFamily::Monospace, family(&["geist-mono"]));
    fonts
        .families
        .insert(medium(), family(&["geist-medium", "geist"]));
    fonts
        .families
        .insert(mono_medium(), family(&["geist-mono-medium", "geist-mono"]));
    fonts
}

// ---- style ---------------------------------------------------------------

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.all_styles_mut(|style| {
        use FontFamily::{Monospace, Proportional};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, medium())),
            (TextStyle::Body, FontId::new(14.0, Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, Monospace)),
            (TextStyle::Button, FontId::new(12.5, Monospace)),
            (TextStyle::Small, FontId::new(11.0, Monospace)),
        ]
        .into();

        let s = &mut style.spacing;
        s.item_spacing = egui::vec2(8.0, 8.0);
        s.button_padding = egui::vec2(12.0, 6.0);
        s.interact_size.y = 30.0;
        s.menu_margin = egui::Margin::same(6);

        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, LINE_STRONG);
        v.window_corner_radius = CornerRadius::same(RADIUS);
        v.menu_corner_radius = CornerRadius::same(RADIUS);
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;
        v.extreme_bg_color = FIELD;
        v.faint_bg_color = PANEL;
        v.hyperlink_color = ACCENT;
        v.error_fg_color = ERROR;
        v.warn_fg_color = ACCENT;
        v.selection.bg_fill = ACCENT;
        // Text on selected labels and chips.
        v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
        v.text_cursor.stroke = Stroke::new(2.0, ACCENT);
        v.slider_trailing_fill = true;

        let radius = CornerRadius::same(RADIUS);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL;
        w.noninteractive.weak_bg_fill = PANEL;
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.bg_fill = RAISED;
        w.inactive.weak_bg_fill = RAISED;
        w.inactive.bg_stroke = Stroke::new(1.0, LINE_STRONG);
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.hovered.bg_fill = Color32::from_rgb(0x20, 0x20, 0x24);
        w.hovered.weak_bg_fill = Color32::from_rgb(0x20, 0x20, 0x24);
        w.hovered.bg_stroke = Stroke::new(1.0, MUTED);
        w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        w.active.bg_fill = RAISED;
        w.active.weak_bg_fill = RAISED;
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.0, ACCENT);
        w.open = w.hovered;
        for state in [
            &mut w.noninteractive,
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
        ] {
            state.corner_radius = radius;
            state.expansion = 0.0;
        }
    });
}

// ---- text ----------------------------------------------------------------

/// Small uppercase mono label: `QUALIDADE`, `SALVAR EM`, table headers.
pub fn caps(text: impl AsRef<str>) -> RichText {
    RichText::new(text.as_ref().to_uppercase())
        .family(FontFamily::Monospace)
        .size(11.0)
        .extra_letter_spacing(0.9)
        .color(MUTED)
}

/// Mono text in the muted color: sizes, times, paths, counts.
pub fn meta(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .family(FontFamily::Monospace)
        .size(12.0)
        .color(MUTED)
}

/// Content titles (video names) in Geist Medium.
pub fn title(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(medium()).size(size).color(TEXT)
}

// ---- widgets -------------------------------------------------------------

/// A bordered box on the page.
pub fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(RADIUS)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

/// `DOWNLOADS ──────────── [right]`: the title, a hairline, and optional
/// widgets on the right.
pub fn section(ui: &mut egui::Ui, title: &str, add_right: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title.to_uppercase())
                .family(mono_medium())
                .size(12.0)
                .extra_letter_spacing(1.2)
                .color(TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_right(ui);
            let rect = ui.available_rect_before_wrap();
            if rect.width() > 16.0 {
                ui.painter().hline(
                    (rect.left() + 6.0)..=(rect.right() - 6.0),
                    rect.center().y,
                    Stroke::new(1.0, LINE),
                );
            }
        });
    });
    ui.add_space(4.0);
}

const ACCENT_HOVER: Color32 = Color32::from_rgb(0xe2, 0xff, 0x70);
const ACCENT_PRESSED: Color32 = Color32::from_rgb(0xa8, 0xcc, 0x2a);
/// How long the click pulse and the confirmation label last, in seconds.
const PULSE_SECS: f64 = 0.55;
const CONFIRM_SECS: f64 = 1.3;

fn feedback_id(id_salt: &str) -> egui::Id {
    egui::Id::NULL.with(("primary-feedback", id_salt))
}

/// Plays the click feedback of a [`primary_action`] as if it was clicked
/// (used by the debug dev mode).
#[cfg(debug_assertions)]
pub fn trigger_feedback(ctx: &egui::Context, id_salt: &str) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(feedback_id(id_salt), now));
}

/// The accent button (one per screen: Download). It sinks while pressed;
/// a click sends out a fading outline pulse and shows `done_label` briefly.
pub fn primary_action(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    done_label: &str,
    enabled: bool,
) -> egui::Response {
    let key = feedback_id(id_salt);
    let now = ui.input(|i| i.time);
    let since = ui
        .data(|d| d.get_temp::<f64>(key))
        .map(|t| now - t)
        .filter(|s| (0.0..CONFIRM_SECS).contains(s));
    let text = if since.is_some() { done_label } else { label };

    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::TextFormat {
            font_id: FontId::new(13.0, mono_medium()),
            extra_letter_spacing: 1.0,
            color: if enabled { ON_ACCENT } else { MUTED },
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    // Sized for the longer label, so it doesn't jump when the text swaps.
    let width = (galley.size().x + 48.0)
        .max(160.0)
        .max(done_label.chars().count() as f32 * 9.5 + 48.0);
    let size = egui::vec2(width, 38.0);

    let response = ui
        .add_enabled_ui(enabled, |ui| {
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            if response.clicked() {
                ui.data_mut(|d| d.insert_temp(key, now));
            }
            let pressed = response.is_pointer_button_down_on();
            let fill = match (enabled, pressed, response.hovered()) {
                (false, ..) => RAISED,
                (true, true, _) => ACCENT_PRESSED,
                (true, false, true) => ACCENT_HOVER,
                _ => ACCENT,
            };
            // Sink by a pixel while held down.
            let body = if pressed {
                rect.shrink(1.5).translate(egui::vec2(0.0, 1.0))
            } else {
                rect
            };
            let painter = ui.painter();
            painter.rect_filled(body, RADIUS, fill);
            if !enabled {
                painter.rect_stroke(
                    body,
                    RADIUS,
                    Stroke::new(1.0, LINE_STRONG),
                    egui::StrokeKind::Inside,
                );
            }
            painter.galley(
                body.center() - galley.size() / 2.0,
                galley.clone(),
                ON_ACCENT,
            );

            if let Some(t) = since.filter(|t| *t < PULSE_SECS) {
                let k = (t / PULSE_SECS) as f32;
                let ease = 1.0 - (1.0 - k).powi(3);
                painter.rect_stroke(
                    rect.expand(2.0 + 12.0 * ease),
                    RADIUS,
                    Stroke::new(1.5, ACCENT.gamma_multiply(1.0 - k)),
                    egui::StrokeKind::Outside,
                );
            }
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        })
        .inner;
    if since.is_some() {
        ui.ctx().request_repaint();
    }
    response
}

/// Uppercase mono button for secondary actions.
pub fn button(text: impl AsRef<str>) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.as_ref().to_uppercase())
            .family(FontFamily::Monospace)
            .size(11.5)
            .extra_letter_spacing(0.6),
    )
}

/// Text for a selectable chip (quality options): mono, normal case.
pub fn chip(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Monospace).size(12.5)
}

/// Header tab: `BAIXAR` with an accent underline when selected.
pub fn tab(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let color = if selected { TEXT } else { MUTED };
    let mut job = egui::text::LayoutJob::default();
    let format = |family: FontFamily, color: Color32| egui::TextFormat {
        font_id: FontId::new(12.0, family),
        color,
        extra_letter_spacing: 1.0,
        ..Default::default()
    };
    job.append(&label.to_uppercase(), 0.0, format(mono_medium(), color));
    let response = ui.add(egui::Label::new(job).sense(egui::Sense::click()));
    let rect = response.rect;
    if selected || response.hovered() {
        let stroke = if selected {
            Stroke::new(2.0, ACCENT)
        } else {
            Stroke::new(1.0, LINE_STRONG)
        };
        ui.painter()
            .hline(rect.x_range(), rect.bottom() + 5.0, stroke);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A thin square progress bar.
pub fn progress(ui: &mut egui::Ui, fraction: f32, animate: bool) {
    ui.add(
        egui::ProgressBar::new(fraction)
            .desired_height(3.0)
            .corner_radius(0.0)
            .fill(ACCENT)
            .animate(animate),
    );
}

/// Bordered mono tag, e.g. the format of a download: `[ MP3 ]`.
pub fn tag(ui: &mut egui::Ui, text: impl AsRef<str>) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, LINE_STRONG))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(caps(text).color(TEXT).size(10.5));
        });
}

/// Label column of a form row, fixed width so values line up.
pub fn row_label(ui: &mut egui::Ui, text: &str, width: f32) {
    ui.add_sized(
        [width, 20.0],
        egui::Label::new(caps(text)).halign(egui::Align::Min),
    );
}

/// Adds a text field with an accent outline while focused. (egui outlines
/// focused fields with `selection.stroke`, which is dark here because it is
/// also the text color on accent-filled chips.)
pub fn text_field(ui: &mut egui::Ui, field: egui::TextEdit<'_>) -> egui::Response {
    let response = ui.add(field);
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            RADIUS,
            Stroke::new(1.0, ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    response
}

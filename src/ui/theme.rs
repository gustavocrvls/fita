//! The look: Geist for content, Geist Mono for labels, numbers and chrome.
//! Near-black (or warm off-white), hairline borders, square corners, one
//! accent color.
//!
//! Fonts are embedded (OFL, see `assets/fonts/OFL-Geist.txt`), so the app
//! looks the same everywhere and needs nothing installed.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use baixavideo::engine::settings::Appearance;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke,
    TextStyle,
};

// ---- palette -------------------------------------------------------------

/// Every color the UI uses. Two of them: [`DARK`] and [`LIGHT`].
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    /// Text fields: darker than the panel when dark, white when light.
    pub field: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    /// The accent as a fill (primary button, selected chips), under
    /// `on_accent` text.
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub on_accent: Color32,
    /// The accent as text and thin lines on the background. Lime is
    /// unreadable on white, so the light theme uses a deep olive.
    pub accent_ink: Color32,
    pub error: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const DARK: Palette = Palette {
    bg: rgb(0x0a0a0b),
    panel: rgb(0x101012),
    field: rgb(0x060607),
    raised: rgb(0x17171a),
    hover: rgb(0x202024),
    line: rgb(0x242428),
    line_strong: rgb(0x36363c),
    text: rgb(0xededef),
    muted: rgb(0x8c8c95),
    faint: rgb(0x56565e),
    accent: rgb(0xd4ff3a),
    accent_hover: rgb(0xe2ff70),
    accent_pressed: rgb(0xa8cc2a),
    on_accent: rgb(0x0a0a0b),
    accent_ink: rgb(0xd4ff3a),
    error: rgb(0xff5f57),
};

pub const LIGHT: Palette = Palette {
    bg: rgb(0xf3f3f0),
    panel: rgb(0xfbfbf9),
    field: rgb(0xffffff),
    raised: rgb(0xecece8),
    hover: rgb(0xe2e2dd),
    line: rgb(0xdfdfda),
    line_strong: rgb(0xc4c4be),
    text: rgb(0x141416),
    muted: rgb(0x5e5e66),
    faint: rgb(0x8e8e96),
    accent: rgb(0xd4ff3a),
    accent_hover: rgb(0xc8f526),
    accent_pressed: rgb(0xb4dc1e),
    on_accent: rgb(0x0a0a0b),
    accent_ink: rgb(0x4a6a00),
    error: rgb(0xd0342c),
};

static IS_LIGHT: AtomicBool = AtomicBool::new(false);

/// The palette of the theme egui is showing this frame.
pub fn palette() -> &'static Palette {
    if IS_LIGHT.load(Ordering::Relaxed) {
        &LIGHT
    } else {
        &DARK
    }
}

/// Call at the start of each frame: follows egui's current theme (which
/// follows the system unless the user picked one).
pub fn sync(ctx: &egui::Context) {
    IS_LIGHT.store(ctx.theme() == egui::Theme::Light, Ordering::Relaxed);
}

/// Dark, light, or follow the system.
pub fn set_appearance(ctx: &egui::Context, appearance: Appearance) {
    ctx.set_theme(match appearance {
        Appearance::System => egui::ThemePreference::System,
        Appearance::Dark => egui::ThemePreference::Dark,
        Appearance::Light => egui::ThemePreference::Light,
    });
    sync(ctx);
}

macro_rules! colors {
    ($($name:ident),*) => {$(
        pub fn $name() -> Color32 {
            palette().$name
        }
    )*};
}
colors!(
    bg,
    panel,
    raised,
    line,
    line_strong,
    text,
    muted,
    faint,
    accent,
    on_accent,
    accent_ink,
    error
);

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
    });
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.visuals = visuals(&DARK, egui::Visuals::dark());
    });
    ctx.style_mut_of(egui::Theme::Light, |style| {
        style.visuals = visuals(&LIGHT, egui::Visuals::light());
    });
}

fn visuals(p: &Palette, mut v: egui::Visuals) -> egui::Visuals {
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.line_strong);
    v.window_corner_radius = CornerRadius::same(RADIUS);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.panel;
    v.hyperlink_color = p.accent_ink;
    v.error_fg_color = p.error;
    v.warn_fg_color = p.accent_ink;
    v.selection.bg_fill = p.accent;
    // Text on selected labels and chips.
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent_ink);
    v.slider_trailing_fill = true;

    let radius = CornerRadius::same(RADIUS);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.bg_fill = p.raised;
    w.inactive.weak_bg_fill = p.raised;
    w.inactive.bg_stroke = Stroke::new(1.0, p.line_strong);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.muted);
    w.hovered.fg_stroke = Stroke::new(1.0, p.text);
    w.active.bg_fill = p.raised;
    w.active.weak_bg_fill = p.raised;
    w.active.bg_stroke = Stroke::new(1.0, p.accent_ink);
    w.active.fg_stroke = Stroke::new(1.0, p.accent_ink);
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
    v
}

// ---- text ----------------------------------------------------------------

/// Small uppercase mono label: `QUALIDADE`, `SALVAR EM`, table headers.
pub fn caps(text: impl AsRef<str>) -> RichText {
    RichText::new(text.as_ref().to_uppercase())
        .family(FontFamily::Monospace)
        .size(11.0)
        .extra_letter_spacing(0.9)
        .color(muted())
}

/// Mono text in the muted color: sizes, times, paths, counts.
pub fn meta(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .family(FontFamily::Monospace)
        .size(12.0)
        .color(muted())
}

/// Content titles (video names) in Geist Medium.
pub fn title(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .family(medium())
        .size(size)
        .color(palette().text)
}

// ---- widgets -------------------------------------------------------------

/// A bordered box on the page.
pub fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(panel())
        .stroke(Stroke::new(1.0, line()))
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
                .color(palette().text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_right(ui);
            let rect = ui.available_rect_before_wrap();
            if rect.width() > 16.0 {
                ui.painter().hline(
                    (rect.left() + 6.0)..=(rect.right() - 6.0),
                    rect.center().y,
                    Stroke::new(1.0, line()),
                );
            }
        });
    });
    ui.add_space(4.0);
}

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
            color: if enabled { on_accent() } else { muted() },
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
                (false, ..) => raised(),
                (true, true, _) => palette().accent_pressed,
                (true, false, true) => palette().accent_hover,
                _ => accent(),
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
                    Stroke::new(1.0, line_strong()),
                    egui::StrokeKind::Inside,
                );
            }
            painter.galley(
                body.center() - galley.size() / 2.0,
                galley.clone(),
                on_accent(),
            );

            if let Some(t) = since.filter(|t| *t < PULSE_SECS) {
                let k = (t / PULSE_SECS) as f32;
                let ease = 1.0 - (1.0 - k).powi(3);
                painter.rect_stroke(
                    rect.expand(2.0 + 12.0 * ease),
                    RADIUS,
                    Stroke::new(1.5, accent_ink().gamma_multiply(1.0 - k)),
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
    let color = if selected { text() } else { muted() };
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
            Stroke::new(2.0, accent_ink())
        } else {
            Stroke::new(1.0, line_strong())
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
            .fill(accent_ink())
            .animate(animate),
    );
}

/// Bordered mono tag, e.g. the format of a download: `[ MP3 ]`.
pub fn tag(ui: &mut egui::Ui, text: impl AsRef<str>) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, line_strong()))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(caps(text).color(palette().text).size(10.5));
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
            Stroke::new(1.0, accent_ink()),
            egui::StrokeKind::Inside,
        );
    }
    response
}

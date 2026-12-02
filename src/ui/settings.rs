//! The Settings page. Edits `Settings` in place; `App` saves when it changes.

use std::path::Path;

use baixavideo::engine::{
    settings::{Quality, Settings, BROWSERS, MAX_PARALLEL},
    ytdlp::{Container, Subtitles, DEFAULT_TEMPLATE},
};
use eframe::egui::{self, RichText};

use super::{card, fmt};

pub enum Action {
    ChangeFolder,
    UseDownloadsFolder,
    UpdateYtDlp,
    ResetYtDlp,
    OpenFolder(std::path::PathBuf),
}

#[derive(Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Working,
    Done(String),
    Failed(String),
}

pub struct Props<'a> {
    pub settings: &'a mut Settings,
    pub output_dir: &'a Path,
    pub yt_dlp_version: Option<&'a str>,
    pub yt_dlp_updated: bool,
    pub engine_ready: bool,
    pub update: &'a UpdateStatus,
    pub data_dir: &'a Path,
    pub portable: bool,
    pub portable_candidate: Option<&'a Path>,
}

const QUALITIES: [Quality; 9] = [
    Quality::Best,
    Quality::Height(2160),
    Quality::Height(1440),
    Quality::Height(1080),
    Quality::Height(720),
    Quality::Height(480),
    Quality::Height(360),
    Quality::Mp3,
    Quality::M4a,
];

fn quality_label(q: Quality) -> String {
    match q {
        Quality::Best => "Best available".into(),
        Quality::Height(h) => format!("Up to {h}p"),
        Quality::Mp3 => "Audio only (MP3)".into(),
        Quality::M4a => "Audio only (M4A)".into(),
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn show(ui: &mut egui::Ui, p: Props<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    let s = p.settings;

    section(ui, "Downloads", |ui| {
        grid(ui, "settings_downloads", |ui| {
            ui.label("Save to");
            ui.horizontal(|ui| {
                if ui.button("Change…").clicked() {
                    actions.push(Action::ChangeFolder);
                }
                if s.output_dir.is_some() && ui.button("Use Downloads").clicked() {
                    actions.push(Action::UseDownloadsFolder);
                }
                ui.add(
                    egui::Label::new(RichText::new(fmt::path(p.output_dir)).monospace()).truncate(),
                );
            });
            ui.end_row();

            ui.label("Default quality");
            egui::ComboBox::from_id_salt("default_quality")
                .selected_text(quality_label(s.default_quality))
                .show_ui(ui, |ui| {
                    for q in QUALITIES {
                        ui.selectable_value(&mut s.default_quality, q, quality_label(q));
                    }
                });
            ui.end_row();

            ui.label("Video format");
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.container, Container::Mp4, "MP4")
                    .on_hover_text("Plays everywhere. Picks MP4-friendly streams, still at the highest resolution.");
                ui.radio_value(&mut s.container, Container::Mkv, "MKV")
                    .on_hover_text("Keeps the original streams in an MKV file.");
                ui.radio_value(&mut s.container, Container::Auto, "Original")
                    .on_hover_text("Whatever the site serves, often .webm on YouTube.");
            });
            ui.end_row();

            ui.label("Parallel downloads");
            ui.add(egui::Slider::new(&mut s.max_parallel, 1..=MAX_PARALLEL));
            ui.end_row();

            ui.label("File names");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut s.filename_template)
                        .desired_width(300.0)
                        .font(egui::TextStyle::Monospace),
                );
                if s.filename_template != DEFAULT_TEMPLATE && ui.small_button("Reset").clicked() {
                    s.filename_template = DEFAULT_TEMPLATE.into();
                }
            });
            ui.end_row();
            ui.label("");
            ui.hyperlink_to(
                RichText::new("yt-dlp output template: %(title)s, %(uploader)s, %(upload_date)s, %(id)s, %(ext)s …").weak(),
                "https://github.com/yt-dlp/yt-dlp#output-template",
            );
            ui.end_row();
        });
    });

    section(ui, "Extras", |ui| {
        grid(ui, "settings_extras", |ui| {
            ui.label("Subtitles");
            ui.horizontal(|ui| {
                let label = |v: Subtitles| match v {
                    Subtitles::Off => "Off",
                    Subtitles::Embed => "Inside the video",
                    Subtitles::Files => "Separate files",
                };
                egui::ComboBox::from_id_salt("subtitles")
                    .selected_text(label(s.subtitles))
                    .show_ui(ui, |ui| {
                        for v in [Subtitles::Off, Subtitles::Embed, Subtitles::Files] {
                            ui.selectable_value(&mut s.subtitles, v, label(v));
                        }
                    });
                ui.add_enabled_ui(s.subtitles != Subtitles::Off, |ui| {
                    ui.label("languages");
                    ui.add(
                        egui::TextEdit::singleline(&mut s.subtitle_langs)
                            .desired_width(120.0)
                            .hint_text("en.*,pt.*"),
                    )
                    .on_hover_text("Comma-separated, e.g. en.*,pt.* — or all");
                });
            });
            ui.end_row();

            ui.label("Embed");
            ui.vertical(|ui| {
                ui.checkbox(&mut s.embed_metadata, "Title, artist and date");
                ui.add_enabled(
                    s.container != Container::Auto || matches!(s.default_quality, Quality::Mp3 | Quality::M4a),
                    egui::Checkbox::new(&mut s.embed_thumbnail, "Thumbnail as cover art"),
                )
                .on_disabled_hover_text("Not possible with the Original video format (.webm). Audio downloads still get it.");
            });
            ui.end_row();
        });
    });

    section(ui, "Network", |ui| {
        grid(ui, "settings_network", |ui| {
            ui.label("Sign-in cookies");
            ui.vertical(|ui| {
                let current = s
                    .cookies_from_browser
                    .as_deref()
                    .map_or("None".to_string(), capitalize);
                egui::ComboBox::from_id_salt("cookies")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.cookies_from_browser, None, "None");
                        for b in BROWSERS {
                            ui.selectable_value(
                                &mut s.cookies_from_browser,
                                Some(b.to_string()),
                                capitalize(b),
                            );
                        }
                    });
                ui.weak("Uses that browser's logins for sites that ask you to sign in.");
            });
            ui.end_row();

            ui.label("Proxy");
            ui.add(
                egui::TextEdit::singleline(&mut s.proxy)
                    .desired_width(300.0)
                    .hint_text("e.g. socks5://127.0.0.1:1080"),
            );
            ui.end_row();
        });
    });

    section(ui, "yt-dlp", |ui| {
        ui.horizontal(|ui| {
            ui.label(format!(
                "Version {} ({})",
                p.yt_dlp_version.unwrap_or("?"),
                if p.yt_dlp_updated {
                    "updated"
                } else {
                    "bundled"
                }
            ));
        });
        ui.weak("Sites change often. If downloads from a site stop working, an update usually fixes it.");
        ui.horizontal(|ui| {
            let working = matches!(p.update, UpdateStatus::Working);
            if ui
                .add_enabled(
                    p.engine_ready && !working,
                    egui::Button::new("Check for update"),
                )
                .clicked()
            {
                actions.push(Action::UpdateYtDlp);
            }
            if p.yt_dlp_updated
                && ui
                    .add_enabled(!working, egui::Button::new("Use bundled version"))
                    .clicked()
            {
                actions.push(Action::ResetYtDlp);
            }
            match p.update {
                UpdateStatus::Idle => {}
                UpdateStatus::Working => {
                    ui.spinner();
                    ui.label("Checking…");
                }
                UpdateStatus::Done(msg) => {
                    ui.label(msg);
                }
                UpdateStatus::Failed(msg) => {
                    ui.colored_label(ui.visuals().error_fg_color, msg);
                }
            }
        });
    });

    section(ui, "Storage", |ui| {
        ui.horizontal(|ui| {
            ui.label("Settings and history:");
            if ui.small_button("Open").clicked() {
                actions.push(Action::OpenFolder(p.data_dir.to_path_buf()));
            }
            ui.add(egui::Label::new(RichText::new(fmt::path(p.data_dir)).monospace()).truncate());
        });
        if p.portable {
            ui.weak("Portable mode is on: everything is kept in the baixavideo-data folder next to the app.");
        } else if let Some(candidate) = p.portable_candidate {
            ui.weak(format!(
                "To make baixavideo portable (e.g. on a USB stick), create a folder named baixavideo-data at {} and restart.",
                fmt::path(candidate.parent().unwrap_or(candidate))
            ));
        }
    });

    actions
}

fn section(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).size(15.0).strong());
    card(ui, add_contents);
}

fn grid(ui: &mut egui::Ui, id: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([24.0, 10.0])
        .min_col_width(140.0)
        .show(ui, add_contents);
}

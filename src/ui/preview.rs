//! The card that shows what's behind a link, and lets the user pick a format.

use std::path::Path;

use baixavideo::engine::ytdlp::{Format, FormatPreset, MediaInfo, YtDlpError};
use eframe::egui::{self, RichText};

use super::{card, fmt};

pub enum Lookup {
    Idle,
    Loading { url: String },
    Loaded { url: String, info: Box<MediaInfo> },
    Failed { url: String, error: YtDlpError },
}

/// What the user picked in the quality row (or the formats table).
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Best,
    Height(u32),
    Mp3,
    M4a,
    /// A specific `format_id` from the "All formats" table.
    Format(String),
}

impl Choice {
    pub fn to_preset(&self, info: &MediaInfo) -> FormatPreset {
        match self {
            Self::Best => FormatPreset::Best,
            Self::Height(h) => FormatPreset::MaxHeight(*h),
            Self::Mp3 => FormatPreset::AudioMp3,
            Self::M4a => FormatPreset::AudioM4a,
            Self::Format(id) => {
                // A video-only format gets the best audio merged in.
                let video_only = info
                    .formats
                    .iter()
                    .find(|f| &f.format_id == id)
                    .is_some_and(|f| f.has_video() && !f.has_audio());
                FormatPreset::Custom(if video_only {
                    format!("{id}+ba/{id}")
                } else {
                    id.clone()
                })
            }
        }
    }
}

pub enum Action {
    Download,
    ChangeFolder,
}

pub fn show(
    ui: &mut egui::Ui,
    lookup: &Lookup,
    choice: &mut Choice,
    output_dir: &Path,
    can_download: bool,
) -> Option<Action> {
    let mut action = None;
    card(ui, |ui| match lookup {
        Lookup::Idle => {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(RichText::new("⬇").size(40.0).weak());
                ui.label(RichText::new("Paste a link to get started").size(16.0));
                ui.weak("YouTube, Vimeo, Instagram, X, TikTok, SoundCloud and many more.");
                ui.add_space(24.0);
            });
        }
        Lookup::Loading { url } => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Looking up the link…");
            });
            ui.add(egui::Label::new(RichText::new(url).weak()).truncate());
        }
        Lookup::Failed { url, error } => {
            ui.colored_label(ui.visuals().error_fg_color, error.to_string());
            ui.add(egui::Label::new(RichText::new(url).weak()).truncate());
        }
        Lookup::Loaded { info, .. } if info.is_playlist() => playlist(ui, info),
        Lookup::Loaded { info, .. } => {
            action = video(ui, info, choice, output_dir, can_download);
        }
    });
    action
}

fn video(
    ui: &mut egui::Ui,
    info: &MediaInfo,
    choice: &mut Choice,
    output_dir: &Path,
    can_download: bool,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal_top(|ui| {
        let thumb_size = egui::vec2(256.0, 144.0);
        match &info.thumbnail {
            Some(url) => {
                ui.add(
                    egui::Image::new(url.as_str())
                        .fit_to_exact_size(thumb_size)
                        .corner_radius(6.0),
                );
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(thumb_size, egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 6.0, ui.visuals().extreme_bg_color);
            }
        }

        ui.vertical(|ui| {
            let title = info.title.as_deref().unwrap_or("Untitled");
            ui.label(RichText::new(title).size(17.0).strong());
            let meta: Vec<String> = [
                info.uploader.clone().or_else(|| info.channel.clone()),
                info.duration.map(fmt::duration),
                info.extractor_key.clone(),
            ]
            .into_iter()
            .flatten()
            .collect();
            ui.weak(meta.join("  ·  "));
            ui.add_space(4.0);

            quality_row(ui, info, choice);

            ui.horizontal(|ui| {
                ui.label("Save to");
                if ui.small_button("Change…").clicked() {
                    action = Some(Action::ChangeFolder);
                }
                // Last in the row, so a long path is shortened instead of widening the layout.
                ui.add(
                    egui::Label::new(RichText::new(fmt::path(output_dir)).monospace()).truncate(),
                )
                .on_hover_text(output_dir.display().to_string());
            });

            ui.add_space(4.0);
            let button = egui::Button::new(RichText::new("Download").size(16.0).strong())
                .fill(ui.visuals().selection.bg_fill)
                .min_size(egui::vec2(150.0, 36.0));
            let response = ui.add_enabled(can_download, button);
            let response = if can_download {
                response
            } else {
                response.on_disabled_hover_text("The downloader is still getting ready…")
            };
            if response.clicked() {
                action = Some(Action::Download);
            }
        });
    });

    ui.add_space(4.0);
    egui::CollapsingHeader::new("All formats")
        .id_salt("formats")
        .show(ui, |ui| formats_table(ui, info, choice));
    action
}

fn quality_row(ui: &mut egui::Ui, info: &MediaInfo, choice: &mut Choice) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Quality");
        ui.selectable_value(choice, Choice::Best, "Best");
        for h in info.heights().into_iter().filter(|h| *h >= 144).take(6) {
            ui.selectable_value(choice, Choice::Height(h), format!("{h}p"));
        }
        ui.separator();
        ui.selectable_value(choice, Choice::Mp3, "MP3");
        ui.selectable_value(choice, Choice::M4a, "M4A");
        if let Choice::Format(id) = choice {
            ui.separator();
            ui.weak(format!("format {id}"));
        }
    });
}

fn formats_table(ui: &mut egui::Ui, info: &MediaInfo, choice: &mut Choice) {
    // Best first; skip storyboards and other non-media entries.
    let formats: Vec<&Format> = info
        .formats
        .iter()
        .rev()
        .filter(|f| f.has_video() || f.has_audio())
        .collect();
    if formats.is_empty() {
        ui.weak("No individual formats listed for this link.");
        return;
    }
    ui.weak(
        "Pick one to download exactly that format. Video-only formats get the best audio added.",
    );
    egui::ScrollArea::vertical()
        .max_height(260.0)
        .show(ui, |ui| {
            egui::Grid::new("formats_grid")
                .striped(true)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for header in [
                        "ID",
                        "Contains",
                        "Resolution",
                        "FPS",
                        "Ext",
                        "Codecs",
                        "Size",
                        "Note",
                    ] {
                        ui.strong(header);
                    }
                    ui.end_row();

                    for f in formats {
                        let selected = *choice == Choice::Format(f.format_id.clone());
                        if ui.selectable_label(selected, &f.format_id).clicked() {
                            *choice = Choice::Format(f.format_id.clone());
                        }
                        ui.label(match (f.has_video(), f.has_audio()) {
                            (true, true) => "video + audio",
                            (true, false) => "video",
                            _ => "audio",
                        });
                        ui.label(
                            f.height
                                .map(|h| format!("{}×{h}", f.width.unwrap_or(0)))
                                .or_else(|| f.resolution.clone())
                                .unwrap_or_default(),
                        );
                        ui.label(f.fps.map(|v| format!("{v:.0}")).unwrap_or_default());
                        ui.label(f.ext.as_deref().unwrap_or(""));
                        let codecs: Vec<&str> = [f.vcodec.as_deref(), f.acodec.as_deref()]
                            .into_iter()
                            .flatten()
                            .filter(|c| *c != "none")
                            .collect();
                        ui.label(codecs.join(", "));
                        ui.label(f.size().map(fmt::bytes).unwrap_or_default());
                        ui.weak(f.format_note.as_deref().unwrap_or(""));
                        ui.end_row();
                    }
                });
        });
}

fn playlist(ui: &mut egui::Ui, info: &MediaInfo) {
    let count = info.playlist_count.unwrap_or(info.entries().count() as u64);
    ui.label(
        RichText::new(info.title.as_deref().unwrap_or("Playlist"))
            .size(17.0)
            .strong(),
    );
    ui.weak(format!("Playlist  ·  {count} videos"));
    ui.add_space(4.0);
    for entry in info.entries().take(8) {
        ui.horizontal(|ui| {
            ui.weak(entry.duration.map(fmt::duration).unwrap_or_default());
            ui.label(entry.title.as_deref().unwrap_or("Untitled"));
        });
    }
    if count > 8 {
        ui.weak(format!("…and {} more", count - 8));
    }
    ui.add_space(4.0);
    ui.weak("Downloading whole playlists comes in the next milestone. For now, paste a single video's link.");
}

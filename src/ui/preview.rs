//! The card that shows what's behind a link, and lets the user pick a format.

use std::path::Path;

use baixavideo::engine::{
    settings::Quality,
    ytdlp::{AudioFormat, Entry, Format, FormatPreset, MediaInfo, YtDlpError},
};
use baixavideo::tr;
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
    /// Audio only, in the format picked next to it (`Settings::audio_format`).
    Audio,
    /// A specific `format_id` from the tr!("All formats", "Todos os formatos") table.
    Format(String),
}

impl From<Quality> for Choice {
    fn from(q: Quality) -> Self {
        match q {
            Quality::Best => Self::Best,
            Quality::Height(h) => Self::Height(h),
            Quality::Audio => Self::Audio,
        }
    }
}

impl Choice {
    pub fn to_preset(&self, info: &MediaInfo, audio: AudioFormat) -> FormatPreset {
        match self {
            Self::Best => FormatPreset::Best,
            Self::Height(h) => FormatPreset::MaxHeight(*h),
            Self::Audio => FormatPreset::Audio(audio),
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

/// Heights offered for playlists, where each video may differ.
const PLAYLIST_HEIGHTS: [u32; 5] = [2160, 1080, 720, 480, 360];

pub enum Action {
    Download,
    /// Queue the selected playlist entries.
    DownloadSelected,
    ChangeFolder,
}

/// Everything the card shows or edits.
pub struct Props<'a> {
    pub lookup: &'a Lookup,
    pub choice: &'a mut Choice,
    /// One flag per playlist entry (`MediaInfo::entries()` order).
    pub selected: &'a mut Vec<bool>,
    pub output_dir: &'a Path,
    pub can_download: bool,
    /// Edited in place: it is the setting.
    pub audio_format: &'a mut AudioFormat,
}

pub fn show(ui: &mut egui::Ui, props: Props<'_>) -> Option<Action> {
    let mut action = None;
    card(ui, |ui| match props.lookup {
        Lookup::Idle => {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(RichText::new("⬇").size(40.0).weak());
                ui.label(
                    RichText::new(tr!(
                        "Paste a link to get started",
                        "Cole um link para começar"
                    ))
                    .size(16.0),
                );
                ui.weak(tr!(
                    "YouTube, Vimeo, Instagram, X, TikTok, SoundCloud and many more.",
                    "YouTube, Vimeo, Instagram, X, TikTok, SoundCloud e muitos outros."
                ));
                ui.add_space(24.0);
            });
        }
        Lookup::Loading { url } => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr!("Looking up the link…", "Buscando o link…"));
            });
            ui.add(egui::Label::new(RichText::new(url).weak()).truncate());
        }
        Lookup::Failed { url, error } => {
            ui.colored_label(ui.visuals().error_fg_color, error.to_string());
            ui.add(egui::Label::new(RichText::new(url).weak()).truncate());
        }
        Lookup::Loaded { info, .. } if info.is_playlist() => {
            action = playlist(
                ui,
                info,
                props.choice,
                props.audio_format,
                props.selected,
                props.output_dir,
                props.can_download,
            );
        }
        Lookup::Loaded { info, .. } => {
            action = video(
                ui,
                info,
                props.choice,
                props.audio_format,
                props.output_dir,
                props.can_download,
            );
        }
    });
    action
}

fn video(
    ui: &mut egui::Ui,
    info: &MediaInfo,
    choice: &mut Choice,
    audio: &mut AudioFormat,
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
            let title = info
                .title
                .as_deref()
                .unwrap_or(tr!("Untitled", "Sem título"));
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

            let heights: Vec<u32> = info
                .heights()
                .into_iter()
                .filter(|h| *h >= 144)
                .take(6)
                .collect();
            quality_row(ui, &heights, choice, audio, true);
            save_to_row(ui, output_dir, &mut action);

            ui.add_space(4.0);
            if download_button(ui, tr!("Download", "Baixar"), can_download) {
                action = Some(Action::Download);
            }
        });
    });

    ui.add_space(4.0);
    egui::CollapsingHeader::new(tr!("All formats", "Todos os formatos"))
        .id_salt("formats")
        .show(ui, |ui| formats_table(ui, info, choice));
    action
}

fn playlist(
    ui: &mut egui::Ui,
    info: &MediaInfo,
    choice: &mut Choice,
    audio: &mut AudioFormat,
    selected: &mut Vec<bool>,
    output_dir: &Path,
    can_download: bool,
) -> Option<Action> {
    let mut action = None;
    let entries: Vec<&Entry> = info.entries().collect();
    selected.resize(entries.len(), true);

    ui.label(
        RichText::new(info.title.as_deref().unwrap_or("Playlist"))
            .size(17.0)
            .strong(),
    );
    let meta: Vec<String> = [
        Some(tr!(
            format!("Playlist  ·  {} videos", entries.len()),
            format!("Playlist  ·  {} vídeos", entries.len())
        )),
        info.uploader.clone().or_else(|| info.channel.clone()),
        info.extractor_key.clone(),
    ]
    .into_iter()
    .flatten()
    .collect();
    ui.weak(meta.join("  ·  "));
    ui.add_space(4.0);

    let count = selected.iter().filter(|s| **s).count();
    ui.horizontal(|ui| {
        if ui
            .small_button(tr!("Select all", "Selecionar todos"))
            .clicked()
        {
            selected.iter_mut().for_each(|s| *s = true);
        }
        if ui
            .small_button(tr!("Select none", "Desmarcar todos"))
            .clicked()
        {
            selected.iter_mut().for_each(|s| *s = false);
        }
        ui.weak(tr!(
            format!("{count} of {} selected", entries.len()),
            format!("{count} de {} selecionados", entries.len())
        ));
    });

    egui::ScrollArea::vertical()
        .id_salt("playlist_entries")
        .max_height(280.0)
        .show(ui, |ui| {
            for (i, (entry, checked)) in entries.iter().zip(selected.iter_mut()).enumerate() {
                ui.horizontal(|ui| {
                    ui.checkbox(checked, "");
                    ui.weak(format!("{:>3}", i + 1));
                    ui.add(
                        egui::Label::new(
                            entry
                                .title
                                .as_deref()
                                .unwrap_or(tr!("Untitled", "Sem título")),
                        )
                        .truncate(),
                    );
                    if let Some(d) = entry.duration {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.weak(fmt::duration(d));
                        });
                    }
                });
            }
        });

    ui.add_space(4.0);
    quality_row(ui, &PLAYLIST_HEIGHTS, choice, audio, false);
    save_to_row(ui, output_dir, &mut action);
    ui.add_space(4.0);
    let label = match count {
        1 => tr!("Download 1 video", "Baixar 1 vídeo").to_string(),
        n => tr!(format!("Download {n} videos"), format!("Baixar {n} vídeos")),
    };
    if download_button(ui, &label, can_download && count > 0) {
        action = Some(Action::DownloadSelected);
    }
    action
}

/// Quality presets. `exact` heights come from the video itself; otherwise
/// they are caps ("up to 720p") since playlist videos may differ.
fn quality_row(
    ui: &mut egui::Ui,
    heights: &[u32],
    choice: &mut Choice,
    audio: &mut AudioFormat,
    exact: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(tr!("Quality", "Qualidade"));
        ui.selectable_value(choice, Choice::Best, tr!("Best", "Melhor"));
        let mut shown: Vec<u32> = heights.to_vec();
        // A default from Settings the video doesn't have still shows as selected.
        if let Choice::Height(h) = choice {
            if !shown.contains(h) {
                shown.push(*h);
                shown.sort_unstable_by(|a, b| b.cmp(a));
            }
        }
        for h in shown {
            let text = if exact {
                format!("{h}p")
            } else {
                format!("≤{h}p")
            };
            ui.selectable_value(choice, Choice::Height(h), text);
        }
        ui.separator();
        ui.selectable_value(choice, Choice::Audio, tr!("♫ Music", "♫ Música"))
            .on_hover_text(tr!(
                "Audio only, with artist, title and cover art",
                "Só o áudio, com artista, título e capa"
            ));
        if *choice == Choice::Audio {
            egui::ComboBox::from_id_salt("audio_format")
                .width(70.0)
                .selected_text(audio.label())
                .show_ui(ui, |ui| {
                    for f in AudioFormat::ALL {
                        ui.selectable_value(audio, f, f.label());
                    }
                });
        }
        if let Choice::Format(id) = choice {
            ui.separator();
            ui.weak(tr!(format!("format {id}"), format!("formato {id}")));
        }
    });
}

fn save_to_row(ui: &mut egui::Ui, output_dir: &Path, action: &mut Option<Action>) {
    ui.horizontal(|ui| {
        ui.label(tr!("Save to", "Salvar em"));
        if ui.small_button(tr!("Change…", "Alterar…")).clicked() {
            *action = Some(Action::ChangeFolder);
        }
        // Last in the row, so a long path is shortened instead of widening the layout.
        ui.add(egui::Label::new(RichText::new(fmt::path(output_dir)).monospace()).truncate())
            .on_hover_text(output_dir.display().to_string());
    });
}

fn download_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let button = egui::Button::new(RichText::new(label).size(16.0).strong())
        .fill(ui.visuals().selection.bg_fill)
        .min_size(egui::vec2(150.0, 36.0));
    ui.add_enabled(enabled, button)
        .on_disabled_hover_text(tr!(
            "The downloader is still getting ready, or nothing is selected.",
            "O downloader ainda está se preparando, ou nada foi selecionado."
        ))
        .clicked()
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
        ui.weak(tr!(
            "No individual formats listed for this link.",
            "Nenhum formato individual listado para este link."
        ));
        return;
    }
    ui.weak(
        tr!("Pick one to download exactly that format. Video-only formats get the best audio added.", "Escolha um para baixar exatamente esse formato. Formatos só de vídeo recebem o melhor áudio."),
    );
    egui::ScrollArea::vertical()
        .id_salt("formats_scroll")
        .max_height(260.0)
        .show(ui, |ui| {
            egui::Grid::new("formats_grid")
                .striped(true)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for header in [
                        "ID",
                        tr!("Contains", "Contém"),
                        tr!("Resolution", "Resolução"),
                        "FPS",
                        "Ext",
                        "Codecs",
                        tr!("Size", "Tamanho"),
                        tr!("Note", "Nota"),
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
                            (true, true) => tr!("video + audio", "vídeo + áudio"),
                            (true, false) => tr!("video", "vídeo"),
                            _ => tr!("audio", "áudio"),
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

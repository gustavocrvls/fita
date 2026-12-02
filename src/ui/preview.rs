//! The card that shows what's behind a link, and lets the user pick a format.

use std::path::Path;

use baixavideo::engine::{
    settings::Quality,
    ytdlp::{
        AudioFormat, Container, Entry, Format, FormatPreset, MediaInfo, YtDlpError,
        MP4_COMPATIBLE_MAX_HEIGHT,
    },
};
use baixavideo::tr;
use eframe::egui;

use super::{
    card, fmt,
    theme::{self, caps, meta},
};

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
    /// MP4 (compatible) caps YouTube at 1080p: higher choices are hidden.
    pub container: Container,
}

pub fn show(ui: &mut egui::Ui, props: Props<'_>) -> Option<Action> {
    let mut action = None;
    card(ui, |ui| match props.lookup {
        Lookup::Idle => {
            ui.add_space(28.0);
            ui.label(caps(tr!("Ready", "Pronto")).color(theme::accent_ink()));
            ui.add_space(2.0);
            ui.label(theme::title(
                tr!("Paste a link to get started.", "Cole um link para começar."),
                26.0,
            ));
            ui.add_space(6.0);
            ui.label(meta(tr!(
                "YouTube · Vimeo · Instagram · X · TikTok · SoundCloud · and 1,800+ other sites",
                "YouTube · Vimeo · Instagram · X · TikTok · SoundCloud · e mais de 1.800 sites"
            )));
            ui.add_space(28.0);
        }
        Lookup::Loading { url } => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(14.0).color(theme::accent_ink()));
                ui.label(caps(tr!("Looking up the link", "Buscando o link")).color(theme::text()));
            });
            ui.add(egui::Label::new(meta(url)).truncate());
        }
        Lookup::Failed { url, error } => {
            ui.label(caps(tr!("Error", "Erro")).color(theme::error()));
            ui.label(theme::title(error.to_string(), 16.0));
            ui.add(egui::Label::new(meta(url)).truncate());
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
                props.container,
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
                props.container,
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
    container: Container,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal_top(|ui| {
        let thumb_size = egui::vec2(256.0, 144.0);
        match &info.thumbnail {
            Some(url) => {
                ui.add(
                    egui::Image::new(url.as_str())
                        .fit_to_exact_size(thumb_size)
                        .corner_radius(2.0),
                );
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(thumb_size, egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
            }
        }

        ui.vertical(|ui| {
            let title = info
                .title
                .as_deref()
                .unwrap_or(tr!("Untitled", "Sem título"));
            ui.label(theme::title(title, 19.0));
            let details: Vec<String> = [
                info.uploader.clone().or_else(|| info.channel.clone()),
                info.duration.map(fmt::duration),
                info.extractor_key.clone(),
            ]
            .into_iter()
            .flatten()
            .collect();
            ui.label(caps(details.join("  ·  ")));
            ui.add_space(10.0);

            let mut heights: Vec<u32> = info.heights().into_iter().filter(|h| *h >= 144).collect();
            let capped = cap_for_mp4(&mut heights, container);
            heights.truncate(6);
            quality_row(ui, &heights, choice, audio, true);
            if capped {
                mp4_note(ui);
            }
            save_to_row(ui, output_dir, &mut action);

            ui.add_space(8.0);
            if download_button(ui, tr!("Download", "Baixar"), can_download) {
                action = Some(Action::Download);
            }
        });
    });

    ui.add_space(4.0);
    ui.add_space(4.0);
    egui::CollapsingHeader::new(caps(tr!("All formats", "Todos os formatos")))
        .id_salt("formats")
        .show(ui, |ui| formats_table(ui, info, choice));
    action
}

#[allow(clippy::too_many_arguments)] // plain widget inputs; a struct adds nothing here
fn playlist(
    ui: &mut egui::Ui,
    info: &MediaInfo,
    choice: &mut Choice,
    audio: &mut AudioFormat,
    selected: &mut Vec<bool>,
    output_dir: &Path,
    can_download: bool,
    container: Container,
) -> Option<Action> {
    let mut action = None;
    let entries: Vec<&Entry> = info.entries().collect();
    selected.resize(entries.len(), true);

    ui.label(theme::title(
        info.title.as_deref().unwrap_or("Playlist"),
        19.0,
    ));
    let details: Vec<String> = [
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
    ui.label(caps(details.join("  ·  ")));
    ui.add_space(8.0);

    let count = selected.iter().filter(|s| **s).count();
    ui.horizontal(|ui| {
        if ui
            .add(theme::button(tr!("Select all", "Selecionar todos")))
            .clicked()
        {
            selected.iter_mut().for_each(|s| *s = true);
        }
        if ui
            .add(theme::button(tr!("Select none", "Desmarcar todos")))
            .clicked()
        {
            selected.iter_mut().for_each(|s| *s = false);
        }
        ui.label(meta(tr!(
            format!("{count} of {} selected", entries.len()),
            format!("{count} de {} selecionados", entries.len())
        )));
    });

    egui::ScrollArea::vertical()
        .id_salt("playlist_entries")
        .max_height(280.0)
        .show(ui, |ui| {
            for (i, (entry, checked)) in entries.iter().zip(selected.iter_mut()).enumerate() {
                ui.horizontal(|ui| {
                    ui.checkbox(checked, "");
                    ui.label(meta(format!("{:03}", i + 1)).color(theme::faint()));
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
                            ui.label(meta(fmt::duration(d)));
                        });
                    }
                });
            }
        });

    ui.add_space(4.0);
    let mut heights = PLAYLIST_HEIGHTS.to_vec();
    let capped = cap_for_mp4(&mut heights, container);
    quality_row(ui, &heights, choice, audio, false);
    if capped {
        mp4_note(ui);
    }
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

/// MP4 (compatible) can't go above 1080p on YouTube: drops those heights.
/// Returns whether any were dropped.
fn cap_for_mp4(heights: &mut Vec<u32>, container: Container) -> bool {
    let before = heights.len();
    if container == Container::Mp4 {
        heights.retain(|h| *h <= MP4_COMPATIBLE_MAX_HEIGHT);
    }
    heights.len() != before
}

fn mp4_note(ui: &mut egui::Ui) {
    ui.label(meta(tr!(
        "MP4 (opens everywhere) goes up to 1080p here. For 4K, pick MKV in Settings.",
        "MP4 (abre em qualquer lugar) vai até 1080p aqui. Para 4K, escolha MKV em Configurações."
    )));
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
        theme::row_label(ui, tr!("Quality", "Qualidade"), 86.0);
        ui.selectable_value(choice, Choice::Best, theme::chip(tr!("Best", "Melhor")));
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
            ui.selectable_value(choice, Choice::Height(h), theme::chip(text));
        }
        ui.separator();
        ui.selectable_value(
            choice,
            Choice::Audio,
            theme::chip(tr!("♫ Music", "♫ Música")),
        )
        .on_hover_text(tr!(
            "Audio only, with artist, title and cover art",
            "Só o áudio, com artista, título e capa"
        ));
        if *choice == Choice::Audio {
            egui::ComboBox::from_id_salt("audio_format")
                .width(70.0)
                .selected_text(theme::chip(audio.label()))
                .show_ui(ui, |ui| {
                    for f in AudioFormat::ALL {
                        ui.selectable_value(audio, f, f.label());
                    }
                });
        }
        if let Choice::Format(id) = choice {
            ui.separator();
            ui.label(meta(tr!(format!("format {id}"), format!("formato {id}"))));
        }
    });
}

fn save_to_row(ui: &mut egui::Ui, output_dir: &Path, action: &mut Option<Action>) {
    ui.horizontal(|ui| {
        theme::row_label(ui, tr!("Save to", "Salvar em"), 86.0);
        if ui.add(theme::button(tr!("Change…", "Alterar…"))).clicked() {
            *action = Some(Action::ChangeFolder);
        }
        // Last in the row, so a long path is shortened instead of widening the layout.
        ui.add(egui::Label::new(meta(fmt::path(output_dir)).color(theme::text())).truncate())
            .on_hover_text(output_dir.display().to_string());
    });
}

fn download_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    theme::primary_action(ui, "download", label, tr!("Queued ✓", "Na fila ✓"), enabled)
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
        ui.label(meta(tr!(
            "No individual formats listed for this link.",
            "Nenhum formato individual listado para este link."
        )));
        return;
    }
    ui.label(meta(
        tr!("Pick one to download exactly that format. Video-only formats get the best audio added.", "Escolha um para baixar exatamente esse formato. Formatos só de vídeo recebem o melhor áudio."),
    ));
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
                        ui.label(caps(header));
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
                        ui.label(meta(f.format_note.as_deref().unwrap_or("")));
                        ui.end_row();
                    }
                });
        });
}

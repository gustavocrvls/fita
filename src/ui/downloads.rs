//! The list of downloads: progress, status and per-item buttons.

use std::path::PathBuf;

use baixavideo::engine::ytdlp::{DownloadEvent, DownloadHandle, DownloadOptions, Progress};
use baixavideo::tr;
use eframe::egui;

use super::{
    card, fmt,
    theme::{self, caps, meta},
};

pub struct Item {
    pub id: u64,
    pub title: String,
    pub options: DownloadOptions,
    pub status: Status,
    pub progress: Option<Progress>,
    /// Which file is downloading (video and audio are separate files when merged).
    pub part: u32,
    last_file: Option<PathBuf>,
    pub handle: Option<DownloadHandle>,
}

pub enum Status {
    /// Waiting for a free slot (see Settings → parallel downloads).
    Queued,
    Starting,
    Downloading,
    PostProcessing(String),
    Finished(Option<PathBuf>),
    Failed(String),
    Cancelled,
}

impl Item {
    pub fn new(id: u64, title: String, options: DownloadOptions) -> Self {
        Self {
            id,
            title,
            options,
            status: Status::Queued,
            progress: None,
            part: 0,
            last_file: None,
            handle: None,
        }
    }

    /// Queued or running: not finished yet.
    pub fn is_active(&self) -> bool {
        matches!(self.status, Status::Queued) || self.is_running()
    }

    /// yt-dlp is running for this item.
    pub fn is_running(&self) -> bool {
        matches!(
            self.status,
            Status::Starting | Status::Downloading | Status::PostProcessing(_)
        )
    }

    /// Back to the queue, for a retry.
    pub fn reset(&mut self) {
        self.status = Status::Queued;
        self.progress = None;
        self.part = 0;
        self.last_file = None;
        self.handle = None;
    }

    pub fn apply(&mut self, event: DownloadEvent) {
        match event {
            DownloadEvent::Progress(p) => {
                if p.filename.is_some() && p.filename != self.last_file {
                    self.part += 1;
                    self.last_file = p.filename.clone();
                }
                self.status = Status::Downloading;
                self.progress = Some(p);
            }
            DownloadEvent::PostProcessing(step) => self.status = Status::PostProcessing(step),
            DownloadEvent::Finished { file } => {
                self.status = Status::Finished(file);
                self.handle = None;
            }
            DownloadEvent::Failed(e) => {
                self.status = Status::Failed(e.to_string());
                self.handle = None;
            }
            DownloadEvent::Cancelled => {
                self.status = Status::Cancelled;
                self.handle = None;
            }
        }
    }
}

pub enum Action {
    Cancel(u64),
    Retry(u64),
    Remove(u64),
    Open(PathBuf),
    Reveal(PathBuf),
    ClearFinished,
}

pub fn show(ui: &mut egui::Ui, items: &[Item]) -> Vec<Action> {
    let mut actions = Vec::new();
    if items.is_empty() {
        return actions;
    }

    theme::section(ui, "Downloads", |ui| {
        if items.iter().any(|i| !i.is_active())
            && ui
                .add(theme::button(tr!("Clear finished", "Limpar concluídos")))
                .clicked()
        {
            actions.push(Action::ClearFinished);
        }
    });

    // Newest first; the queue itself still starts the oldest first.
    for item in items.iter().rev() {
        card(ui, |ui| row(ui, item, &mut actions));
        ui.add_space(4.0);
    }
    actions
}

fn row(ui: &mut egui::Ui, item: &Item, actions: &mut Vec<Action>) {
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            theme::tag(ui, fmt::preset_label(&item.options.preset.label()));
            ui.add(egui::Label::new(theme::title(&item.title, 14.5)).truncate());
        },
        |ui| {
            let mut button = |label: &str, action: Action| {
                if ui.add(theme::button(label)).clicked() {
                    actions.push(action);
                }
            };
            match &item.status {
                Status::Queued
                | Status::Starting
                | Status::Downloading
                | Status::PostProcessing(_) => {
                    button(tr!("Cancel", "Cancelar"), Action::Cancel(item.id));
                }
                Status::Finished(file) => {
                    button(tr!("Remove", "Remover"), Action::Remove(item.id));
                    if let Some(file) = file {
                        button(
                            tr!("Show in folder", "Mostrar na pasta"),
                            Action::Reveal(file.clone()),
                        );
                        button(tr!("Open", "Abrir"), Action::Open(file.clone()));
                    }
                }
                Status::Failed(_) | Status::Cancelled => {
                    button(tr!("Remove", "Remover"), Action::Remove(item.id));
                    button(tr!("Retry", "Tentar de novo"), Action::Retry(item.id));
                }
            }
        },
    );
    ui.add_space(2.0);

    match &item.status {
        Status::Queued => {
            theme::progress(ui, 0.0, false);
            ui.label(caps(tr!("Queued", "Na fila")));
        }
        Status::Starting => {
            theme::progress(ui, 0.0, true);
            ui.label(caps(tr!("Starting", "Iniciando")));
        }
        Status::Downloading => {
            let p = item.progress.clone().unwrap_or_default();
            theme::progress(ui, p.fraction.unwrap_or(0.0), false);
            ui.label(meta(progress_text(&p, item.part)));
        }
        Status::PostProcessing(step) => {
            theme::progress(ui, 1.0, true);
            ui.label(caps(match step.as_str() {
                "Merger" => tr!("Merging video and audio", "Juntando vídeo e áudio"),
                "ExtractAudio" => tr!("Converting audio", "Convertendo áudio"),
                "MetadataParser" | "FFmpegMetadata" | "Metadata" => {
                    tr!("Writing tags", "Gravando as tags")
                }
                "ThumbnailsConvertor" | "EmbedThumbnail" => {
                    tr!("Adding cover art", "Adicionando a capa")
                }
                "MoveFiles" => tr!("Finishing", "Finalizando"),
                _ => tr!("Processing", "Processando"),
            }));
        }
        Status::Finished(file) => {
            let name = file
                .as_deref()
                .and_then(|f| f.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(caps(tr!("Saved", "Salvo")).color(theme::accent_ink()));
                ui.add(egui::Label::new(meta(name)).truncate());
            });
        }
        Status::Failed(message) => {
            ui.label(caps(tr!("Failed", "Falhou")).color(theme::error()));
            ui.label(message);
        }
        Status::Cancelled => {
            ui.label(caps(tr!("Cancelled", "Cancelado")));
        }
    }
}

/// `54%  ·  12 MB of 46 MB  ·  2.1 MB/s  ·  0:12 left  ·  part 2`
fn progress_text(p: &Progress, part: u32) -> String {
    let mut parts = Vec::new();
    if let Some(f) = p.fraction {
        parts.push(format!("{:.0}%", f * 100.0));
    }
    match (p.downloaded_bytes, p.total_bytes) {
        (Some(d), Some(t)) => {
            let total = format!(
                "{}{}",
                if p.total_is_estimate { "~" } else { "" },
                fmt::bytes(t)
            );
            parts.push(tr!(
                format!("{} of {total}", fmt::bytes(d)),
                format!("{} de {total}", fmt::bytes(d))
            ));
        }
        (Some(d), None) => parts.push(fmt::bytes(d)),
        _ => {}
    }
    if let Some(s) = p.speed {
        parts.push(fmt::speed(s));
    }
    if let Some(eta) = p.eta {
        let eta = fmt::duration(eta as f64);
        parts.push(tr!(format!("{eta} left"), format!("faltam {eta}")));
    }
    if part > 1 {
        parts.push(tr!(format!("part {part}"), format!("parte {part}")));
    }
    if parts.is_empty() {
        tr!("Downloading…", "Baixando…").into()
    } else {
        parts.join("  ·  ")
    }
}

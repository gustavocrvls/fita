//! The list of downloads: progress, status and per-item buttons.

use std::path::PathBuf;

use baixavideo::engine::ytdlp::{DownloadEvent, DownloadHandle, DownloadOptions, Progress};
use baixavideo::tr;
use eframe::egui::{self, RichText};

use super::{card, fmt};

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

    ui.horizontal(|ui| {
        ui.heading("Downloads");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if items.iter().any(|i| !i.is_active())
                && ui
                    .small_button(tr!("Clear finished", "Limpar concluídos"))
                    .clicked()
            {
                actions.push(Action::ClearFinished);
            }
        });
    });

    for item in items {
        card(ui, |ui| row(ui, item, &mut actions));
        ui.add_space(2.0);
    }
    actions
}

fn row(ui: &mut egui::Ui, item: &Item, actions: &mut Vec<Action>) {
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.weak(fmt::preset_label(&item.options.preset.label()));
            ui.add(egui::Label::new(RichText::new(&item.title).strong()).truncate());
        },
        |ui| match &item.status {
            Status::Queued | Status::Starting | Status::Downloading | Status::PostProcessing(_) => {
                if ui.button(tr!("Cancel", "Cancelar")).clicked() {
                    actions.push(Action::Cancel(item.id));
                }
            }
            Status::Finished(file) => {
                if ui.button(tr!("Remove", "Remover")).clicked() {
                    actions.push(Action::Remove(item.id));
                }
                if let Some(file) = file {
                    if ui
                        .button(tr!("Show in folder", "Mostrar na pasta"))
                        .clicked()
                    {
                        actions.push(Action::Reveal(file.clone()));
                    }
                    if ui.button(tr!("Open", "Abrir")).clicked() {
                        actions.push(Action::Open(file.clone()));
                    }
                }
            }
            Status::Failed(_) | Status::Cancelled => {
                if ui.button(tr!("Remove", "Remover")).clicked() {
                    actions.push(Action::Remove(item.id));
                }
                if ui.button(tr!("Retry", "Tentar de novo")).clicked() {
                    actions.push(Action::Retry(item.id));
                }
            }
        },
    );

    match &item.status {
        Status::Queued => {
            ui.add(egui::ProgressBar::new(0.0).desired_height(6.0));
            ui.weak(tr!("Waiting in queue…", "Aguardando na fila…"));
        }
        Status::Starting => {
            ui.add(
                egui::ProgressBar::new(0.0)
                    .desired_height(6.0)
                    .animate(true),
            );
            ui.weak(tr!("Starting…", "Iniciando…"));
        }
        Status::Downloading => {
            let p = item.progress.clone().unwrap_or_default();
            ui.add(egui::ProgressBar::new(p.fraction.unwrap_or(0.0)).desired_height(6.0));
            ui.weak(progress_text(&p, item.part));
        }
        Status::PostProcessing(step) => {
            ui.add(
                egui::ProgressBar::new(1.0)
                    .desired_height(6.0)
                    .animate(true),
            );
            ui.weak(match step.as_str() {
                "Merger" => tr!("Merging video and audio…", "Juntando vídeo e áudio…"),
                "ExtractAudio" => tr!("Converting audio…", "Convertendo áudio…"),
                "MetadataParser" | "FFmpegMetadata" | "Metadata" => {
                    tr!("Writing tags…", "Gravando as tags…")
                }
                "ThumbnailsConvertor" | "EmbedThumbnail" => {
                    tr!("Adding cover art…", "Adicionando a capa…")
                }
                "MoveFiles" => tr!("Finishing…", "Finalizando…"),
                _ => tr!("Processing…", "Processando…"),
            });
        }
        Status::Finished(file) => {
            let name = file
                .as_deref()
                .and_then(|f| f.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| tr!("Done", "Concluído").into());
            ui.horizontal(|ui| {
                ui.colored_label(egui::Color32::from_rgb(90, 190, 110), tr!("Saved", "Salvo"));
                ui.add(egui::Label::new(RichText::new(name).weak()).truncate());
            });
        }
        Status::Failed(message) => {
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
        Status::Cancelled => {
            ui.weak(tr!("Cancelled", "Cancelado"));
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

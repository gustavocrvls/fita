//! The History page: finished downloads, newest first.

use std::path::PathBuf;

use baixavideo::engine::history::Entry;
use baixavideo::tr;
use eframe::egui;

use super::{
    fmt,
    theme::{self, meta},
};

pub enum Action {
    Open(PathBuf),
    Reveal(PathBuf),
    CopyLink(String),
    /// Look the link up again on the Download tab.
    LookUp(String),
    Remove(usize),
    Clear,
}

pub fn show(
    ui: &mut egui::Ui,
    entries: &[Entry],
    filter: &mut String,
    confirm_clear: &mut bool,
    now: u64,
) -> Vec<Action> {
    let mut actions = Vec::new();

    theme::section(
        ui,
        &format!("{:02}", entries.len()),
        tr!("History", "Histórico"),
        |ui| {
            if !entries.is_empty() {
                if *confirm_clear {
                    if ui.add(theme::button(tr!("Cancel", "Cancelar"))).clicked() {
                        *confirm_clear = false;
                    }
                    if ui
                        .add(
                            theme::button(tr!("Yes, clear", "Sim, limpar"))
                                .stroke(egui::Stroke::new(1.0, theme::ERROR)),
                        )
                        .clicked()
                    {
                        actions.push(Action::Clear);
                        *confirm_clear = false;
                    }
                    ui.label(meta(tr!(
                        "Clear the whole history? Files stay where they are.",
                        "Limpar todo o histórico? Os arquivos continuam onde estão."
                    )));
                } else if ui
                    .add(theme::button(tr!("Clear history", "Limpar histórico")))
                    .clicked()
                {
                    *confirm_clear = true;
                }
            }
            theme::text_field(
                ui,
                egui::TextEdit::singleline(filter)
                    .hint_text(tr!("Search…", "Buscar…"))
                    .font(egui::TextStyle::Monospace)
                    .desired_width(200.0),
            );
        },
    );
    ui.add_space(4.0);

    if entries.is_empty() {
        ui.add_space(24.0);
        ui.label(meta(tr!(
            "Nothing downloaded yet. Finished downloads show up here.",
            "Nada baixado ainda. Os downloads concluídos aparecem aqui."
        )));
        return actions;
    }

    let needle = filter.trim().to_lowercase();
    let mut shown = 0;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            for (index, entry) in entries.iter().enumerate() {
                if !needle.is_empty()
                    && !entry.title.to_lowercase().contains(&needle)
                    && !entry.url.to_lowercase().contains(&needle)
                {
                    continue;
                }
                shown += 1;
                let file_exists = entry.file.as_deref().is_some_and(|f| f.exists());

                egui::Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        ui.vertical(|ui| {
                            ui.add(egui::Label::new(theme::title(&entry.title, 14.5)).truncate());
                            let mut details = vec![
                                fmt::preset_label(&entry.format),
                                fmt::ago(now, entry.finished_at),
                            ];
                            match (&entry.file, file_exists) {
                                (Some(f), true) => details.extend(
                                    f.file_name().map(|n| n.to_string_lossy().into_owned()),
                                ),
                                (Some(_), false) => details.push(
                                    tr!(
                                        "file was moved or deleted",
                                        "o arquivo foi movido ou apagado"
                                    )
                                    .into(),
                                ),
                                (None, _) => {}
                            }
                            ui.add(egui::Label::new(meta(details.join("  ·  "))).truncate());
                        });
                    },
                    |ui| {
                        if ui.add(theme::button(tr!("Remove", "Remover"))).clicked() {
                            actions.push(Action::Remove(index));
                        }
                        if ui
                            .add(theme::button(tr!("Copy link", "Copiar link")))
                            .clicked()
                        {
                            actions.push(Action::CopyLink(entry.url.clone()));
                        }
                        if ui
                            .add(theme::button(tr!("Download again", "Baixar de novo")))
                            .clicked()
                        {
                            actions.push(Action::LookUp(entry.url.clone()));
                        }
                        if let (Some(file), true) = (&entry.file, file_exists) {
                            if ui
                                .add(theme::button(tr!("Show in folder", "Mostrar na pasta")))
                                .clicked()
                            {
                                actions.push(Action::Reveal(file.clone()));
                            }
                            if ui.add(theme::button(tr!("Open", "Abrir"))).clicked() {
                                actions.push(Action::Open(file.clone()));
                            }
                        }
                    },
                );
                ui.add_space(2.0);
                ui.separator();
                ui.add_space(2.0);
            }
            if shown == 0 {
                ui.label(meta(tr!("No matches.", "Nenhum resultado.")));
            }
        });
    actions
}

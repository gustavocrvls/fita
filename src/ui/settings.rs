//! The Settings page. Edits `Settings` in place; `App` saves when it changes.

use std::path::Path;

use baixavideo::engine::{
    settings::{Quality, Settings, BROWSERS, MAX_PARALLEL},
    ytdlp::{
        AudioFormat, Container, Subtitles, DEFAULT_MUSIC_TEMPLATE, DEFAULT_TEMPLATE, MP3_BITRATES,
    },
};
use baixavideo::tr;
use baixavideo::{engine::settings::Appearance, i18n::Language};
use eframe::egui::{self, RichText};

use super::{card, fmt, theme};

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

const QUALITIES: [Quality; 8] = [
    Quality::Best,
    Quality::Height(2160),
    Quality::Height(1440),
    Quality::Height(1080),
    Quality::Height(720),
    Quality::Height(480),
    Quality::Height(360),
    Quality::Audio,
];

fn quality_label(q: Quality) -> String {
    match q {
        Quality::Best => tr!("Best available", "Melhor disponível").into(),
        Quality::Height(h) => tr!(format!("Up to {h}p"), format!("Até {h}p")),
        Quality::Audio => tr!("Music (audio only)", "Música (só áudio)").into(),
    }
}

fn audio_format_hint(f: AudioFormat) -> &'static str {
    match f {
        AudioFormat::Mp3 => tr!("Plays everywhere.", "Toca em qualquer lugar."),
        AudioFormat::M4a => tr!(
            "AAC, as YouTube serves it: no re-encoding. Good for Apple devices.",
            "AAC, como o YouTube fornece: sem reconversão. Bom para aparelhos Apple."
        ),
        AudioFormat::Opus => tr!(
            "YouTube's best audio, kept as-is. Smallest files; not every player supports it.",
            "O melhor áudio do YouTube, sem alteração. Arquivos menores; nem todo player suporta."
        ),
        AudioFormat::Flac => tr!(
            "Lossless container. Bigger files, same sound as the source.",
            "Formato sem perdas. Arquivos maiores, mesmo som da fonte."
        ),
        AudioFormat::Wav => tr!(
            "Uncompressed, for editing software. No cover art.",
            "Sem compressão, para programas de edição. Sem capa."
        ),
    }
}

fn bitrate_label(kbps: u32) -> String {
    match kbps {
        0 => tr!("Best (variable, ~245 kbps)", "Melhor (variável, ~245 kbps)").into(),
        k => format!("{k} kbps"),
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
            ui.label(theme::caps(tr!("Save to", "Salvar em")));
            ui.horizontal(|ui| {
                if ui.add(theme::button(tr!("Change…", "Alterar…"))).clicked() {
                    actions.push(Action::ChangeFolder);
                }
                if s.output_dir.is_some()
                    && ui
                        .add(theme::button(tr!("Use Downloads", "Usar Downloads")))
                        .clicked()
                {
                    actions.push(Action::UseDownloadsFolder);
                }
                ui.add(
                    egui::Label::new(theme::meta(fmt::path(p.output_dir)).color(theme::text()))
                        .truncate(),
                );
            });
            ui.end_row();

            ui.label(theme::caps(tr!("Default quality", "Qualidade padrão")));
            egui::ComboBox::from_id_salt("default_quality")
                .selected_text(quality_label(s.default_quality))
                .show_ui(ui, |ui| {
                    for q in QUALITIES {
                        ui.selectable_value(&mut s.default_quality, q, quality_label(q));
                    }
                });
            ui.end_row();

            ui.label(theme::caps(tr!("Video format", "Formato do vídeo")));
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.container, Container::Mp4, "MP4")
                    .on_hover_text(tr!(
                        "Opens everywhere (QuickTime, iPhone, TVs, Windows): H.264 + AAC. On YouTube that means up to 1080p, since higher resolutions only come as AV1/VP9.",
                        "Abre em qualquer lugar (QuickTime, iPhone, TVs, Windows): H.264 + AAC. No YouTube vai até 1080p, porque acima disso o YouTube só oferece AV1/VP9."
                    ));
                ui.radio_value(&mut s.container, Container::Mkv, "MKV")
                    .on_hover_text(tr!(
                        "Highest quality (4K/8K, AV1 or VP9) in an MKV file. Opens in VLC or IINA, not in QuickTime.",
                        "Qualidade máxima (4K/8K, AV1 ou VP9) em arquivo MKV. Abre no VLC ou IINA, não no QuickTime."
                    ));
                ui.radio_value(&mut s.container, Container::Auto, "Original")
                    .on_hover_text(tr!(
                        "Whatever the site serves (often .webm on YouTube). Doesn't open in QuickTime either.",
                        "O que o site fornecer (geralmente .webm no YouTube). Também não abre no QuickTime."
                    ));
            });
            ui.end_row();

            ui.label(theme::caps(tr!(
                "Parallel downloads",
                "Downloads simultâneos"
            )));
            ui.add(egui::Slider::new(&mut s.max_parallel, 1..=MAX_PARALLEL));
            ui.end_row();

            ui.label(theme::caps(tr!("File names", "Nomes dos arquivos")));
            ui.horizontal(|ui| {
                theme::text_field(
                    ui,
                    egui::TextEdit::singleline(&mut s.filename_template)
                        .desired_width(300.0)
                        .font(egui::TextStyle::Monospace),
                );
                if s.filename_template != DEFAULT_TEMPLATE
                    && ui.add(theme::button(tr!("Reset", "Restaurar"))).clicked()
                {
                    s.filename_template = DEFAULT_TEMPLATE.into();
                }
            });
            ui.end_row();
            ui.label("");
            ui.hyperlink_to(
                RichText::new(tr!("yt-dlp output template: %(title)s, %(uploader)s, %(upload_date)s, %(id)s, %(ext)s …", "Modelo de nome do yt-dlp: %(title)s, %(uploader)s, %(upload_date)s, %(id)s, %(ext)s …")).weak(),
                "https://github.com/yt-dlp/yt-dlp#output-template",
            );
            ui.end_row();
        });
    });

    section(ui, "Extras", |ui| {
        grid(ui, "settings_extras", |ui| {
            ui.label(theme::caps(tr!("Subtitles", "Legendas")));
            ui.horizontal(|ui| {
                let label = |v: Subtitles| match v {
                    Subtitles::Off => tr!("Off", "Desligadas"),
                    Subtitles::Embed => tr!("Inside the video", "Dentro do vídeo"),
                    Subtitles::Files => tr!("Separate files", "Arquivos separados"),
                };
                egui::ComboBox::from_id_salt("subtitles")
                    .selected_text(label(s.subtitles))
                    .show_ui(ui, |ui| {
                        for v in [Subtitles::Off, Subtitles::Embed, Subtitles::Files] {
                            ui.selectable_value(&mut s.subtitles, v, label(v));
                        }
                    });
                ui.add_enabled_ui(s.subtitles != Subtitles::Off, |ui| {
                    ui.label(theme::caps(tr!("languages", "idiomas")));
                    theme::text_field(
                        ui,
                        egui::TextEdit::singleline(&mut s.subtitle_langs)
                            .desired_width(120.0)
                            .hint_text("en.*,pt.*"),
                    )
                    .on_hover_text(tr!(
                        "Comma-separated, e.g. en.*,pt.* — or all",
                        "Separados por vírgula, ex.: en.*,pt.* — ou all"
                    ));
                });
            });
            ui.end_row();

            ui.label(theme::caps(tr!("Embed", "Incluir no arquivo")));
            ui.vertical(|ui| {
                ui.checkbox(&mut s.embed_metadata, tr!("Title, artist and date", "Título, artista e data"));
                ui.add_enabled(
                    s.container != Container::Auto || s.default_quality == Quality::Audio,
                    egui::Checkbox::new(&mut s.embed_thumbnail, tr!("Thumbnail as cover art", "Miniatura como capa")),
                )
                .on_disabled_hover_text(tr!("Not possible with the Original video format (.webm). Audio downloads still get it.", "Não é possível com o formato Original (.webm). Downloads de áudio continuam com a capa."));
            });
            ui.end_row();
        });
    });

    section(ui, tr!("Music", "Música"), |ui| {
        grid(ui, "settings_music", |ui| {
            ui.label(theme::caps(tr!("Audio format", "Formato do áudio")));
            ui.horizontal(|ui| {
                for f in AudioFormat::ALL {
                    ui.radio_value(&mut s.audio_format, f, f.label())
                        .on_hover_text(audio_format_hint(f));
                }
            });
            ui.end_row();

            ui.label(theme::caps(tr!("MP3 quality", "Qualidade do MP3")));
            ui.add_enabled_ui(s.audio_format == AudioFormat::Mp3, |ui| {
                egui::ComboBox::from_id_salt("mp3_bitrate")
                    .selected_text(bitrate_label(s.mp3_bitrate))
                    .show_ui(ui, |ui| {
                        for b in MP3_BITRATES {
                            ui.selectable_value(&mut s.mp3_bitrate, b, bitrate_label(b));
                        }
                    });
            });
            ui.end_row();

            ui.label(theme::caps(tr!("Tags", "Tags")));
            ui.checkbox(
                &mut s.music_tags,
                tr!("Detect artist and song title", "Detectar artista e nome da música"),
            )
            .on_hover_text(tr!(
                "Uses YouTube Music's data, or titles like \"Artist - Song\". Removes \"(Official Video)\" and similar from the title.",
                "Usa os dados do YouTube Music, ou títulos como \"Artista - Música\". Remove \"(Official Video)\" e afins do título."
            ));
            ui.end_row();

            ui.label(theme::caps(tr!("File names", "Nomes dos arquivos")));
            ui.add_enabled_ui(s.music_tags, |ui| {
                ui.horizontal(|ui| {
                    theme::text_field(
                        ui,
                        egui::TextEdit::singleline(&mut s.music_template)
                            .desired_width(440.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    if s.music_template != DEFAULT_MUSIC_TEMPLATE
                        && ui.add(theme::button(tr!("Reset", "Restaurar"))).clicked()
                    {
                        s.music_template = DEFAULT_MUSIC_TEMPLATE.into();
                    }
                });
            });
            ui.end_row();
        });
        ui.label(theme::meta(tr!(
            "Cover art is cropped to a square. FLAC and WAV don't sound better than the original; pick them only if an app needs them.",
            "A capa é recortada em quadrado. FLAC e WAV não soam melhor que o original; escolha só se algum app precisar."
        )));
    });

    section(ui, tr!("Network", "Rede"), |ui| {
        grid(ui, "settings_network", |ui| {
            ui.label(theme::caps(tr!("Sign-in cookies", "Cookies de login")));
            ui.vertical(|ui| {
                let current = s
                    .cookies_from_browser
                    .as_deref()
                    .map_or(tr!("None", "Nenhum").to_string(), capitalize);
                egui::ComboBox::from_id_salt("cookies")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut s.cookies_from_browser,
                            None,
                            tr!("None", "Nenhum"),
                        );
                        for b in BROWSERS {
                            ui.selectable_value(
                                &mut s.cookies_from_browser,
                                Some(b.to_string()),
                                capitalize(b),
                            );
                        }
                    });
                ui.label(theme::meta(tr!(
                    "Uses that browser's logins for sites that ask you to sign in.",
                    "Usa os logins desse navegador em sites que pedem login."
                )));
            });
            ui.end_row();

            ui.label(theme::caps("Proxy"));
            theme::text_field(
                ui,
                egui::TextEdit::singleline(&mut s.proxy)
                    .desired_width(300.0)
                    .hint_text(tr!(
                        "e.g. socks5://127.0.0.1:1080",
                        "ex.: socks5://127.0.0.1:1080"
                    )),
            );
            ui.end_row();
        });
    });

    section(ui, tr!("Language", "Idioma"), |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut s.language,
                Language::Auto,
                tr!("Automatic (system)", "Automático (sistema)"),
            );
            ui.radio_value(&mut s.language, Language::Pt, "Português");
            ui.radio_value(&mut s.language, Language::En, "English");
        });
    });

    section(ui, tr!("Appearance", "Aparência"), |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut s.appearance,
                Appearance::System,
                tr!("Automatic (system)", "Automático (sistema)"),
            );
            ui.radio_value(&mut s.appearance, Appearance::Dark, tr!("Dark", "Escuro"));
            ui.radio_value(&mut s.appearance, Appearance::Light, tr!("Light", "Claro"));
        });
    });

    section(ui, "yt-dlp", |ui| {
        ui.horizontal(|ui| {
            ui.label(format!(
                "{} {} ({})",
                tr!("Version", "Versão"),
                p.yt_dlp_version.unwrap_or("?"),
                if p.yt_dlp_updated {
                    tr!("updated", "atualizada")
                } else {
                    tr!("bundled", "embutida")
                }
            ));
        });
        ui.checkbox(
            &mut s.auto_update_ytdlp,
            tr!(
                "Update automatically (checks once a day)",
                "Atualizar automaticamente (verifica uma vez por dia)"
            ),
        );
        ui.label(theme::meta(tr!("Sites change often. If downloads from a site stop working, an update usually fixes it.", "Os sites mudam com frequência. Se os downloads de um site pararem de funcionar, uma atualização costuma resolver.")));
        ui.horizontal(|ui| {
            let working = matches!(p.update, UpdateStatus::Working);
            if ui
                .add_enabled(
                    p.engine_ready && !working,
                    theme::button(tr!("Check for update", "Procurar atualização")),
                )
                .clicked()
            {
                actions.push(Action::UpdateYtDlp);
            }
            if p.yt_dlp_updated
                && ui
                    .add_enabled(
                        !working,
                        theme::button(tr!("Use bundled version", "Usar versão embutida")),
                    )
                    .clicked()
            {
                actions.push(Action::ResetYtDlp);
            }
            match p.update {
                UpdateStatus::Idle => {}
                UpdateStatus::Working => {
                    ui.spinner();
                    ui.label(theme::caps(tr!("Checking…", "Verificando…")));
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

    section(ui, tr!("Storage", "Armazenamento"), |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::caps(tr!(
                "Settings and history:",
                "Configurações e histórico:"
            )));
            if ui.add(theme::button(tr!("Open", "Abrir"))).clicked() {
                actions.push(Action::OpenFolder(p.data_dir.to_path_buf()));
            }
            ui.add(
                egui::Label::new(theme::meta(fmt::path(p.data_dir)).color(theme::text()))
                    .truncate(),
            );
        });
        if p.portable {
            ui.label(theme::meta(tr!("Portable mode is on: everything is kept in the baixavideo-data folder next to the app.", "Modo portátil ativado: tudo fica na pasta baixavideo-data ao lado do app.")));
        } else if let Some(candidate) = p.portable_candidate {
            let at = fmt::path(candidate.parent().unwrap_or(candidate));
            ui.label(theme::meta(tr!(
                format!("To make baixavideo portable (e.g. on a USB stick), create a folder named baixavideo-data at {at} and restart."),
                format!("Para deixar o baixavideo portátil (ex.: num pendrive), crie uma pasta chamada baixavideo-data em {at} e reinicie.")
            )));
        }
    });

    actions
}

fn section(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    theme::section(ui, title, |_| {});
    card(ui, add_contents);
}

fn grid(ui: &mut egui::Ui, id: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([24.0, 10.0])
        .min_col_width(140.0)
        .show(ui, add_contents);
}

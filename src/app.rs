use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use baixavideo::engine::{
    binaries::{self, Binaries},
    history::{self, History},
    paths,
    settings::Settings,
    update,
    ytdlp::{self, DownloadEvent, DownloadOptions, FormatPreset, MediaInfo, YtDlpError},
};
use baixavideo::{i18n, tr};
use eframe::egui;

use crate::{
    desktop,
    ui::{
        self,
        downloads::{self, Item, Status},
        history as history_ui,
        preview::{self, Choice, Lookup},
        settings::{self as settings_ui, UpdateStatus},
        theme,
    },
};

/// Messages from background threads to the UI thread.
enum Event {
    EngineReady {
        bins: Binaries,
        yt_dlp_version: Option<String>,
    },
    EngineFailed(String),
    Info {
        generation: u64,
        url: String,
        result: Result<MediaInfo, YtDlpError>,
    },
    Download {
        id: u64,
        event: DownloadEvent,
    },
    UpdateFinished {
        result: Result<update::Outcome, update::UpdateError>,
        /// Started by the daily check, not the Settings button.
        auto: bool,
    },
}

enum Engine {
    Preparing,
    Ready {
        bins: Binaries,
        yt_dlp_version: Option<String>,
    },
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Download,
    History,
    Settings,
}

pub struct App {
    ctx: egui::Context,
    tx: Sender<Event>,
    events: Receiver<Event>,
    engine: Engine,

    data_dir: PathBuf,
    settings: Settings,
    /// What's on disk, to save only when something changed.
    saved_settings: Settings,
    history: History,
    tab: Tab,

    url: String,
    focus_url: bool,
    lookup: Lookup,
    /// Bumped on every lookup so late results of an older one are ignored.
    lookup_generation: u64,
    /// A lookup requested before the engine was ready.
    pending_lookup: Option<String>,
    choice: Choice,
    /// Checked playlist entries.
    selected: Vec<bool>,

    /// In queue order: oldest first.
    downloads: Vec<Item>,
    next_id: u64,

    update_status: UpdateStatus,
    /// The daily check runs once per launch, when the engine is first ready.
    auto_update_considered: bool,
    /// Shown in the status bar, e.g. after an automatic update.
    notice: Option<String>,
    history_filter: String,
    confirm_clear_history: bool,
    /// Last frame's header height: the area that drags the window.
    header_height: f32,

    #[cfg(debug_assertions)]
    dev: Option<crate::dev::Dev>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::setup_style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let data_dir = paths::data_dir();
        let settings = Settings::load(&data_dir);
        i18n::set(settings.language);
        theme::set_appearance(&cc.egui_ctx, settings.appearance);
        let (tx, events) = mpsc::channel();
        let app = Self {
            ctx: cc.egui_ctx.clone(),
            tx,
            events,
            engine: Engine::Preparing,
            history: History::load(&data_dir),
            choice: settings.default_quality.into(),
            saved_settings: settings.clone(),
            settings,
            data_dir,
            tab: Tab::Download,
            url: String::new(),
            focus_url: true,
            lookup: Lookup::Idle,
            lookup_generation: 0,
            pending_lookup: None,
            selected: Vec::new(),
            downloads: Vec::new(),
            next_id: 1,
            update_status: UpdateStatus::Idle,
            auto_update_considered: false,
            notice: None,
            history_filter: String::new(),
            confirm_clear_history: false,
            header_height: 60.0,
            #[cfg(debug_assertions)]
            dev: crate::dev::Dev::from_env(),
        };
        app.prepare_engine();
        app
    }

    /// Unpacks the bundled tools (or picks an updated yt-dlp) and runs
    /// `yt-dlp --version` once: on macOS the first run of a new yt-dlp takes
    /// ~15 s while the system scans it, so do it now, in the background.
    fn prepare_engine(&self) {
        let (tx, ctx, data_dir) = (self.tx.clone(), self.ctx.clone(), self.data_dir.clone());
        thread::spawn(move || {
            let event = match binaries::prepare(&paths::cache_dir()) {
                Ok(mut bins) => {
                    update::apply(&mut bins, &data_dir);
                    Event::EngineReady {
                        yt_dlp_version: ytdlp::version(&bins).ok(),
                        bins,
                    }
                }
                Err(e) => Event::EngineFailed(e.to_string()),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    fn bins(&self) -> Option<&Binaries> {
        match &self.engine {
            Engine::Ready { bins, .. } => Some(bins),
            _ => None,
        }
    }

    fn output_dir(&self) -> PathBuf {
        self.settings
            .output_dir
            .clone()
            .unwrap_or_else(desktop::default_download_dir)
    }

    fn change_output_dir(&mut self) {
        if let Some(dir) = desktop::pick_folder(&self.output_dir()) {
            self.settings.output_dir = Some(dir);
        }
    }

    // ---- lookups -------------------------------------------------------

    fn start_lookup(&mut self) {
        let url = self.url.trim().to_string();
        if url.is_empty() {
            return;
        }
        self.lookup_generation += 1;
        self.lookup = Lookup::Loading { url: url.clone() };
        self.choice = self.settings.default_quality.into();
        self.selected.clear();
        match self.bins().cloned() {
            Some(bins) => self.spawn_lookup(bins, url),
            None => self.pending_lookup = Some(url),
        }
    }

    fn spawn_lookup(&self, bins: Binaries, url: String) {
        let (tx, ctx, generation) = (self.tx.clone(), self.ctx.clone(), self.lookup_generation);
        let common = self.settings.common();
        thread::spawn(move || {
            let result = ytdlp::fetch_info(&bins, &url, &common);
            let _ = tx.send(Event::Info {
                generation,
                url,
                result,
            });
            ctx.request_repaint();
        });
    }

    // ---- downloads -----------------------------------------------------

    fn download_options(&self, url: String, preset: FormatPreset) -> DownloadOptions {
        let s = &self.settings;
        DownloadOptions {
            url,
            output_dir: self.output_dir(),
            preset,
            filename_template: s.filename_template.clone(),
            container: s.container,
            subtitles: s.subtitles,
            subtitle_langs: s.subtitle_langs.clone(),
            embed_metadata: s.embed_metadata,
            embed_thumbnail: s.embed_thumbnail,
            mp3_bitrate: s.mp3_bitrate,
            music_tags: s.music_tags,
            music_template: s.music_template.clone(),
            common: s.common(),
        }
    }

    fn enqueue(&mut self, title: String, options: DownloadOptions) {
        self.downloads.push(Item::new(self.next_id, title, options));
        self.next_id += 1;
    }

    fn download_current(&mut self) {
        let Lookup::Loaded { url, info } = &self.lookup else {
            return;
        };
        let url = info.webpage_url.clone().unwrap_or_else(|| url.clone());
        let title = info.title.clone().unwrap_or_else(|| url.clone());
        let options =
            self.download_options(url, self.choice.to_preset(info, self.settings.audio_format));
        self.enqueue(title, options);
    }

    fn download_selected_entries(&mut self) {
        let Lookup::Loaded { info, .. } = &self.lookup else {
            return;
        };
        let preset = self.choice.to_preset(info, self.settings.audio_format);
        let picks: Vec<(String, String)> = info
            .entries()
            .zip(&self.selected)
            .filter(|(_, selected)| **selected)
            .filter_map(|(entry, _)| {
                let url = entry.url.clone().filter(|u| u.starts_with("http"))?;
                Some((entry.title.clone().unwrap_or_else(|| url.clone()), url))
            })
            .collect();
        for (title, url) in picks {
            let options = self.download_options(url, preset.clone());
            self.enqueue(title, options);
        }
    }

    /// Starts queued downloads while there are free slots.
    fn pump_queue(&mut self) {
        let Some(bins) = self.bins().cloned() else {
            return;
        };
        let running = self.downloads.iter().filter(|i| i.is_running()).count();
        let mut free = usize::from(self.settings.max_parallel).saturating_sub(running);
        for item in &mut self.downloads {
            if free == 0 {
                break;
            }
            if matches!(item.status, Status::Queued) {
                launch(&bins, &self.tx, &self.ctx, item);
                free -= 1;
            }
        }
    }

    fn on_download_event(&mut self, id: u64, event: DownloadEvent) {
        let Some(item) = self.downloads.iter_mut().find(|i| i.id == id) else {
            return;
        };
        item.apply(event);
        if let Status::Finished(file) = &item.status {
            self.history.add(history::Entry {
                title: item.title.clone(),
                url: item.options.url.clone(),
                file: file.clone(),
                format: item.options.preset.label(),
                finished_at: history::now(),
            });
            let _ = self.history.save(&self.data_dir);
        }
    }

    fn apply_download_action(&mut self, action: downloads::Action) {
        use downloads::Action;
        match action {
            Action::Cancel(id) => {
                if let Some(item) = self.downloads.iter_mut().find(|i| i.id == id) {
                    match &item.handle {
                        Some(handle) => handle.cancel(),
                        None if matches!(item.status, Status::Queued) => {
                            item.status = Status::Cancelled
                        }
                        None => {}
                    }
                }
            }
            Action::Retry(id) => {
                if let Some(item) = self.downloads.iter_mut().find(|i| i.id == id) {
                    item.reset();
                }
            }
            Action::Remove(id) => self.downloads.retain(|i| i.id != id || i.is_running()),
            Action::ClearFinished => self.downloads.retain(Item::is_active),
            Action::Open(path) => desktop::open_file(&path),
            Action::Reveal(path) => desktop::reveal_in_folder(&path),
        }
    }

    // ---- settings & history -----------------------------------------

    fn apply_settings_action(&mut self, action: settings_ui::Action) {
        use settings_ui::Action;
        match action {
            Action::ChangeFolder => self.change_output_dir(),
            Action::UseDownloadsFolder => self.settings.output_dir = None,
            Action::OpenFolder(dir) => desktop::open_file(&dir),
            Action::UpdateYtDlp => self.spawn_update(self.yt_dlp_version(), false),
            Action::ResetYtDlp => {
                self.update_status = match update::reset(&self.data_dir) {
                    Ok(()) => {
                        // Going back is usually because a new release broke
                        // something: don't reinstall it on the next launch.
                        self.settings.auto_update_ytdlp = false;
                        self.notice = None;
                        self.engine = Engine::Preparing;
                        self.prepare_engine();
                        UpdateStatus::Done(
                            tr!(
                                "Using the bundled version. Automatic updates are now off.",
                                "Usando a versão embutida. As atualizações automáticas foram desligadas."
                            )
                            .into(),
                        )
                    }
                    Err(e) => UpdateStatus::Failed(tr!(
                        format!("Couldn't remove the updated copy: {e}"),
                        format!("Não foi possível remover a cópia atualizada: {e}")
                    )),
                };
            }
        }
    }

    fn yt_dlp_version(&self) -> Option<String> {
        match &self.engine {
            Engine::Ready { yt_dlp_version, .. } => yt_dlp_version.clone(),
            _ => None,
        }
    }

    /// Installs the latest yt-dlp release unless `current` already is it.
    fn spawn_update(&mut self, current: Option<String>, auto: bool) {
        if matches!(self.update_status, UpdateStatus::Working) {
            return;
        }
        self.update_status = UpdateStatus::Working;
        let (tx, ctx, data_dir) = (self.tx.clone(), self.ctx.clone(), self.data_dir.clone());
        thread::spawn(move || {
            let result = update::install_latest(&data_dir, current.as_deref());
            if result.is_ok() {
                let _ = update::record_check(&data_dir, history::now());
            }
            let _ = tx.send(Event::UpdateFinished { result, auto });
            ctx.request_repaint();
        });
    }

    /// The daily automatic check, once per launch.
    fn maybe_auto_update(&mut self) {
        if self.auto_update_considered || !self.settings.auto_update_ytdlp {
            return;
        }
        self.auto_update_considered = true;
        // Debug builds: `BAIXAVIDEO_DEV_FORCE_UPDATE=1` installs even when
        // up to date and not due, to exercise the whole path.
        #[cfg(debug_assertions)]
        let forced = std::env::var_os("BAIXAVIDEO_DEV_FORCE_UPDATE").is_some();
        #[cfg(not(debug_assertions))]
        let forced = false;
        if forced {
            self.spawn_update(None, true);
        } else if update::check_due(&self.data_dir, history::now()) {
            self.spawn_update(self.yt_dlp_version(), true);
        }
    }

    fn apply_history_action(&mut self, action: history_ui::Action) {
        use history_ui::Action;
        match action {
            Action::Open(path) => desktop::open_file(&path),
            Action::Reveal(path) => desktop::reveal_in_folder(&path),
            Action::CopyLink(url) => self.ctx.copy_text(url),
            Action::LookUp(url) => {
                self.tab = Tab::Download;
                self.url = url;
                self.start_lookup();
            }
            Action::Remove(index) => {
                if index < self.history.entries.len() {
                    self.history.entries.remove(index);
                    let _ = self.history.save(&self.data_dir);
                }
            }
            Action::Clear => {
                self.history.entries.clear();
                let _ = self.history.save(&self.data_dir);
            }
        }
    }

    fn save_settings_if_changed(&mut self) {
        if self.settings.language != self.saved_settings.language {
            i18n::set(self.settings.language);
        }
        if self.settings.appearance != self.saved_settings.appearance {
            theme::set_appearance(&self.ctx, self.settings.appearance);
        }
        if self.settings != self.saved_settings && self.settings.save(&self.data_dir).is_ok() {
            self.saved_settings = self.settings.clone();
        }
    }

    /// Debug builds: drive the UI from `BAIXAVIDEO_DEV_*` variables (see `dev.rs`).
    #[cfg(debug_assertions)]
    fn dev_tick(&mut self, ctx: &egui::Context) {
        let Some(mut dev) = self.dev.take() else {
            return;
        };
        if let Some(dir) = dev.output_dir.take() {
            self.settings.output_dir = Some(dir);
        }
        if let Some(tab) = dev.tab.take() {
            self.tab = tab;
        }
        if let Some(url) = dev.url.take() {
            self.url = url;
            self.start_lookup();
        }
        if dev.download && matches!(self.lookup, Lookup::Loaded { .. }) && self.bins().is_some() {
            dev.download = false;
            theme::trigger_feedback(ctx, "download");
            match &self.lookup {
                Lookup::Loaded { info, .. } if info.is_playlist() => {
                    self.download_selected_entries()
                }
                _ => self.download_current(),
            }
        }
        dev.tick(ctx);
        self.dev = Some(dev);
    }

    // ---- drawing -------------------------------------------------------

    fn header(&mut self, ui: &mut egui::Ui) {
        // The header is the title bar: its background (registered first, so
        // every widget on top still gets clicks) moves and zooms the window.
        let area = egui::Rect::from_min_size(
            ui.max_rect().min,
            egui::vec2(ui.max_rect().width(), self.header_height),
        );
        let background = ui.interact(
            area,
            ui.scope_id().with("titlebar"),
            egui::Sense::click_and_drag(),
        );
        if background.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if background.double_clicked() {
            let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        let top = ui.cursor().top();

        // macOS: the first row shares the title bar with the traffic lights
        // (centered ~14 pt from the top, ending ~70 pt from the left).
        #[cfg(target_os = "macos")]
        let (top_space, lights_inset) = (3.0, 58.0);
        #[cfg(not(target_os = "macos"))]
        let (top_space, lights_inset) = (14.0, 0.0);
        ui.add_space(top_space);
        ui.horizontal(|ui| {
            ui.add_space(lights_inset);
            ui.label(theme::title("baixavideo", 20.0));
            ui.add_space(4.0);
            ui.label(
                theme::caps(tr!("video downloader", "baixador de vídeos")).color(theme::faint()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 22.0;
                if theme::tab(
                    ui,
                    self.tab == Tab::Settings,
                    tr!("Settings", "Configurações"),
                )
                .clicked()
                {
                    self.tab = Tab::Settings;
                }
                if theme::tab(ui, self.tab == Tab::History, tr!("History", "Histórico")).clicked()
                {
                    self.tab = Tab::History;
                }
                let active = self.downloads.iter().filter(|i| i.is_active()).count();
                let label = if active > 0 {
                    tr!(format!("Download · {active}"), format!("Baixar · {active}"))
                } else {
                    tr!("Download", "Baixar").into()
                };
                if theme::tab(ui, self.tab == Tab::Download, &label).clicked() {
                    self.tab = Tab::Download;
                }
            });
        });
        ui.add_space(14.0);
        if self.tab == Tab::Download {
            self.url_bar(ui);
            ui.add_space(14.0);
        }
        self.header_height = ui.cursor().top() - top;
    }

    fn url_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let button_width = 110.0;
            let response = theme::text_field(
                ui,
                egui::TextEdit::singleline(&mut self.url)
                    .hint_text(tr!(
                        "Paste a video or playlist link…",
                        "Cole o link de um vídeo ou playlist…"
                    ))
                    .font(egui::TextStyle::Monospace)
                    .margin(egui::vec2(12.0, 9.0))
                    .desired_width(
                        ui.available_width() - button_width - ui.spacing().item_spacing.x,
                    ),
            );
            if std::mem::take(&mut self.focus_url) {
                response.request_focus();
            }
            // Pasting a link looks it up right away; Enter or the button too.
            let pasted = response.has_focus()
                && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
            let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let clicked = ui
                .add_enabled(
                    !self.url.trim().is_empty(),
                    theme::button(tr!("Look up", "Buscar"))
                        .min_size(egui::vec2(button_width, 34.0)),
                )
                .clicked();
            if pasted || entered || clicked {
                self.start_lookup();
            }
        });
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| match &self.engine {
            Engine::Preparing => {
                ui.add(egui::Spinner::new().size(12.0).color(theme::accent_ink()));
                ui.label(theme::caps(tr!(
                    "Preparing the downloader — the first launch can take up to a minute",
                    "Preparando o downloader — a primeira abertura pode levar até um minuto"
                )));
            }
            Engine::Ready {
                bins,
                yt_dlp_version,
            } => {
                ui.label(
                    egui::RichText::new("●")
                        .size(9.0)
                        .color(theme::accent_ink()),
                );
                ui.label(theme::caps(tr!("Ready", "Pronto")).color(theme::text()));
                ui.add_space(6.0);
                let check = |found: bool| if found { "ok" } else { "—" };
                ui.label(
                    theme::meta(format!(
                        "yt-dlp {}{}   ffmpeg {}   quickjs {}{}",
                        yt_dlp_version.as_deref().unwrap_or("?"),
                        if bins.yt_dlp_override.is_some() {
                            tr!(" (updated)", " (atualizado)")
                        } else {
                            ""
                        },
                        check(bins.ffmpeg_dir.is_some()),
                        check(bins.qjs.is_some()),
                        if bins.is_bundled() {
                            ""
                        } else {
                            tr!("   using tools from PATH", "   usando ferramentas do PATH")
                        },
                    ))
                    .size(11.0),
                );
                let running = self.downloads.iter().filter(|i| i.is_running()).count();
                let queued = self
                    .downloads
                    .iter()
                    .filter(|i| matches!(i.status, Status::Queued))
                    .count();
                if let Some(notice) = &self.notice {
                    ui.label(
                        theme::meta(format!("·  {notice}"))
                            .size(11.0)
                            .color(theme::accent_ink()),
                    );
                }
                if running + queued > 0 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(theme::caps(tr!(
                            format!("{running} downloading · {queued} queued"),
                            format!("{running} baixando · {queued} na fila")
                        )));
                    });
                }
            }
            Engine::Failed(message) => {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    tr!(
                        format!("Downloader unavailable: {message}"),
                        format!("Downloader indisponível: {message}")
                    ),
                );
            }
        });
    }

    fn download_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                let output_dir = self.output_dir();
                let can_download = self.bins().is_some();
                let props = preview::Props {
                    lookup: &self.lookup,
                    choice: &mut self.choice,
                    selected: &mut self.selected,
                    output_dir: &output_dir,
                    can_download,
                    audio_format: &mut self.settings.audio_format,
                    container: self.settings.container,
                };
                match preview::show(ui, props) {
                    Some(preview::Action::Download) => self.download_current(),
                    Some(preview::Action::DownloadSelected) => self.download_selected_entries(),
                    Some(preview::Action::ChangeFolder) => self.change_output_dir(),
                    None => {}
                }

                ui.add_space(12.0);
                for action in downloads::show(ui, &self.downloads) {
                    self.apply_download_action(action);
                }
            });
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        let output_dir = self.output_dir();
        let (yt_dlp_version, yt_dlp_updated, engine_ready) = match &self.engine {
            Engine::Ready {
                bins,
                yt_dlp_version,
            } => (yt_dlp_version.clone(), bins.yt_dlp_override.is_some(), true),
            _ => (None, false, false),
        };
        let portable = paths::portable_dir().is_some();
        let candidate = paths::portable_dir_candidate();
        let actions = egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                settings_ui::show(
                    ui,
                    settings_ui::Props {
                        settings: &mut self.settings,
                        output_dir: &output_dir,
                        yt_dlp_version: yt_dlp_version.as_deref(),
                        yt_dlp_updated,
                        engine_ready,
                        update: &self.update_status,
                        data_dir: &self.data_dir,
                        portable,
                        portable_candidate: candidate.as_deref(),
                    },
                )
            })
            .inner;
        for action in actions {
            self.apply_settings_action(action);
        }
    }
}

/// Starts yt-dlp for `item`, forwarding its events to the UI thread.
fn launch(bins: &Binaries, tx: &Sender<Event>, ctx: &egui::Context, item: &mut Item) {
    item.status = Status::Starting;
    let (tx, ctx, id) = (tx.clone(), ctx.clone(), item.id);
    let result = ytdlp::start_download(bins, &item.options, move |event| {
        let _ = tx.send(Event::Download { id, event });
        ctx.request_repaint();
    });
    match result {
        Ok(handle) => item.handle = Some(handle),
        Err(e) => item.apply(DownloadEvent::Failed(e)),
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::sync(ctx);
        #[cfg(debug_assertions)]
        self.dev_tick(ctx);
        #[cfg(not(debug_assertions))]
        let _ = ctx;

        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::EngineReady {
                    bins,
                    yt_dlp_version,
                } => {
                    if let Some(url) = self.pending_lookup.take() {
                        self.spawn_lookup(bins.clone(), url);
                    }
                    self.engine = Engine::Ready {
                        bins,
                        yt_dlp_version,
                    };
                    self.maybe_auto_update();
                }
                Event::EngineFailed(message) => {
                    if let Some(url) = self.pending_lookup.take() {
                        self.lookup = Lookup::Failed {
                            url,
                            error: YtDlpError::Spawn(message.clone()),
                        };
                    }
                    self.engine = Engine::Failed(message);
                }
                Event::Info {
                    generation,
                    url,
                    result,
                } => {
                    if generation == self.lookup_generation {
                        self.lookup = match result {
                            Ok(info) => Lookup::Loaded {
                                url,
                                info: Box::new(info),
                            },
                            Err(error) => Lookup::Failed { url, error },
                        };
                    }
                }
                Event::Download { id, event } => self.on_download_event(id, event),
                Event::UpdateFinished { result, auto } => {
                    if auto {
                        match &result {
                            Ok(update::Outcome::Installed(version)) => {
                                self.notice = Some(tr!(
                                    format!("yt-dlp updated to {version}"),
                                    format!("yt-dlp atualizado para {version}")
                                ));
                            }
                            Ok(update::Outcome::AlreadyLatest(_)) => {}
                            // Quietly retried on the next launch.
                            Err(e) => eprintln!("automatic yt-dlp update failed: {e}"),
                        }
                    }
                    self.update_status = match result {
                        Ok(update::Outcome::Installed(version)) => {
                            self.engine = Engine::Preparing;
                            self.prepare_engine();
                            UpdateStatus::Done(tr!(
                                format!("Updated to {version}."),
                                format!("Atualizado para {version}.")
                            ))
                        }
                        Ok(update::Outcome::AlreadyLatest(version)) => UpdateStatus::Done(tr!(
                            format!("You have the latest version ({version})."),
                            format!("Você já tem a versão mais recente ({version}).")
                        )),
                        Err(e) => UpdateStatus::Failed(e.to_string()),
                    };
                }
            }
        }
        self.pump_queue();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let edge = |margin: egui::Margin| egui::Frame::new().fill(theme::bg()).inner_margin(margin);
        egui::Panel::bottom("status")
            .frame(edge(egui::Margin::symmetric(20, 7)))
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::top("header")
            .frame(edge(egui::Margin::symmetric(20, 0)))
            .show(ui, |ui| self.header(ui));

        let page = egui::Frame::new()
            .fill(theme::bg())
            .inner_margin(egui::Margin {
                left: 20,
                right: 20,
                top: 16,
                bottom: 8,
            });
        egui::CentralPanel::default()
            .frame(page)
            .show(ui, |ui| match self.tab {
                Tab::Download => self.download_tab(ui),
                Tab::History => {
                    let actions = history_ui::show(
                        ui,
                        &self.history.entries,
                        &mut self.history_filter,
                        &mut self.confirm_clear_history,
                        history::now(),
                    );
                    for action in actions {
                        self.apply_history_action(action);
                    }
                }
                Tab::Settings => self.settings_tab(ui),
            });

        self.save_settings_if_changed();
    }

    /// Stops running downloads (and their ffmpeg processes) when the window closes.
    fn on_exit(&mut self) {
        let running: Vec<_> = self
            .downloads
            .iter()
            .filter_map(|i| i.handle.as_ref())
            .collect();
        for handle in &running {
            handle.cancel();
        }
        // Give the workers a moment to delete partial files.
        let deadline = Instant::now() + Duration::from_secs(2);
        while running.iter().any(|h| !h.is_finished()) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

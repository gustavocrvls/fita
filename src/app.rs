use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use baixavideo::engine::{
    binaries::{self, Binaries},
    paths,
    ytdlp::{self, DownloadEvent, DownloadOptions, MediaInfo, YtDlpError},
};
use eframe::egui;

use crate::{
    desktop,
    ui::{
        self,
        downloads::{self, Item},
        preview::{self, Choice, Lookup},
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
}

enum Engine {
    Preparing,
    Ready {
        bins: Binaries,
        yt_dlp_version: Option<String>,
    },
    Failed(String),
}

pub struct App {
    ctx: egui::Context,
    tx: Sender<Event>,
    events: Receiver<Event>,
    engine: Engine,

    url: String,
    focus_url: bool,
    lookup: Lookup,
    /// Bumped on every lookup so late results of an older one are ignored.
    lookup_generation: u64,
    /// A lookup requested before the engine was ready.
    pending_lookup: Option<String>,

    choice: Choice,
    output_dir: PathBuf,
    downloads: Vec<Item>,
    next_id: u64,

    #[cfg(debug_assertions)]
    dev: Option<crate::dev::Dev>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::setup_style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let (tx, events) = mpsc::channel();
        {
            let (tx, ctx) = (tx.clone(), cc.egui_ctx.clone());
            // Unpack the bundled binaries and run `yt-dlp --version` once: on
            // macOS the first run of a new yt-dlp takes ~15 s while the system
            // scans it, so do it now rather than on the user's first lookup.
            thread::spawn(move || {
                let event = match binaries::prepare(&paths::cache_dir()) {
                    Ok(bins) => Event::EngineReady {
                        yt_dlp_version: ytdlp::version(&bins).ok(),
                        bins,
                    },
                    Err(e) => Event::EngineFailed(e.to_string()),
                };
                let _ = tx.send(event);
                ctx.request_repaint();
            });
        }

        Self {
            ctx: cc.egui_ctx.clone(),
            tx,
            events,
            engine: Engine::Preparing,
            url: String::new(),
            focus_url: true,
            lookup: Lookup::Idle,
            lookup_generation: 0,
            pending_lookup: None,
            choice: Choice::Best,
            output_dir: desktop::default_download_dir(),
            downloads: Vec::new(),
            next_id: 1,
            #[cfg(debug_assertions)]
            dev: crate::dev::Dev::from_env(),
        }
    }

    fn bins(&self) -> Option<&Binaries> {
        match &self.engine {
            Engine::Ready { bins, .. } => Some(bins),
            _ => None,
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
        self.choice = Choice::Best;
        match self.bins().cloned() {
            Some(bins) => self.spawn_lookup(bins, url),
            None => self.pending_lookup = Some(url),
        }
    }

    fn spawn_lookup(&self, bins: Binaries, url: String) {
        let (tx, ctx, generation) = (self.tx.clone(), self.ctx.clone(), self.lookup_generation);
        thread::spawn(move || {
            let result = ytdlp::fetch_info(&bins, &url);
            let _ = tx.send(Event::Info {
                generation,
                url,
                result,
            });
            ctx.request_repaint();
        });
    }

    // ---- downloads -----------------------------------------------------

    fn start_download(&mut self) {
        let Lookup::Loaded { url, info } = &self.lookup else {
            return;
        };
        let options = DownloadOptions {
            url: info.webpage_url.clone().unwrap_or_else(|| url.clone()),
            output_dir: self.output_dir.clone(),
            preset: self.choice.to_preset(info),
            filename_template: ytdlp::DEFAULT_TEMPLATE.into(),
        };
        let title = info.title.clone().unwrap_or_else(|| options.url.clone());
        let mut item = Item::new(self.next_id, title, options);
        self.next_id += 1;
        self.launch(&mut item);
        self.downloads.insert(0, item);
    }

    fn launch(&self, item: &mut Item) {
        let Some(bins) = self.bins() else {
            item.apply(DownloadEvent::Failed(YtDlpError::Spawn(
                "the downloader isn't ready".into(),
            )));
            return;
        };
        let (tx, ctx, id) = (self.tx.clone(), self.ctx.clone(), item.id);
        let result = ytdlp::start_download(bins, &item.options, move |event| {
            let _ = tx.send(Event::Download { id, event });
            ctx.request_repaint();
        });
        match result {
            Ok(handle) => item.handle = Some(handle),
            Err(e) => item.apply(DownloadEvent::Failed(e)),
        }
    }

    fn apply_download_action(&mut self, action: downloads::Action) {
        use downloads::Action;
        match action {
            Action::Cancel(id) => {
                if let Some(handle) = self
                    .downloads
                    .iter()
                    .find(|i| i.id == id)
                    .and_then(|i| i.handle.as_ref())
                {
                    handle.cancel();
                }
            }
            Action::Retry(id) => {
                if let Some(pos) = self.downloads.iter().position(|i| i.id == id) {
                    let mut item = self.downloads.remove(pos);
                    item.reset();
                    self.launch(&mut item);
                    self.downloads.insert(pos, item);
                }
            }
            Action::Remove(id) => self.downloads.retain(|i| i.id != id || i.is_active()),
            Action::ClearFinished => self.downloads.retain(Item::is_active),
            Action::Open(path) => desktop::open_file(&path),
            Action::Reveal(path) => desktop::reveal_in_folder(&path),
        }
    }

    /// Debug builds: drive the UI from `BAIXAVIDEO_DEV_*` variables (see `dev.rs`).
    #[cfg(debug_assertions)]
    fn dev_tick(&mut self, ctx: &egui::Context) {
        let Some(mut dev) = self.dev.take() else {
            return;
        };
        if let Some(dir) = dev.output_dir.take() {
            self.output_dir = dir;
        }
        if let Some(url) = dev.url.take() {
            self.url = url;
            self.start_lookup();
        }
        if dev.download && matches!(self.lookup, Lookup::Loaded { .. }) && self.bins().is_some() {
            dev.download = false;
            self.start_download();
        }
        dev.tick(ctx);
        self.dev = Some(dev);
    }

    // ---- drawing -------------------------------------------------------

    fn url_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let button_width = 96.0;
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.url)
                    .hint_text("Paste a video link…")
                    .font(egui::TextStyle::Body)
                    .margin(egui::vec2(8.0, 6.0))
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
                    egui::Button::new("Look up").min_size(egui::vec2(button_width, 30.0)),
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
                ui.spinner();
                ui.label("Preparing the downloader… (the first launch can take up to a minute)");
            }
            Engine::Ready {
                bins,
                yt_dlp_version,
            } => {
                let check = |found: bool| if found { "✔" } else { "✘" };
                ui.weak(format!(
                    "yt-dlp {} · ffmpeg {} · QuickJS {}{}",
                    yt_dlp_version.as_deref().unwrap_or("?"),
                    check(bins.ffmpeg_dir.is_some()),
                    check(bins.qjs.is_some()),
                    if bins.is_bundled() {
                        ""
                    } else {
                        " · using tools from PATH"
                    },
                ));
            }
            Engine::Failed(message) => {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("Downloader unavailable: {message}"),
                );
            }
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
                Event::Download { id, event } => {
                    if let Some(item) = self.downloads.iter_mut().find(|i| i.id == id) {
                        item.apply(event);
                    }
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(2.0);
            self.status_bar(ui);
            ui.add_space(2.0);
        });

        egui::Panel::top("header").show(ui, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.heading("baixavideo");
                ui.weak("video downloader");
            });
            self.url_bar(ui);
            ui.add_space(8.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    let can_download = self.bins().is_some();
                    match preview::show(
                        ui,
                        &self.lookup,
                        &mut self.choice,
                        &self.output_dir,
                        can_download,
                    ) {
                        Some(preview::Action::Download) => self.start_download(),
                        Some(preview::Action::ChangeFolder) => {
                            if let Some(dir) = desktop::pick_folder(&self.output_dir) {
                                self.output_dir = dir;
                            }
                        }
                        None => {}
                    }

                    ui.add_space(12.0);
                    for action in downloads::show(ui, &self.downloads) {
                        self.apply_download_action(action);
                    }
                });
        });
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

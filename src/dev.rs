//! Debug-build helpers for checking the UI without clicking around:
//! auto-fill a URL, start the download, and save screenshots at given times.
//!
//! ```sh
//! BAIXAVIDEO_DEV_URL='https://www.youtube.com/watch?v=jNQXAC9IVRw' \
//! BAIXAVIDEO_DEV_DOWNLOAD=1 BAIXAVIDEO_DEV_OUTPUT_DIR=/tmp/out \
//! BAIXAVIDEO_DEV_SHOTS='idle@1,loaded@10,done@20' \
//! BAIXAVIDEO_DEV_SHOTS_DIR=/tmp/shots \
//! cargo run
//! ```
//! The app closes itself after the last screenshot.

use std::{
    env,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use eframe::egui;

pub struct Dev {
    pub url: Option<String>,
    pub download: bool,
    pub output_dir: Option<PathBuf>,
    pub tab: Option<crate::app::Tab>,
    shots: Vec<(Duration, String)>,
    dir: PathBuf,
    start: Instant,
    saved: Arc<AtomicUsize>,
    requested: usize,
}

impl Dev {
    pub fn from_env() -> Option<Self> {
        let url = env::var("BAIXAVIDEO_DEV_URL").ok();
        let shots: Vec<(Duration, String)> = env::var("BAIXAVIDEO_DEV_SHOTS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|spec| {
                let (name, secs) = spec.trim().split_once('@')?;
                Some((
                    Duration::from_secs_f64(secs.parse().ok()?),
                    name.to_string(),
                ))
            })
            .collect();
        if url.is_none() && shots.is_empty() && env::var_os("BAIXAVIDEO_DEV_TAB").is_none() {
            return None;
        }
        Some(Self {
            url,
            download: env::var("BAIXAVIDEO_DEV_DOWNLOAD").as_deref() == Ok("1"),
            output_dir: env::var_os("BAIXAVIDEO_DEV_OUTPUT_DIR").map(PathBuf::from),
            tab: match env::var("BAIXAVIDEO_DEV_TAB").as_deref() {
                Ok("history") => Some(crate::app::Tab::History),
                Ok("settings") => Some(crate::app::Tab::Settings),
                _ => None,
            },
            shots,
            dir: env::var_os("BAIXAVIDEO_DEV_SHOTS_DIR").map_or_else(env::temp_dir, PathBuf::from),
            start: Instant::now(),
            saved: Arc::new(AtomicUsize::new(0)),
            requested: 0,
        })
    }

    /// Requests due screenshots; closes the app once all are saved.
    pub fn tick(&mut self, ctx: &egui::Context) {
        if let Some((at, name)) = self.shots.get(self.requested) {
            if self.start.elapsed() >= *at {
                let path = self.dir.join(format!("{name}.png"));
                let (saved, ctx2) = (Arc::clone(&self.saved), ctx.clone());
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |image| {
                        let [w, h] = image.resolution();
                        let result = image::save_buffer(
                            &path,
                            image.as_raw(),
                            w as u32,
                            h as u32,
                            image::ExtendedColorType::Rgba8,
                        );
                        eprintln!("[dev] screenshot {}: {result:?}", path.display());
                        saved.fetch_add(1, Ordering::SeqCst);
                        ctx2.request_repaint();
                    }),
                ));
                self.requested += 1;
            }
        }
        if !self.shots.is_empty() && self.saved.load(Ordering::SeqCst) == self.shots.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

/// `BAIXAVIDEO_DEV_WINDOW=WIDTHxHEIGHT`, in points.
pub fn window_size() -> Option<[f32; 2]> {
    let value = env::var("BAIXAVIDEO_DEV_WINDOW").ok()?;
    let (w, h) = value.split_once('x')?;
    Some([w.trim().parse().ok()?, h.trim().parse().ok()?])
}

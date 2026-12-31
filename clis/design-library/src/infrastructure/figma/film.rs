//! A visit of the container's browser as a video: its own pictures, since nothing outside the container may reach it.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use wf_login::Screen;

const FRAME_GAP: Duration = Duration::from_millis(200);

pub(super) struct Film {
    encoder: Child,
    camera: JoinHandle<()>,
    stop: Arc<AtomicBool>,
    path: PathBuf,
}

impl Film {
    /// Films `screen` into `path` (`.mp4`) until it is ended.
    pub(super) fn of(screen: Arc<dyn Screen>, path: &Path, (width, height): (i64, i64)) -> Result<Film, String> {
        let mut encoder = cdp::record::encoder(path, width, height)?;
        let mut frames = encoder.stdin.take().ok_or("ffmpeg has no stdin")?;
        let stop = Arc::new(AtomicBool::new(false));
        let ended = stop.clone();
        let camera = std::thread::spawn(move || {
            while !ended.load(Ordering::Relaxed) {
                // A page that is just opening gives no picture; the last one stands until the next.
                if screen.frame().is_ok_and(|shot| frames.write_all(&shot.jpeg).is_err()) {
                    break;
                }
                waits::pace("the film's frame rate", FRAME_GAP);
            }
        });
        Ok(Film { encoder, camera, stop, path: path.to_path_buf() })
    }

    /// Ends it, once the video is written.
    pub(super) fn end(mut self) -> Result<(), String> {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.camera.join();
        let status = self.encoder.wait().map_err(|e| e.to_string())?;
        let log = self.path.with_extension("ffmpeg.log");
        if status.success() {
            let _ = std::fs::remove_file(log);
            return Ok(());
        }
        Err(format!("ffmpeg {status}: {}", std::fs::read_to_string(log).unwrap_or_default().trim()))
    }
}

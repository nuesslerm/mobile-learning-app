//! A screen a person finishes a login on, whatever shows it: the `Screen` port (a picture of the page, a tap or a key back)
//! and the feed every viewer of one screen shares.
use serde_json::Value;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// What a screen answers while there is no browser to show: the viewer waits for one.
pub const NO_BROWSER: &str = "no browser";
/// How long the capture loop keeps going after the last viewer request, and how it paces itself: fast while a person is
/// acting or the page is changing, slow while it holds still.
const IDLE_AFTER: Duration = Duration::from_secs(20);
const FAST_PAUSE: Duration = Duration::from_millis(60);
const STILL_PAUSE: Duration = Duration::from_millis(400);
const ACTIVE_FOR: Duration = Duration::from_secs(2);
const STILL_AFTER: u32 = 4;
const MAX_TYPED: usize = 256;

/// One frame of the page and whether a text field has the focus (the viewer raises the phone keyboard for it).
pub struct Frame {
    pub jpeg: Vec<u8>,
    pub editable: bool,
}

/// What a person did in the viewer, at CSS pixels of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Tap { x: f64, y: f64 },
    Scroll { x: f64, y: f64, dy: f64 },
    Text(String),
    Key(String),
}

impl Input {
    /// `tap {x,y}`, `scroll {x,y,dy}`, `text {text}` or `key {key}`, as the viewer page sends them.
    pub fn parse(event: &Value) -> Result<Input, String> {
        let number = |key: &str| event[key].as_f64().filter(|n| n.is_finite()).ok_or_else(|| format!("missing {key}"));
        let word = |key: &str| event[key].as_str().ok_or_else(|| format!("missing {key}"));
        match event["type"].as_str() {
            Some("tap") => Ok(Input::Tap { x: number("x")?, y: number("y")? }),
            Some("scroll") => Ok(Input::Scroll { x: number("x")?, y: number("y")?, dy: number("dy")? }),
            Some("text") => Ok(Input::Text(word("text")?.chars().take(MAX_TYPED).collect())),
            Some("key") => Ok(Input::Key(word("key")?.to_string())),
            _ => Err("unknown input type".to_string()),
        }
    }
}

pub trait Screen: Send + Sync {
    fn frame(&self) -> Result<Frame, String>;
    fn input(&self, input: &Input) -> Result<(), String>;
}

struct State {
    seq: u64,
    frame: Option<Arc<Frame>>,
    error: Option<String>,
    wanted_at: Instant,
    active_until: Instant,
    started: bool,
}

/// The latest frame of the page, taken by one thread for every viewer and numbered: a viewer asks for the frame after the one
/// it has and waits until the page changed, so a page that holds still costs no traffic and no screenshot per viewer.
pub struct Feed {
    screen: Arc<dyn Screen>,
    state: Mutex<State>,
    changed: Condvar,
}

impl Feed {
    pub fn new(screen: Arc<dyn Screen>) -> Feed {
        let now = Instant::now();
        Feed { screen, state: Mutex::new(State { seq: 0, frame: None, error: None, wanted_at: now, active_until: now, started: false }), changed: Condvar::new() }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn input(&self, input: &Input) -> Result<(), String> {
        let outcome = self.screen.input(input);
        self.state().active_until = Instant::now() + ACTIVE_FOR;
        outcome
    }

    /// The capture loop: it runs while a viewer has asked for a frame lately, stores a frame only when the page changed, and
    /// records the error (no browser, a dead connection) so a waiting viewer hears of it.
    fn capture(&self) {
        let mut previous: Vec<u8> = Vec::new();
        let mut still = 0;
        loop {
            let (idle, active) = {
                let state = self.state();
                (state.wanted_at.elapsed() > IDLE_AFTER, Instant::now() < state.active_until)
            };
            if idle {
                waits::pace("the idle feed", Duration::from_millis(250));
                continue;
            }
            let shot = self.screen.frame();
            let mut state = self.state();
            match shot {
                Ok(frame) => {
                    let recovered = state.error.take().is_some();
                    if frame.jpeg != previous || state.frame.is_none() {
                        previous = frame.jpeg.clone();
                        state.seq += 1;
                        state.frame = Some(Arc::new(frame));
                        still = 0;
                        self.changed.notify_all();
                    } else {
                        still += 1;
                        if recovered {
                            self.changed.notify_all();
                        }
                    }
                }
                Err(e) => {
                    state.error = Some(e);
                    self.changed.notify_all();
                }
            }
            let failed = state.error.is_some();
            drop(state);
            waits::pace("the next feed frame", if failed { Duration::from_millis(500) } else if active || still < STILL_AFTER { FAST_PAUSE } else { STILL_PAUSE });
        }
    }

    /// The page as it looks, once it differs from frame number `after` (any frame when `None`); `Ok(None)` when it still
    /// looks the same after `wait`. The number goes back with the frame.
    pub fn frame_after(self: &Arc<Self>, after: Option<u64>, wait: Duration) -> Result<Option<(u64, Arc<Frame>)>, String> {
        let deadline = Instant::now() + wait;
        let mut state = self.state();
        state.wanted_at = Instant::now();
        if !state.started {
            state.started = true;
            let feed = Arc::clone(self);
            std::thread::spawn(move || feed.capture());
        }
        loop {
            if let Some(e) = &state.error {
                return Err(e.clone());
            }
            if let Some(frame) = &state.frame {
                if after.is_none_or(|a| state.seq > a) {
                    return Ok(Some((state.seq, Arc::clone(frame))));
                }
            }
            let Some(left) = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else { return Ok(None) };
            state = self.changed.wait_timeout(state, left).unwrap_or_else(|e| e.into_inner()).0;
            state.wanted_at = Instant::now();
        }
    }
}

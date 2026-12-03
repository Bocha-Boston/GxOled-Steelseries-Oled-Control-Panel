//! Frame sources drawn by GxOled itself on a thread of their own: the System Monitor and the Calculator (v0.8.0),
//! the Volume widget (v0.9.0). They hand over whole 128 × 64 frames exactly like the Go helper and the webcam
//! (`sources::Feed`), so the main loop treats every widget the same way.
#![cfg(target_os = "windows")]

use crate::widgets::{CalculatorSettings, MonitorSettings};
use gxoled_draw::calc::{Calculator, Key};
use gxoled_lib::Bitmap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::Receiver,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// The calculator's state lives as long as GxOled runs: stopping and starting the widget keeps the last result.
pub static CALCULATOR: Mutex<Option<Calculator>> = Mutex::new(None);

/// Press a key of the calculator (keypad, typing, numeric keypad).
pub fn calc_press(key: Key) {
    let mut guard = CALCULATOR.lock().unwrap_or_else(|e| e.into_inner());
    guard.get_or_insert_with(Calculator::new).press(key);
}

/// The calculator key of a keypad / typed character (`gxoled_ui::ids::CALC_KEYS`, plus `)`).
pub fn calc_key_of(c: char) -> Option<Key> {
    Some(match c {
        'C' => Key::Clear,
        'E' => Key::ClearEntry,
        '<' => Key::Backspace,
        'p' => Key::Paren,
        _ => return Key::from_char(c),
    })
}

pub struct Runner {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub frames: Receiver<Arc<Bitmap>>,
    pub live: gxoled_draw::LiveFrame,
    _capture: Option<crate::calc_input::Capture>,
}

impl Runner {
    /// Call `produce` every `every` and send its frame; the first frame comes at once.
    fn spawn(name: &str, every: Duration, produce: impl FnMut() -> Bitmap + Send + 'static) -> anyhow::Result<Runner> {
        Self::spawn_with(name, every, move || produce)
    }

    /// Like [`Runner::spawn`], but the producer is made by `make` on the new thread, so it may hold objects that
    /// must stay on one thread (COM).
    fn spawn_with<F: FnMut() -> Bitmap + 'static>(
        name: &str,
        every: Duration,
        make: impl FnOnce() -> F + Send + 'static,
    ) -> anyhow::Result<Runner> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, frames, live) = crate::sources::frame_channel();
        let flag = stop.clone();
        let thread = thread::Builder::new().name(name.to_owned()).spawn(move || {
            let mut produce = make();
            while !flag.load(Ordering::Relaxed) {
                if tx.send(Arc::new(produce())).is_err() && flag.load(Ordering::Relaxed) {
                    break;
                }
                // Sleep in short steps so a stop is quick.
                let mut slept = Duration::ZERO;
                while slept < every && !flag.load(Ordering::Relaxed) {
                    let step = (every - slept).min(Duration::from_millis(50));
                    thread::sleep(step);
                    slept += step;
                }
            }
        })?;
        Ok(Runner {
            stop,
            thread: Some(thread),
            frames,
            live,
            _capture: None,
        })
    }

    pub fn monitor(settings: MonitorSettings) -> anyhow::Result<Runner> {
        let style = settings.style.to_draw();
        let mut monitor = crate::hwmon::Monitor::new(settings);
        Self::spawn("gxoled-monitor", Duration::from_secs(1), move || {
            gxoled_draw::monitor::render(style, &monitor.sample())
        })
    }

    pub fn calculator(settings: CalculatorSettings, turkish: bool) -> anyhow::Result<Runner> {
        let mut runner = Self::spawn("gxoled-calculator", Duration::from_millis(60), move || {
            let guard = CALCULATOR.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .as_ref()
                .map_or_else(|| Calculator::new().render(turkish), |c| c.render(turkish))
        })?;
        if settings.capture_numpad {
            // The numeric keypad belongs to the calculator only while it runs (released on Drop).
            runner._capture = crate::calc_input::Capture::start();
        }
        Ok(runner)
    }

    pub fn volume(turkish: bool) -> anyhow::Result<Runner> {
        use crate::audio::Output;
        use gxoled_draw::volume::{Meter, VolumeView, render};
        Self::spawn_with("gxoled-volume", Duration::from_millis(40), move || {
            crate::audio::init_thread();
            let mut output: Option<Output> = None;
            let mut meter = Meter::new();
            let mut last = Instant::now();
            let mut next_check = last;
            move || {
                let now = Instant::now();
                // Once a second: open the output again if it was lost or Windows switched to another device.
                if now >= next_check {
                    next_check = now + Duration::from_secs(1);
                    if output.as_ref().is_none_or(Output::changed) {
                        output = Output::open().ok();
                    }
                }
                let reading = output.as_ref().and_then(|o| o.read().ok());
                if reading.is_none() {
                    output = None;
                }
                let dt = now.duration_since(last).as_secs_f32();
                last = now;
                let view = match reading {
                    Some(r) => {
                        meter.update(&r.peaks, dt);
                        VolumeView { level: Some(r.level), muted: r.muted, channels: meter.channels() }
                    }
                    None => VolumeView::default(),
                };
                render(&view, turkish)
            }
        })
    }

    pub fn is_alive(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    pub fn diagnostic(&self) -> Option<String> {
        None
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Drain so a producer blocked on a full channel can see the flag.
        while self.frames.try_recv().is_ok() {}
        if let Some(t) = self.thread.take() {
            // The main loop drops the runner: wait a little for the thread, never for a sensor call that hangs (a
            // driver in NVML or PDH, a slow web server). A thread left behind ends after that call, on the flag.
            let until = std::time::Instant::now() + Duration::from_millis(500);
            while !t.is_finished() && std::time::Instant::now() < until {
                thread::sleep(Duration::from_millis(5));
            }
            if t.is_finished() {
                let _ = t.join();
            }
        }
    }
}

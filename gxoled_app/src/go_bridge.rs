//! The Go code is an internal renderer and never opens the SteelSeries HID device.
//! The child is launched only while one of its sources is selected (a SteelClock animation, the audio
//! visualizer, the screen mirror) and is killed on Drop.
//!
//! IPC: the child writes successive 1024-byte frames, 128 × 64 pixels, row-major, MSB first (bit 7 of byte 0 is
//! the top-left pixel). This is the helper's own format, not the base station's HID report; `gxoled_draw` turns
//! the `Bitmap` into device packets.
#![cfg(target_os = "windows")]

use anyhow::{Context, Result};
use gxoled_lib::Bitmap;
use std::{io::{Read, Write}, process::{Child, Command, Stdio}, sync::{Arc, Mutex, mpsc::{self, Receiver}}, thread::{self, JoinHandle}, path::PathBuf};
use std::os::windows::process::CommandExt;

const RENDERER: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../go_animations/gxoled-animations.exe"));
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Runner {
    child: Child,
    reader: Option<JoinHandle<()>>,
    /// Drains the helper's diagnostics (a full pipe would block it) and keeps the first line.
    diagnostics: Option<JoinHandle<()>>,
    first_diagnostic: Arc<Mutex<String>>,
    pub frames: Receiver<Arc<Bitmap>>,
    /// The newest frame, for the render thread (`DrawLayer::Live`).
    pub live: gxoled_draw::LiveFrame,
}
fn executable() -> Result<PathBuf> {
    // One extraction at a time (tests start helpers in parallel; a second writer must not delete the copy a first
    // one is running).
    static EXTRACT: Mutex<()> = Mutex::new(());
    let _guard = EXTRACT.lock().unwrap_or_else(|e| e.into_inner());
    let base = directories::BaseDirs::new().context("GxOled settings directory unavailable")?;
    let folder = base.cache_dir().join("GxOled").join("renderer");
    std::fs::create_dir_all(&folder)?;
    let dest = folder.join("gxoled-animations.exe");
    let outdated = std::fs::read(&dest).map(|old| old.as_slice() != RENDERER).unwrap_or(true);
    if outdated {
        // A selected renderer is always stopped before another one is launched.
        let temporary = folder.join("gxoled-animations.new");
        std::fs::write(&temporary, RENDERER)?;
        if dest.exists() { std::fs::remove_file(&dest)?; }
        std::fs::rename(&temporary, &dest)?;
    }
    Ok(dest)
}
/// Where the helper gets its profile from.
enum ProfileArg<'a> {
    /// `--profile-file` (the user's edited copy), or the profile built into the helper when there is none.
    File(Option<PathBuf>),
    /// `--profile-stdin`: JSON written to the child's standard input (built by GxOled, e.g. the screen mirror).
    Json(&'a str),
}

/// Pixel `idx` (row-major) of a 1024-byte MSB-first frame.
/// A line of the helper's standard error that can say why it stopped: not empty and not one of the widgets'
/// warnings, which the helper prefixes with "log: ".
fn is_reason(line: &str) -> bool {
    !line.is_empty() && !line.starts_with("log: ")
}

pub fn frame_pixel(frame: &[u8], idx: usize) -> bool {
    frame[idx / 8] & (0x80 >> (idx % 8)) != 0
}

/// Decode one 1024-byte helper frame.
pub fn decode_frame(frame: &[u8; 1024]) -> Bitmap {
    let mut bitmap = Bitmap::new(128, 64, false);
    for idx in 0..8192usize {
        bitmap.data.set(idx, frame_pixel(frame, idx));
    }
    bitmap
}

impl Runner {
    /// Run a built-in name with a profile GxOled built (`--profile-stdin`).
    pub fn start_with_profile(animation: &str, profile_json: &str) -> Result<Self> {
        Self::launch(animation, ProfileArg::Json(profile_json), &[])
    }

    /// Run a built-in (`animation`, with the user's edited copy of its profile if there is one) or a profile file
    /// of the user's (`filename` in `profiles/custom`, run as "custom": any first widget the helper allows).
    pub fn start(animation: &str, filename: Option<&str>) -> Result<Self> {
        Self::start_with_args(animation, filename, &[])
    }

    /// The audio visualizer, listening to `output` (`auto`, `default` or an endpoint ID; see the helper's
    /// `--audio-output`).
    pub fn start_visualizer(output: &str) -> Result<Self> {
        // One argument (`--flag=value`), so an ID can never be read as a flag of its own.
        Self::start_with_args("visualizer", None, &[format!("--audio-output={output}")])
    }

    fn start_with_args(animation: &str, filename: Option<&str>, extra: &[String]) -> Result<Self> {
        let profiles = directories::BaseDirs::new().map(|base| base.config_dir().join("GxOled").join("profiles"));
        // Never let filenames supplied by a profile file escape its dedicated folder.
        let custom = filename
            .filter(|s| {
                !s.is_empty()
                    && s.ends_with(".json")
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
                    && !s.contains("..")
            })
            .and_then(|name| profiles.as_ref().map(|p| p.join("custom").join(name)))
            .filter(|path| path.is_file());
        match custom {
            Some(path) => Self::launch("custom", ProfileArg::File(Some(path)), extra),
            // A custom profile that is gone falls back to the built-in it was made from.
            None if animation == "custom" => anyhow::bail!("the profile file is missing"),
            None => {
                let edited = profiles.map(|p| p.join(format!("{animation}.json"))).filter(|path| path.is_file());
                Self::launch(animation, ProfileArg::File(edited), extra)
            }
        }
    }

    fn launch(animation: &str, profile: ProfileArg, extra: &[String]) -> Result<Self> {
        let mut command = Command::new(executable()?);
        command.args(["--animation", animation]);
        command.args(extra);
        let stdin = match &profile {
            ProfileArg::File(Some(path)) => {
                command.arg("--profile-file").arg(path);
                Stdio::null()
            }
            ProfileArg::File(None) => Stdio::null(),
            ProfileArg::Json(_) => {
                command.arg("--profile-stdin");
                Stdio::piped()
            }
        };
        let mut child = command
            .stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn().with_context(||format!("Couldn't start Go animation '{animation}'"))?;
        if let ProfileArg::Json(json) = profile {
            // At most 64 KiB; written from a short-lived thread so a child that stops early can never block us.
            if let Some(mut input) = child.stdin.take() {
                let json = json.as_bytes().to_vec();
                thread::spawn(move || {
                    let _ = input.write_all(&json);
                    // Dropping `input` closes the pipe: the helper sees the end of its profile.
                });
            }
        }
        let mut stdout = child.stdout.take().context("renderer stdout unavailable")?;
        let first_diagnostic = Arc::new(Mutex::new(String::new()));
        let diagnostics = child.stderr.take().map(|mut stderr| {
            let first = first_diagnostic.clone();
            thread::spawn(move || {
                let mut buf = [0u8; 512];
                // Read until the helper is gone; only the first non-empty line is kept ("panic: ..." or the
                // error of a rejected profile), the rest of a Go stack trace is of no use to the user. Warnings
                // the widgets log on the way ("log: [GPU] ...") are not the reason it stopped and are passed over.
                while let Ok(n) = stderr.read(&mut buf) {
                    if n == 0 { break; }
                    if let Ok(mut line) = first.lock() {
                        if line.is_empty() {
                            let text = String::from_utf8_lossy(&buf[..n]);
                            if let Some(found) = text.lines().map(str::trim).find(|l| is_reason(l)) {
                                *line = found.chars().take(240).collect();
                            }
                        }
                    }
                }
            })
        });
        let (sender, frames, live) = crate::sources::frame_channel();
        let reader=thread::spawn(move || {
            let mut buf=[0u8;1024];
            while stdout.read_exact(&mut buf).is_ok() {
                // The original SteelClock ImageToBytes uses MSB-first packed rows. A full channel drops the frame:
                // the newest picture matters, a slow consumer never makes the helper wait.
                match sender.send(Arc::new(decode_frame(&buf))) {
                    Ok(()) | Err(mpsc::TrySendError::Full(_)) => {},
                    Err(mpsc::TrySendError::Disconnected(_)) => break,
                }
            }
        });
        Ok(Self { child, reader:Some(reader), diagnostics, first_diagnostic, frames, live })
    }

    /// `false` once the helper has exited by itself: a profile it rejects or cannot handle, a crash, or a virus
    /// scanner that killed it. Nothing then produces frames any more, so the caller has to react.
    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// The first line the helper wrote to its error output, if any (why it stopped).
    pub fn diagnostic(&self) -> Option<String> {
        self.first_diagnostic.lock().ok().map(|line| line.clone()).filter(|line| !line.is_empty())
    }
}
impl Drop for Runner {
    fn drop(&mut self) {
        let _=self.child.kill();
        let _=self.child.wait();
        if let Some(handle)=self.reader.take() { let _=handle.join(); }
        if let Some(handle)=self.diagnostics.take() { let _=handle.join(); }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn widget_warnings_are_not_the_reason() {
        let stderr = "log: [GPU] Failed to initialize reader: no PDH\nlog: [WCA] COM initialized\nwidget 2: type \"weather\" is not allowed\n";
        let found = stderr.lines().map(str::trim).find(|l| super::is_reason(l));
        assert_eq!(found, Some("widget 2: type \"weather\" is not allowed"));
        assert!(super::is_reason("panic: runtime error"));
        assert!(!super::is_reason(""));
    }

    use super::{decode_frame, executable};
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    #[test]
    fn frames_are_msb_first_and_row_major() {
        let mut frame = [0u8; 1024];
        frame[0] = 0x80; // (0, 0)
        frame[1] = 0x40; // (9, 0)
        frame[16] = 0x01; // (7, 1)
        frame[1023] = 0x01; // (127, 63)
        let b = decode_frame(&frame);
        assert_eq!((b.w, b.h), (128, 64));
        let lit: Vec<usize> = (0..8192).filter(|i| b.data[*i]).collect();
        assert_eq!(lit, vec![0, 9, 128 + 7, 8191]);
    }

    /// Run the embedded helper (the one in this very build) with `args`, feed it `input`, and give up after 60 s
    /// (a hang must fail the test, not stall CI). Returns (success, stdout, stderr).
    fn run_helper(args: &[&str], input: Option<&str>) -> (bool, Vec<u8>, String) {
        let exe = executable().expect("helper extracted");
        let mut child = Command::new(&exe)
            .args(args)
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("helper runs");
        if let Some(text) = input {
            child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        }
        let mut stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let out = std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = stdout.read_to_end(&mut v);
            v
        });
        let err = std::thread::spawn(move || {
            let mut v = String::new();
            let _ = stderr.read_to_string(&mut v);
            v
        });
        let deadline = Instant::now() + Duration::from_secs(60);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the helper {args:?} did not finish within 60 s");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        (status.success(), out.join().unwrap(), err.join().unwrap())
    }

    #[test]
    fn the_embedded_helper_draws_hacker_code() {
        let (ok, out, err) = run_helper(&["--animation", "hacker", "--frames", "3"], None);
        assert!(ok, "{err}");
        assert_eq!(out.len(), 3 * 1024, "three 1024-byte frames");
    }

    #[test]
    fn the_embedded_helper_refuses_an_animation_profile_that_captures_the_screen() {
        let profile = r#"{"refresh_rate_ms":33,"display":{"width":128,"height":64},"widgets":[
            {"type":"matrix","position":{"x":0,"y":0,"w":128,"h":64}},
            {"type":"screen_mirror","position":{"x":0,"y":0,"w":128,"h":64}}]}"#;
        let (ok, out, err) = run_helper(&["--animation", "matrix", "--profile-stdin", "--frames", "1"], Some(profile));
        assert!(!ok);
        assert!(out.is_empty(), "no frame of a refused profile");
        assert!(err.contains("not allowed"), "{err}");
    }

    #[test]
    fn the_embedded_helper_runs_the_visualizer_with_or_without_a_sound_device() {
        // Without an audio output (a CI machine) the SteelClock widget draws "NO AUDIO" instead of failing.
        let (ok, out, err) = run_helper(&["--animation", "visualizer", "--frames", "3"], None);
        assert!(ok, "{err}");
        assert_eq!(out.len(), 3 * 1024);
        // Every kind of output choice (v1.1.0); an ID that is not connected falls back to the default output.
        for output in ["--audio-output=auto", "--audio-output=default", "--audio-output={0.0.0.00000000}.{00000000-0000-0000-0000-000000000000}"] {
            let (ok, out, err) = run_helper(&["--animation", "visualizer", output, "--frames", "2"], None);
            assert!(ok, "{output}: {err}");
            assert_eq!(out.len(), 2 * 1024, "{output}");
        }
    }
}

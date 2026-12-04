// This is a wrapper around `gxoled_lib` that has high-level draw functions and additional events.
// Heavily specialised for the GxOled CLI and desktop app, and is therefore not recommended for general use.

pub mod battery;
pub mod calc;
mod casio;
pub mod designs;
pub mod faces;
mod faces_data;
pub mod gfx;
pub mod media;
pub mod monitor;
pub mod volume;

use anyhow::{Context, bail};
use chrono::{Local, Timelike};
use gxoled_lib::{Bitmap, Device, DeviceEvent, bitmap::BitVec};
use image::{AnimationDecoder, ImageDecoder, ImageFormat, ImageReader, codecs::gif::GifDecoder};
use parking_lot::{Mutex, MutexGuard};
use rusttype::{Font, Scale, point};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    io::BufReader,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

pub struct TextRenderer {
    font: Font<'static>,
    size: f32,
}

/// Plain stand-in for a Turkish letter. The bundled PixelOperator font has ç ö ü ı but not ş Ş ğ Ğ İ, which
/// would otherwise be drawn as an empty box in a media title such as "Şarkı". It is only used where the font
/// really has no glyph, so a custom font that has these letters keeps them.
fn plain_letter(c: char) -> Option<char> {
    match c {
        'ş' => Some('s'),
        'Ş' => Some('S'),
        'ğ' => Some('g'),
        'Ğ' => Some('G'),
        'İ' => Some('I'),
        _ => None,
    }
}
impl TextRenderer {
    pub fn load_from_file(path: &PathBuf, size: f32) -> anyhow::Result<Self> {
        const MAX_CUSTOM_FONT_BYTES: u64 = 32 * 1024 * 1024;

        if !size.is_finite() || !(1.0..=64.0).contains(&size) {
            bail!("Custom font size must be finite and between 1 and 64 pixels");
        }
        let metadata = std::fs::metadata(path)?;
        if metadata.len() > MAX_CUSTOM_FONT_BYTES {
            bail!("Custom font file exceeds the 32 MiB safety limit");
        }
        let data = std::fs::read(path)?;
        // Recheck the bytes actually read in case the file changed after metadata lookup.
        if data.len() as u64 > MAX_CUSTOM_FONT_BYTES {
            bail!("Custom font file exceeds the 32 MiB safety limit");
        }
        let Some(font) = Font::try_from_vec(data) else {
            bail!("Failed to load font");
        };
        Ok(Self { font, size })
    }
    pub fn new_pixel_operator() -> Self {
        Self {
            font: Font::try_from_bytes(include_bytes!("../fonts/PixelOperator.ttf")).unwrap(),
            size: 16.0,
        }
    }
    pub fn line_height(&self) -> usize {
        self.line_height_at_size(self.size)
    }
    pub fn line_height_at_size(&self, size: f32) -> usize {
        let v_metrics = self.font.v_metrics(Scale::uniform(size));
        (v_metrics.ascent - v_metrics.descent).ceil() as usize
    }
    pub fn size(&self) -> f32 {
        self.size
    }
    pub fn render_lines(&self, text: &str) -> Vec<Bitmap> {
        self.render_lines_at_size(text, self.size)
    }
    /// `line` with the Turkish letters this font has no glyph for replaced by their plain Latin shape.
    fn without_missing_letters<'a>(&self, line: &'a str) -> Cow<'a, str> {
        let missing = |c: char| plain_letter(c).is_some() && self.font.glyph(c).id().0 == 0;
        if !line.chars().any(missing) {
            return Cow::Borrowed(line);
        }
        Cow::Owned(line.chars().map(|c| if missing(c) { plain_letter(c).unwrap_or(c) } else { c }).collect())
    }
    pub fn render_lines_at_size(&self, text: &str, size: f32) -> Vec<Bitmap> {
        let clean_text = text.replace('\r', "");
        let text_lines = clean_text.split('\n');
        let scale = Scale::uniform(size);
        text_lines
            .map(|text_line| {
                let text_line = self.without_missing_letters(text_line);
                let glyphs: Vec<_> = self.font.layout(&text_line, scale, point(0.0, 0.0)).collect();
                let mut line_w_offset = 0;
                let mut line_h_offset = 0;
                let mut line_w = 0;
                let mut line_h = 0;
                for bb in glyphs.iter().filter_map(|g| g.pixel_bounding_box()) {
                    line_w_offset = line_w_offset.max(-bb.min.x);
                    line_h_offset = line_h_offset.max(-bb.min.y);
                    line_w = line_w.max(bb.max.x + 1);
                    line_h = line_h.max(bb.max.y + 1);
                }
                let line_w = (line_w + line_w_offset) as usize;
                let line_h = (line_h + line_h_offset) as usize;
                let mut bitmap = Bitmap::new(line_w, line_h, false);
                for glyph in glyphs {
                    if let Some(bb) = glyph.pixel_bounding_box() {
                        glyph.draw(|x, y, v| {
                            if v > 0.5 {
                                let px = (x as i32 + line_w_offset + bb.min.x) as usize;
                                let py = (y as i32 + line_h_offset + bb.min.y) as usize;
                                bitmap.data.set(py * line_w + px, true);
                            }
                        })
                    }
                }
                bitmap
            })
            .collect()
    }
}

fn bitmap_from_image(img: &image::RgbaImage, threshold: u8) -> Bitmap {
    let t3 = (threshold as usize) * 3 * 255;
    Bitmap {
        w: img.width() as usize,
        h: img.height() as usize,
        data: img
            .pixels()
            .map(|p| {
                let r = p.0[0] as usize * p.0[3] as usize;
                let g = p.0[1] as usize * p.0[3] as usize;
                let b = p.0[2] as usize * p.0[3] as usize;
                (r + g + b) >= t3
            })
            .collect::<BitVec>(),
    }
}
fn bitmap_from_dynimage(img: &image::DynamicImage, threshold: u8) -> Bitmap {
    bitmap_from_image(&img.to_rgba8(), threshold)
}
pub fn bitmap_from_memory(buf: &[u8], threshold: u8) -> anyhow::Result<Bitmap> {
    let img = image::load_from_memory(buf)?;
    Ok(bitmap_from_dynimage(&img, threshold))
}

#[derive(Clone)]
pub struct Frame {
    pub bitmap: Arc<Bitmap>,
    pub delay: Option<Duration>,
}

pub fn decode_frames(path: &str, threshold: u8) -> Vec<Frame> {
    let reader = ImageReader::open(path).expect("Failed to open image");
    if matches!(reader.format().unwrap(), ImageFormat::Gif) {
        let gif = GifDecoder::new(reader.into_inner()).expect("Failed to decode gif");
        let frames = gif.into_frames();
        frames
            .map(|frame| {
                let frame = frame.expect("Failed to decode gif frame");
                let bitmap = Arc::new(bitmap_from_image(frame.buffer(), threshold));
                Frame {
                    bitmap,
                    delay: Some({
                        let (numer, denom) = frame.delay().numer_denom_ms();
                        Duration::from_millis(numer as u64 / denom.max(1) as u64)
                    }),
                }
            })
            .collect()
    } else {
        let img = reader.decode().expect("Failed to decode image");
        let bitmap = Arc::new(bitmap_from_dynimage(&img, threshold));
        vec![Frame { bitmap, delay: None }]
    }
}

// Guard the interactive application against accidentally selecting an enormous or malformed
// GIF. The OLED is only 128x64; these limits are intentionally generous for source artwork while
// placing a bound on disk, decode-time, frame-count, and retained bitmap memory.
const MAX_GIF_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_GIF_DIMENSION: u32 = 2048;
const MAX_GIF_FRAMES: usize = 2000;
const MAX_GIF_TOTAL_PIXELS: u64 = 64 * 1024 * 1024;

pub fn try_decode_gif_frames(path: &str, threshold: u8) -> anyhow::Result<Vec<Frame>> {
    let file = std::fs::File::open(path).with_context(|| format!("Could not open {}", path))?;
    let file_size = file.metadata()?.len();
    if file_size > MAX_GIF_FILE_BYTES {
        bail!("GIF file is larger than the 64 MiB safety limit");
    }

    let reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .context("Could not identify the selected image format")?;
    if reader.format() != Some(ImageFormat::Gif) {
        bail!("The selected file is not a GIF image");
    }

    let decoder = GifDecoder::new(reader.into_inner()).context("Could not decode GIF header")?;
    let (width, height) = decoder.dimensions();
    validate_gif_dimensions(width, height)?;

    let mut frames = Vec::new();
    let mut total_pixels = 0u64;
    for frame_result in decoder.into_frames() {
        if frames.len() >= MAX_GIF_FRAMES {
            bail!("GIF exceeds the 2,000-frame safety limit");
        }
        let frame = frame_result.context("Could not decode a GIF frame")?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        let delay = Duration::from_millis(numer as u64 / denom.max(1) as u64);
        let buffer = frame.into_buffer();
        let frame_pixels = u64::from(buffer.width()) * u64::from(buffer.height());
        total_pixels = total_pixels
            .checked_add(frame_pixels)
            .ok_or_else(|| anyhow::anyhow!("GIF pixel count overflow"))?;
        if total_pixels > MAX_GIF_TOTAL_PIXELS {
            bail!("GIF exceeds the decoded-pixel safety limit");
        }
        frames.push(Frame {
            bitmap: Arc::new(bitmap_from_image(&buffer, threshold)),
            delay: Some(delay),
        });
    }

    if frames.is_empty() {
        bail!("GIF contains no frames");
    }
    Ok(frames)
}

fn validate_gif_dimensions(width: u32, height: u32) -> anyhow::Result<()> {
    if width == 0 || height == 0 || width > MAX_GIF_DIMENSION || height > MAX_GIF_DIMENSION {
        bail!("GIF dimensions exceed the 2048 x 2048 safety limit");
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Hash, Eq, Ord)]
pub struct LayerId(usize);
impl LayerId {
    pub fn none() -> LayerId {
        LayerId(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockStyle {
    DigitalOriginal,
    DigitalBold,
    AnalogRound,
    AnalogSquare,
    CasioF91W,
    /// The v0.8.0 designs (`designs.rs`).
    Design(designs::Design),
}

pub enum DrawLayer {
    Image {
        bitmap: Arc<Bitmap>,
        x: isize,
        y: isize,
    },
    /// A live clock rendered on the OLED worker thread. The frame therefore keeps
    /// advancing even when the native system-tray menu temporarily blocks the UI loop.
    Clock {
        style: ClockStyle,
        twelve_hour: bool,
        x_offset: isize,
        y_offset: isize,
        media_visible: bool,
        turkish: bool,
    },
    /// A media style (`media.rs`) on the whole screen, redrawn every frame (the position moves, titles scroll).
    Media {
        style: media::MediaStyle,
        media: Arc<media::MediaSnapshot>,
    },
    Animation {
        frames: Vec<Frame>,
        x: isize,
        y: isize,
        follow_fps: bool,
        /// `false` = play once and hold the last frame.
        repeat: bool,
    },
    Scroll {
        bitmap: Arc<Bitmap>,
        y: isize,
    },
    /// The newest frame of a source that runs on a thread of its own (v0.9.0). Drawn by the render thread, so it
    /// keeps moving while the application's loop waits in a window loop (a dragged window, a menu, a dialog).
    Live(LiveFrame),
}

/// The newest frame of a frame source, shared between its thread and the render thread.
#[derive(Clone, Default)]
pub struct LiveFrame(Arc<Mutex<Option<Arc<Bitmap>>>>);

impl LiveFrame {
    pub fn set(&self, frame: Arc<Bitmap>) {
        *self.0.lock() = Some(frame);
    }
    pub fn get(&self) -> Option<Arc<Bitmap>> {
        self.0.lock().clone()
    }
}

pub enum ShiftMode {
    Off,
    Low,
    High,
}

enum DrawCommand {
    Play,
    Pause,
    SetShiftMode(ShiftMode),
    SetBrightness(u8),
    SetVolumeOsdHold(Duration),
    Stop,
    Probe,
}

#[derive(Debug)]
pub enum DrawEvent {
    DeviceDisconnected,
    DeviceReconnected,
    DeviceEvent(DeviceEvent),
    BrightnessSet { value: u8, error: Option<String> },
}

struct AnimState {
    ticks: usize,
    next_update: Instant,
    timing_initialized: bool,
}

fn animation_frame_delay(frame: &Frame) -> Duration {
    frame
        .delay
        .unwrap_or(Duration::from_secs(1))
        .max(Duration::from_millis(10))
}

/// The moment the frame after `due` is due, given that the render loop only looks at `now`.
///
/// It is counted from when the previous frame was *due*, not from the render tick that noticed it: the loop
/// runs every 33 ms, so counting from `now` rounded every delay up to whole ticks (a 40 ms frame stayed 67 ms,
/// 25 fps GIFs played about 40 % slower than in the GIF Studio preview and the exported file). When the loop is
/// a whole frame or more behind (frames shorter than a tick, or a stall such as the volume screen or a USB
/// hiccup) the clock restarts from `now`: one frame per tick at most and no burst of catch-up frames.
fn next_due(due: Instant, delay: Duration, now: Instant) -> Instant {
    let ideal = due + delay;
    if ideal > now { ideal } else { now + delay }
}

/// Initialize the first frame's display duration, then advance at most one frame per render
/// cycle (the OLED cannot show catch-up bursts usefully at its fixed refresh rate).
fn update_animation_timing(state: &mut AnimState, frames: &[Frame], now: Instant, repeat: bool) {
    if frames.is_empty() {
        return;
    }

    if !state.timing_initialized {
        state.next_update = now + animation_frame_delay(&frames[state.ticks % frames.len()]);
        state.timing_initialized = true;
        return;
    }

    if now >= state.next_update {
        if !repeat && state.ticks + 1 >= frames.len() {
            // Played once: the last frame stays on screen.
            state.ticks = frames.len() - 1;
            state.next_update = now + Duration::from_secs(3600);
            return;
        }
        state.ticks = (state.ticks + 1) % frames.len();
        state.next_update = next_due(state.next_update, animation_frame_delay(&frames[state.ticks]), now);
    }
}
struct ScrollState {
    x: isize,
}

struct DrawLayerState {
    layer: DrawLayer,
    anim: AnimState,
    scroll: ScrollState,
    /// The clock bitmap of the second that was drawn last (a clock only changes once a second).
    clock_cache: Option<(ClockKey, Bitmap)>,
}

/// Everything the picture of a clock depends on: its settings and the second.
type ClockKey = (ClockStyle, bool, bool, bool, i64);

/// The cached bitmap for `key`; `render` runs only when the key changed.
fn cached_clock(cache: &mut Option<(ClockKey, Bitmap)>, key: ClockKey, render: impl FnOnce() -> Bitmap) -> &Bitmap {
    if cache.as_ref().is_none_or(|(k, _)| *k != key) {
        *cache = Some((key, render()));
    }
    &cache.as_ref().expect("filled above").1
}

const OLED_SHIFT_PERIOD: Duration = Duration::from_secs(90);

fn square_perimeter(out: &mut Vec<(isize, isize)>, r: isize) {
    for x in 0..=r {
        out.push((x, -r));
    }
    for y in (-r + 1)..=r {
        out.push((r, y));
    }
    for x in ((-r)..r).rev() {
        out.push((x, r));
    }
    for y in ((-r)..r).rev() {
        out.push((-r, y));
    }
    for x in (-r + 1)..0 {
        out.push((x, -r));
    }
}
fn square_shift_calc(r: isize) -> Vec<(isize, isize)> {
    let mut result = vec![(0, 0)];
    for r in 1..=r {
        square_perimeter(&mut result, r);
    }
    for r in (1..r).rev() {
        square_perimeter(&mut result, r);
    }
    result
}

const RECONNECT_PERIOD: Duration = Duration::from_secs(1);
// The base station takes over its OLED temporarily to show the volume OSD.
// Stop sending custom frames until the knob has been idle for this long.
/// Default time the base station's own volume screen stays up after the knob stops moving.
pub const DEFAULT_VOLUME_OSD_HOLD: Duration = Duration::from_millis(2500);
const MIN_VOLUME_OSD_HOLD: Duration = Duration::from_millis(500);
const MAX_VOLUME_OSD_HOLD: Duration = Duration::from_secs(10);
/// Pause between `0x95` ("return to the SteelSeries UI") and the first frame that follows it.
const RETURN_UI_SETTLE: Duration = Duration::from_millis(40);

fn clamp_volume_osd_hold(hold: Duration) -> Duration {
    hold.clamp(MIN_VOLUME_OSD_HOLD, MAX_VOLUME_OSD_HOLD)
}

/// A few DAC firmware versions repeat identical unsolicited dial events during
/// the built-in OSD. Do not let those turn a short hold into a much longer one.
/// Real volume changes always extend the hold. The same level becomes a new
/// action only after a full quiet interval (`hold`) with no reports.
fn is_new_volume_dial_action(
    previous: &mut Option<(u8, Instant)>,
    level: u8,
    now: Instant,
    hold: Duration,
) -> bool {
    let is_new = match *previous {
        Some((last_level, last_report)) => {
            level != last_level || now.saturating_duration_since(last_report) >= hold
        }
        None => true,
    };
    *previous = Some((level, now));
    is_new
}

fn run_draw_device_thread(
    mut dev: Device,
    layers: Arc<Mutex<LayerMap>>,
    cmd_receiver: Receiver<DrawCommand>,
    event_sender: Sender<DrawEvent>,
    texter: Arc<Mutex<TextRenderer>>,
    preview: PreviewTap,
    overlay: Overlay,
    fps: usize,
) -> Device {
    let fps = fps.max(1);
    let frame_delay = Duration::from_nanos(1_000_000_000 / fps as u64);
    let mut prev_screen = Bitmap::new(0, 0, false);
    let mut playing = false;
    let shift_pos_low = square_shift_calc(1);
    let shift_pos_high = square_shift_calc(4);
    let mut shift_idx_low = 0;
    let mut shift_idx_high = 0;
    let mut last_shift = Instant::now();
    let mut shift_mode = ShiftMode::Off;
    let mut connected = true;
    let mut last_connect_attempt = Instant::now();
    let mut last_frame_time = Instant::now();
    let mut volume_osd_until: Option<Instant> = None;
    let mut volume_osd_started: Option<Instant> = None;
    let mut last_volume_dial_report: Option<(u8, Instant)> = None;
    let mut osd_hold = DEFAULT_VOLUME_OSD_HOLD;
    loop {
        let time = Instant::now();
        let mut stop_after_frame = false;
        while let Ok(cmd) = cmd_receiver.try_recv() {
            match cmd {
                DrawCommand::Play => playing = true,
                DrawCommand::Pause => playing = false,
                DrawCommand::SetShiftMode(mode) => shift_mode = mode,
                DrawCommand::SetBrightness(value) => {
                    let error = dev.set_brightness(value).err().map(|err| err.to_string());
                    event_sender
                        .send(DrawEvent::BrightnessSet { value, error })
                        .unwrap();
                }
                DrawCommand::SetVolumeOsdHold(hold) => osd_hold = clamp_volume_osd_hold(hold),
                DrawCommand::Stop => stop_after_frame = true,
                DrawCommand::Probe => _ = dev.probe(),
            }
        }

        // Attempt to reconnect
        if !connected && time.duration_since(last_connect_attempt) >= RECONNECT_PERIOD {
            last_connect_attempt = time;
            if dev.reconnect().is_ok() {
                connected = true;
                event_sender.send(DrawEvent::DeviceReconnected).unwrap();
            }
        }

        // Poll device events BEFORE drawing. Turning the base station's volume dial
        // causes its firmware to show a native volume OSD. Sending a custom OLED frame
        // while that OSD is active makes the two writers race and can produce flicker.
        // Extend the yield period on every volume event, so continuous dial movement
        // keeps the native UI in control until `osd_hold` (2.5 s by default) after the last event.
        if connected {
            let events = dev.get_events().unwrap_or_else(|_| {
                connected = false;
                event_sender.send(DrawEvent::DeviceDisconnected).unwrap();
                vec![]
            });
            for event in events {
                if let DeviceEvent::VolumeDial { volume } = &event {
                    let event_time = Instant::now();
                    if is_new_volume_dial_action(&mut last_volume_dial_report, *volume, event_time, osd_hold) {
                        volume_osd_started.get_or_insert(event_time);
                        volume_osd_until = Some(event_time + osd_hold);
                    }
                }
                event_sender.send(DrawEvent::DeviceEvent(event)).unwrap();
            }
        }

        let volume_osd_active = volume_osd_until.is_some_and(|until| Instant::now() < until);
        if !volume_osd_active {
            if let Some(suppression_started) = volume_osd_started.take() {
                // Hand the display back. After a knob turn the base station discards host
                // frames for about 3.5 s (measured with a 60 fps camera on a Nova Pro Wireless,
                // PID 0x12e5), so a plain frame written when the hold ends would stay invisible
                // for another one to two seconds. `0x95` ("return to the SteelSeries UI")
                // immediately before the first frame makes that frame stick: the native screen
                // was gone 2.62-2.65 s after the last report in 5 of 5 handoffs with a 2.5 s hold.
                // The command is non-persistent; a failed write is ignored because the frame
                // write that follows reports a lost device.
                if connected {
                    let _ = dev.return_to_ui();
                    spin_sleep::sleep(RETURN_UI_SETTLE);
                    // Send a frame right away even if nothing on screen changed.
                    prev_screen = Bitmap::new(0, 0, false);
                }
                // Shift animation deadlines by the exact time yielded to the firmware. Without
                // this, GIF playback would rush through the frames that elapsed during the OSD.
                let paused_for = Instant::now().saturating_duration_since(suppression_started);
                let mut layer_states = layers.lock();
                for state in layer_states.values_mut() {
                    if matches!(&state.layer, DrawLayer::Animation { .. }) {
                        state.anim.next_update = state.anim.next_update + paused_for;
                    }
                }
            }
            volume_osd_until = None;
        }

        // Render only when the device is ours to control. During the hardware volume
        // OSD the firmware owns the display, but we keep polling events and keep the
        // current GxOled layers intact so they resume automatically afterwards.
        if connected && playing && !volume_osd_active {
            // Handle OLED shifts
            let (shift_x, shift_y) = match shift_mode {
                ShiftMode::Off => (0, 0),
                ShiftMode::Low => {
                    if time.duration_since(last_shift) >= OLED_SHIFT_PERIOD {
                        shift_idx_low = (shift_idx_low + 1) % shift_pos_low.len();
                        last_shift = time;
                    }
                    shift_pos_low[shift_idx_low]
                }
                ShiftMode::High => {
                    if time.duration_since(last_shift) >= OLED_SHIFT_PERIOD {
                        shift_idx_high = (shift_idx_high + 1) % shift_pos_high.len();
                        last_shift = time;
                    }
                    shift_pos_high[shift_idx_high]
                }
            };

            // Update and blit each layer to the screen
            let mut screen = Bitmap::new(dev.width, dev.height, false);
            let mut layers = layers.lock();
            for (_, state) in layers.iter_mut() {
                match &state.layer {
                    DrawLayer::Image { bitmap, x, y } => screen.blit(bitmap, x + shift_x, y + shift_y, false),
                    DrawLayer::Live(live) => {
                        if let Some(bitmap) = live.get() {
                            screen.blit(&bitmap, shift_x, shift_y, false);
                        }
                    }
                    DrawLayer::Media { style, media } => {
                        let bitmap = media::render(*style, &media.frame(Instant::now()));
                        screen.blit(&bitmap, shift_x, shift_y, false);
                    }
                    DrawLayer::Clock {
                        style,
                        twelve_hour,
                        x_offset,
                        y_offset,
                        media_visible,
                        turkish,
                    } => {
                        let texter = texter.lock();
                        let now = Local::now();
                        let key = (*style, *twelve_hour, *media_visible, *turkish, now.timestamp());
                        let bitmap = cached_clock(&mut state.clock_cache, key, || {
                            render_clock_bitmap(&texter, *style, *twelve_hour, *media_visible, *turkish, now)
                        });
                        place_clock(
                            &mut screen,
                            &texter,
                            *style,
                            *media_visible,
                            bitmap,
                            (*x_offset, *y_offset),
                            (shift_x, shift_y),
                        );
                    }
                    DrawLayer::Animation {
                        frames,
                        x,
                        y,
                        follow_fps,
                        repeat,
                    } => {
                        if !frames.is_empty() {
                            if *follow_fps {
                                let frame = &frames[state.anim.ticks % frames.len()];
                                screen.blit(&frame.bitmap, x + shift_x, y + shift_y, false);
                                if *repeat || state.anim.ticks + 1 < frames.len() {
                                    state.anim.ticks = (state.anim.ticks + 1) % frames.len();
                                }
                            } else {
                                update_animation_timing(&mut state.anim, frames, time, *repeat);
                                let frame = &frames[state.anim.ticks % frames.len()];
                                screen.blit(&frame.bitmap, x + shift_x, y + shift_y, false);
                            }
                        }
                    }
                    DrawLayer::Scroll { bitmap, y } => {
                        const MARGIN: isize = 30;
                        let scroll_w = bitmap.w as isize + MARGIN;
                        let dupes = 1 + dev.width / scroll_w as usize;
                        for i in 0..=dupes {
                            screen.blit(
                                bitmap,
                                state.scroll.x + i as isize * scroll_w + shift_x,
                                *y + shift_y,
                                false,
                            );
                        }
                        state.scroll.x -= 1;
                        if state.scroll.x <= -scroll_w {
                            state.scroll.x += scroll_w;
                        }
                    }
                }
            }

            drop(layers);
            for (bitmap, x, y) in overlay.lock().iter() {
                screen.blit(bitmap, *x, *y, true);
            }

            // Copy of exactly what is being shown, for the settings window's live OLED mirror.
            *preview.lock() = Some((screen.clone(), Instant::now()));

            // Draw update
            let frame_time = Instant::now();
            let force_redraw = frame_time.duration_since(last_frame_time) >= Duration::from_secs(1);
            if screen != prev_screen || force_redraw {
                last_frame_time = frame_time;
                if let Err(_err) = dev.draw(&screen, 0, 0) {
                    if connected {
                        connected = false;
                        event_sender.send(DrawEvent::DeviceDisconnected).unwrap();
                    }
                } else {
                    prev_screen = screen;
                }
            }
        }


        // Stop
        if stop_after_frame {
            break;
        }

        // Delay as long as needed based on how long frame rendering took (which will mostly depend on USB speed)
        let frame_duration = Instant::now().duration_since(time);
        // println!("frame: {:?}, {:?}", frame_duration, frame_delay);
        // A plain (high-resolution) sleep: `spin_sleep::sleep` would busy-wait the last ~0.7 ms of every frame on
        // Windows, which is about 2 % of a core around the clock for nothing a 30 fps display could show.
        let rest = frame_delay.saturating_sub(frame_duration);
        if !rest.is_zero() {
            spin_sleep::native_sleep(rest);
        }
    }
    dev
}

fn thicken_bitmap(bitmap: &Bitmap) -> Bitmap {
    let mut result = Bitmap::new(bitmap.w.saturating_add(1), bitmap.h, false);
    result.blit(bitmap, 0, 0, false);
    result.blit(bitmap, 1, 0, false);
    result
}

fn clock_digit_rows(digit: u8) -> [u8; 5] {
    match digit {
        0 => [0b111, 0b101, 0b101, 0b101, 0b111],
        1 => [0b010, 0b110, 0b010, 0b010, 0b111],
        2 => [0b111, 0b001, 0b111, 0b100, 0b111],
        3 => [0b111, 0b001, 0b111, 0b001, 0b111],
        4 => [0b101, 0b101, 0b111, 0b001, 0b001],
        5 => [0b111, 0b100, 0b111, 0b001, 0b111],
        6 => [0b111, 0b100, 0b111, 0b101, 0b111],
        7 => [0b111, 0b001, 0b010, 0b010, 0b010],
        8 => [0b111, 0b101, 0b111, 0b101, 0b111],
        9 => [0b111, 0b101, 0b111, 0b001, 0b111],
        _ => [0; 5],
    }
}

fn put_pixel(bitmap: &mut Bitmap, x: isize, y: isize) {
    if x >= 0 && y >= 0 && x < bitmap.w as isize && y < bitmap.h as isize {
        bitmap.data.set(y as usize * bitmap.w + x as usize, true);
    }
}

fn draw_line(bitmap: &mut Bitmap, mut x0: isize, mut y0: isize, x1: isize, y1: isize) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put_pixel(bitmap, x0, y0);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn draw_digit(bitmap: &mut Bitmap, x: isize, y: isize, digit: u8) {
    for (row, bits) in clock_digit_rows(digit).iter().enumerate() {
        for col in 0..3usize {
            if *bits & (1u8 << (2 - col)) != 0 {
                put_pixel(bitmap, x + col as isize, y + row as isize);
            }
        }
    }
}

fn draw_two_digit_label(bitmap: &mut Bitmap, x: isize, y: isize, value: u8) {
    draw_digit(bitmap, x, y, value / 10);
    draw_digit(bitmap, x + 4, y, value % 10);
}

fn analog_clock_bitmap(style: ClockStyle, now: chrono::DateTime<Local>, size: usize) -> Bitmap {
    let mut bitmap = Bitmap::new(size, size, false);
    let center = (size as isize - 1) / 2;
    let radius = center - 2;
    if style == ClockStyle::AnalogRound {
        for degree in 0..360 {
            let angle = (degree as f64).to_radians();
            put_pixel(
                &mut bitmap,
                center + (radius as f64 * angle.cos()).round() as isize,
                center + (radius as f64 * angle.sin()).round() as isize,
            );
        }
    } else {
        let low = 2;
        let high = size as isize - 3;
        draw_line(&mut bitmap, low, low, high, low);
        draw_line(&mut bitmap, high, low, high, high);
        draw_line(&mut bitmap, high, high, low, high);
        draw_line(&mut bitmap, low, high, low, low);
    }

    // Twelve dial marks; the cardinal positions are labeled numerically instead.
    for hour in 0..12 {
        if [0, 3, 6, 9].contains(&hour) {
            continue;
        }
        let angle = (hour as f64 * std::f64::consts::TAU / 12.0) - std::f64::consts::FRAC_PI_2;
        let ux = angle.cos();
        let uy = angle.sin();
        let outer_factor = if style == ClockStyle::AnalogSquare {
            (radius as f64) / ux.abs().max(uy.abs()).max(0.0001)
        } else {
            radius as f64
        };
        let outer_x = center + (ux * outer_factor).round() as isize;
        let outer_y = center + (uy * outer_factor).round() as isize;
        let inner_x = center + (ux * (outer_factor - 3.0).max(0.0)).round() as isize;
        let inner_y = center + (uy * (outer_factor - 3.0).max(0.0)).round() as isize;
        draw_line(&mut bitmap, inner_x, inner_y, outer_x, outer_y);
    }

    let hour = (now.hour() % 12) as f64 + now.minute() as f64 / 60.0;
    let minute = now.minute() as f64 + now.second() as f64 / 60.0;
    let second = now.second() as f64;
    let hand_angle = |fraction: f64| fraction * std::f64::consts::TAU / 60.0 - std::f64::consts::FRAC_PI_2;
    let hour_angle = hour * std::f64::consts::TAU / 12.0 - std::f64::consts::FRAC_PI_2;
    let minute_angle = hand_angle(minute);
    let second_angle = hand_angle(second);
    let hand = |angle: f64, length: f64| {
        (
            center + (angle.cos() * length).round() as isize,
            center + (angle.sin() * length).round() as isize,
        )
    };
    let (hx, hy) = hand(hour_angle, radius as f64 * 0.48);
    let (mx, my) = hand(minute_angle, radius as f64 * 0.72);
    let (sx, sy) = hand(second_angle, radius as f64 * 0.88);
    draw_line(&mut bitmap, center, center, hx, hy);
    draw_line(&mut bitmap, center, center, mx, my);
    draw_line(&mut bitmap, center, center, sx, sy);
    for oy in -1..=1 {
        for ox in -1..=1 {
            put_pixel(&mut bitmap, center + ox, center + oy);
        }
    }

    // Compact 3x5 numerals keep 12, 3, 6 and 9 legible on the 128x64 OLED.
    let label_r = radius;
    draw_two_digit_label(&mut bitmap, center - 3, center - label_r + 2, 12);
    draw_digit(&mut bitmap, center + label_r - 5, center - 2, 3);
    draw_digit(&mut bitmap, center - 1, center + label_r - 7, 6);
    draw_digit(&mut bitmap, center - label_r + 2, center - 2, 9);
    bitmap
}

type PreviewTap = Arc<Mutex<Option<(Bitmap, Instant)>>>;
/// Pictures drawn over every layer, opaque, each at (x, y) (the battery indicator). The OLED shift does not move
/// them: like the base station's own screen, they can sit against the screen's edges.
type Overlay = Arc<Mutex<Vec<(Arc<Bitmap>, isize, isize)>>>;

/// A handle to the frame the render thread composed most recently (see [`DrawDevice::latest_frame`]); it can be
/// read where the `DrawDevice` cannot be reached, e.g. from a window procedure during a window loop.
#[derive(Clone)]
pub struct FrameTap(PreviewTap);

impl FrameTap {
    pub fn latest(&self, max_age: Duration) -> Option<Bitmap> {
        let guard = self.0.lock();
        let (bitmap, at) = guard.as_ref()?;
        (at.elapsed() <= max_age).then(|| bitmap.clone())
    }
}

/// Draw a clock onto `screen` the way it appears on the OLED: centred horizontally and vertically for its style,
/// moved by the burn-in offsets and finally by the OLED pixel shift.
#[allow(clippy::too_many_arguments)]
fn blit_clock(
    screen: &mut Bitmap,
    texter: &TextRenderer,
    style: ClockStyle,
    twelve_hour: bool,
    media_visible: bool,
    turkish: bool,
    now: chrono::DateTime<Local>,
    offset: (isize, isize),
    shift: (isize, isize),
) {
    let bitmap = render_clock_bitmap(texter, style, twelve_hour, media_visible, turkish, now);
    place_clock(screen, texter, style, media_visible, &bitmap, offset, shift);
}

/// Put an already rendered clock bitmap where its style belongs on `screen`.
fn place_clock(
    screen: &mut Bitmap,
    texter: &TextRenderer,
    style: ClockStyle,
    media_visible: bool,
    bitmap: &Bitmap,
    offset: (isize, isize),
    shift: (isize, isize),
) {
    let (width, height) = (screen.w, screen.h);
    let base_x = if bitmap.w >= width { 0 } else { (width as isize - bitmap.w as isize) / 2 };
    let x = base_x + offset.0;
    let y = match style {
        ClockStyle::AnalogRound | ClockStyle::AnalogSquare if media_visible => 4,
        ClockStyle::AnalogRound | ClockStyle::AnalogSquare => (height as isize - bitmap.h as isize) / 2,
        ClockStyle::DigitalOriginal | ClockStyle::DigitalBold if media_visible => 4,
        ClockStyle::DigitalOriginal => (height as isize - texter.line_height() as isize) / 2,
        ClockStyle::CasioF91W => 0,
        ClockStyle::DigitalBold => (height as isize - texter.line_height_at_size(texter.size() * 1.48) as isize) / 2,
        ClockStyle::Design(_) => (height as isize - bitmap.h as isize) / 2,
    } + offset.1;
    screen.blit(bitmap, x + shift.0, y + shift.1, false);
}

/// A full `width` x `height` screen showing only the clock, placed exactly like the render thread places it.
#[allow(clippy::too_many_arguments)]
pub fn render_clock_screen(
    texter: &TextRenderer,
    width: usize,
    height: usize,
    style: ClockStyle,
    twelve_hour: bool,
    media_visible: bool,
    turkish: bool,
    now: chrono::DateTime<Local>,
    offset: (isize, isize),
) -> Bitmap {
    let mut screen = Bitmap::new(width, height, false);
    blit_clock(&mut screen, texter, style, twelve_hour, media_visible, turkish, now, offset, (0, 0));
    screen
}

/// Plays a GIF on a screen-sized bitmap without any device, for the settings window's OLED preview. Call
/// [`GifPreview::screen`] repeatedly; it advances by the frame delays, the same way the render thread does.
pub struct GifPreview {
    frames: Vec<Frame>,
    index: usize,
    due: Option<Instant>,
}

impl GifPreview {
    pub fn new(frames: Vec<Frame>) -> Option<Self> {
        if frames.is_empty() {
            None
        } else {
            Some(Self { frames, index: 0, due: None })
        }
    }

    pub fn screen(&mut self, now: Instant, width: usize, height: usize) -> Bitmap {
        match self.due {
            None => self.due = Some(now + animation_frame_delay(&self.frames[0])),
            Some(due) if now >= due => {
                self.index = (self.index + 1) % self.frames.len();
                self.due = Some(next_due(due, animation_frame_delay(&self.frames[self.index]), now));
            }
            _ => {}
        }
        let frame = &self.frames[self.index].bitmap;
        let mut screen = Bitmap::new(width, height, false);
        let x = (width as isize - frame.w as isize) / 2;
        let y = (height as isize - frame.h as isize) / 2;
        screen.blit(frame, x, y, false);
        screen
    }
}

fn render_clock_bitmap(
    texter: &TextRenderer,
    style: ClockStyle,
    twelve_hour: bool,
    media_visible: bool,
    turkish: bool,
    now: chrono::DateTime<Local>,
) -> Bitmap {
    let digital_time = if twelve_hour {
        let suffix = if turkish {if now.hour()<12 {"ÖÖ"} else {"ÖS"}}
            else {if now.hour()<12 {"AM"} else {"PM"}};
        format!("{:02}:{:02}:{:02} {suffix}", (now.hour()+11)%12+1, now.minute(), now.second())
    } else {now.format("%H:%M:%S").to_string()};
    match style {
        ClockStyle::DigitalOriginal => {
            let text = digital_time.clone();
            let lines=if media_visible { texter.render_lines_at_size(&text,texter.size()*0.80) }
                else {texter.render_lines(&text)};
            lines.into_iter().next().unwrap_or_else(|| Bitmap::new(0, 0, false))
        }
        ClockStyle::DigitalBold => {
            let text = digital_time;
            let size = texter.size() * if media_visible { 0.94 } else { 1.48 };
            let lines = texter.render_lines_at_size(&text, size);
            lines.first().map(thicken_bitmap).unwrap_or_else(|| Bitmap::new(0, 0, false))
        }
        ClockStyle::AnalogRound => analog_clock_bitmap(style, now, if media_visible { 32 } else { 54 }),
        ClockStyle::AnalogSquare => analog_clock_bitmap(style, now, if media_visible { 32 } else { 54 }),
        ClockStyle::CasioF91W => casio::render(now, twelve_hour, turkish),
        ClockStyle::Design(design) => designs::render(design, now, twelve_hour, turkish),
    }
}

type LayerMap = BTreeMap<LayerId, DrawLayerState>;
pub struct DrawDevice {
    width: usize,
    height: usize,
    layers: Arc<Mutex<LayerMap>>,
    layer_counter: usize,
    thread: Option<std::thread::JoinHandle<Device>>,
    cmd_sender: Sender<DrawCommand>,
    event_receiver: Receiver<DrawEvent>,
    pub texter: Arc<Mutex<TextRenderer>>,
    preview: PreviewTap,
    overlay: Overlay,
}
impl DrawDevice {
    pub fn new(dev: Device, fps: usize) -> DrawDevice {
        let layers: Arc<Mutex<LayerMap>> = Default::default();
        let (cmd_sender, cmd_recver) = channel::<DrawCommand>();
        let (event_sender, event_receiver) = channel::<DrawEvent>();
        let c_layers = layers.clone();
        let texter = Arc::new(Mutex::new(TextRenderer::new_pixel_operator()));
        let render_texter = texter.clone();
        let preview: PreviewTap = Default::default();
        let render_preview = preview.clone();
        let overlay: Overlay = Default::default();
        let render_overlay = overlay.clone();
        let (width, height) = (dev.width, dev.height);
        let thread = Some(std::thread::spawn(move || {
            run_draw_device_thread(
                dev,
                c_layers,
                cmd_recver,
                event_sender,
                render_texter,
                render_preview,
                render_overlay,
                fps,
            )
        }));
        DrawDevice {
            width,
            height,
            layers,
            layer_counter: 0,
            thread,
            cmd_sender,
            event_receiver,
            texter,
            preview,
            overlay,
        }
    }
    /// Draw these pictures over every layer, each at (x, y), opaque (their black pixels hide what is under them) and
    /// not moved by the OLED shift; an empty list draws nothing. Not removed by [`DrawDevice::clear_layers`].
    pub fn set_overlay(&self, overlay: Vec<(Arc<Bitmap>, isize, isize)>) {
        *self.overlay.lock() = overlay;
    }
    /// The frame the render thread composed most recently, if it is no older than `max_age`. `None` while the
    /// device is disconnected, while the base station shows its own volume screen, or before the first frame.
    pub fn latest_frame(&self, max_age: Duration) -> Option<Bitmap> {
        self.frame_tap().latest(max_age)
    }
    pub fn frame_tap(&self) -> FrameTap {
        FrameTap(self.preview.clone())
    }
    /// What the OLED shows for a clock without media or notifications, for when no device frame is available.
    pub fn clock_screen(
        &self,
        style: ClockStyle,
        twelve_hour: bool,
        turkish: bool,
        offset: (isize, isize),
    ) -> Bitmap {
        let texter = self.texter.lock();
        render_clock_screen(&texter, self.width, self.height, style, twelve_hour, false, turkish, Local::now(), offset)
    }
    fn destroy(&mut self) -> Option<Device> {
        if let Some(thread) = self.thread.take() {
            let _ = self.cmd_sender.send(DrawCommand::Stop);
            thread.join().ok()
        } else {
            None
        }
    }
    pub fn stop(mut self) -> Device {
        self.destroy().expect("render thread panicked")
    }
    pub fn try_event(&mut self) -> Option<DrawEvent> {
        self.event_receiver.try_recv().ok()
    }
    pub fn poll_event(&mut self) -> anyhow::Result<DrawEvent> {
        Ok(self.event_receiver.recv()?)
    }
    pub fn center_bitmap(&self, bitmap: &Bitmap) -> (isize, isize) {
        (
            (self.width as isize - bitmap.w as isize) / 2,
            (self.height as isize - bitmap.h as isize) / 2,
        )
    }
    fn add_layer_locked(&mut self, layers: &mut MutexGuard<'_, LayerMap>, layer: DrawLayer) -> LayerId {
        self.layer_counter += 1;
        let id = LayerId(self.layer_counter);
        _ = layers.insert(
            id,
            DrawLayerState {
                layer,
                anim: AnimState {
                    ticks: 0,
                    next_update: Instant::now(),
                    timing_initialized: false,
                },
                scroll: ScrollState { x: 0 },
                clock_cache: None,
            },
        );
        id
    }
    pub fn add_layer(&mut self, layer: DrawLayer) -> LayerId {
        self.add_layer_locked(&mut self.layers.clone().lock(), layer)
    }
    pub fn remove_layer(&mut self, id: LayerId) {
        self.layers.lock().remove(&id);
    }
    /// Replace an existing layer atomically without pausing the renderer. If the ID no
    /// longer exists (for example, after an idle clear), return the new layer to the caller.
    pub fn replace_layer(&mut self, id: LayerId, layer: DrawLayer) -> Result<(), DrawLayer> {
        let mut layers = self.layers.lock();
        if let Some(state) = layers.get_mut(&id) {
            state.layer = layer;
            state.anim.ticks = 0;
            state.anim.next_update = Instant::now();
            state.anim.timing_initialized = false;
            state.scroll.x = 0;
            state.clock_cache = None;
            Ok(())
        } else {
            Err(layer)
        }
    }
    pub fn remove_layers(&mut self, ids: &[LayerId]) {
        let mut layers = self.layers.lock();
        for id in ids {
            layers.remove(id);
        }
    }
    pub fn clear_layers(&mut self) {
        self.layers.lock().clear();
    }
    pub fn font_line_height(&self) -> usize {
        self.texter.lock().line_height()
    }
    pub fn font_line_height_at_size(&self, size: f32) -> usize {
        self.texter.lock().line_height_at_size(size)
    }
    pub fn text_size(&self) -> f32 {
        self.texter.lock().size()
    }
    pub fn render_lines(&self, text: &str) -> Vec<Bitmap> {
        self.texter.lock().render_lines(text)
    }
    pub fn render_lines_at_size(&self, text: &str, size: f32) -> Vec<Bitmap> {
        self.texter.lock().render_lines_at_size(text, size)
    }
    pub fn set_text_renderer(&mut self, texter: TextRenderer) {
        *self.texter.lock() = texter;
        // Clocks drawn with the previous font must be drawn again.
        for state in self.layers.lock().values_mut() {
            state.clock_cache = None;
        }
    }
    /// Return the OLED dimensions in pixels.
    pub fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    pub fn add_text(&mut self, text: &str, x: Option<isize>, y: Option<isize>) -> Vec<LayerId> {
        self.add_text_with_size(text, x, y, None)
    }

    pub fn add_text_at_size(&mut self, text: &str, x: Option<isize>, y: Option<isize>, size: f32) -> Vec<LayerId> {
        self.add_text_with_size(text, x, y, Some(size))
    }

    fn add_text_with_size(&mut self, text: &str, x: Option<isize>, y: Option<isize>, size: Option<f32>) -> Vec<LayerId> {
        let (bitmaps, line_height) = {
            let texter = self.texter.lock();
            let bitmaps = match size {
                Some(size) => texter.render_lines_at_size(text, size),
                None => texter.render_lines(text),
            };
            let line_height = size.map_or_else(|| texter.line_height(), |size| texter.line_height_at_size(size));
            (bitmaps, line_height)
        };
        let layers = self.layers.clone();
        let mut layers = layers.lock();
        let bitmaps: Vec<_> = bitmaps.into_iter().map(Arc::new).collect();
        let center_y: isize = (self.height as isize - (line_height * bitmaps.len()) as isize) / 2;
        bitmaps
            .into_iter()
            .enumerate()
            .map(|(i, bitmap)| {
                let y = y.unwrap_or(center_y) + (i * line_height) as isize;
                if bitmap.w >= self.width {
                    self.add_layer_locked(&mut layers, DrawLayer::Scroll { bitmap, y })
                } else {
                    let center = self.center_bitmap(&bitmap);
                    self.add_layer_locked(
                        &mut layers,
                        DrawLayer::Image { bitmap, x: x.unwrap_or(center.0), y },
                    )
                }
            })
            .collect()
    }
    pub fn set_shift_mode(&mut self, mode: ShiftMode) {
        self.cmd_sender.send(DrawCommand::SetShiftMode(mode)).unwrap();
    }
    /// Request a hardware brightness level from the render thread.
    /// The result is reported as `DrawEvent::BrightnessSet`.
    /// How long the base station's own volume screen stays up after the knob stops (clamped to
    /// 0.5-10 s). Takes effect for the next knob turn.
    pub fn set_volume_osd_hold(&mut self, hold: Duration) {
        self.cmd_sender.send(DrawCommand::SetVolumeOsdHold(hold)).unwrap();
    }

    pub fn set_brightness(&mut self, value: u8) {
        self.cmd_sender.send(DrawCommand::SetBrightness(value)).unwrap();
    }
    pub fn play(&mut self) {
        self.cmd_sender.send(DrawCommand::Play).unwrap();
    }
    pub fn pause(&mut self) {
        self.cmd_sender.send(DrawCommand::Pause).unwrap();
    }
    pub fn probe(&mut self) {
        self.cmd_sender.send(DrawCommand::Probe).unwrap();
    }
}
impl Drop for DrawDevice {
    fn drop(&mut self) {
        self.destroy();
    }
}

#[cfg(test)]
#[rustfmt::skip]
#[test]
fn shift_pos() {
    assert_eq!(square_shift_calc(1), &[
        // center
        (0, 0),
        // r=1
        (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1),
    ]);
    assert_eq!(square_shift_calc(2), &[
        // center
        (0, 0),
        // r=1
        (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1),
        // r=2
        (0, -2), (1, -2), (2, -2), (2, -1), (2, 0), (2, 1), (2, 2), (1, 2), (0, 2), (-1, 2), (-2, 2), (-2, 1), (-2, 0), (-2, -1), (-2, -2), (-1, -2),
        // r=1
        (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1),
    ]);
}

#[cfg(test)]
mod animation_timing_tests {
    use super::{AnimState, Frame, update_animation_timing};
    use gxoled_lib::Bitmap;
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };

    fn frame(delay: Duration) -> Frame {
        Frame {
            bitmap: Arc::new(Bitmap::new(1, 1, false)),
            delay: Some(delay),
        }
    }

    #[test]
    fn first_frame_keeps_its_delay_and_next_frame_uses_its_own_delay() {
        let frames = vec![
            frame(Duration::from_millis(100)),
            frame(Duration::from_millis(250)),
        ];
        let start = Instant::now();
        let mut state = AnimState {
            ticks: 0,
            next_update: start,
            timing_initialized: false,
        };

        update_animation_timing(&mut state, &frames, start, true);
        assert_eq!(state.ticks, 0, "the first frame must not be skipped immediately");
        assert_eq!(state.next_update, start + Duration::from_millis(100));

        let first_deadline = state.next_update;
        update_animation_timing(&mut state, &frames, first_deadline, true);
        assert_eq!(state.ticks, 1);
        assert_eq!(state.next_update, first_deadline + Duration::from_millis(250));
    }
}

/// Pixel-accurate 128x64 preview of the Casio-inspired clock.
pub fn casio_clock_preview(twelve_hour: bool, turkish: bool) -> Bitmap { casio::render(Local::now(), twelve_hour, turkish) }

/// The time every clock thumbnail shows (the hands of a watch advertisement).
pub fn thumbnail_time() -> chrono::DateTime<Local> {
    use chrono::TimeZone;
    Local.with_ymd_and_hms(2026, 11, 24, 10, 8, 42).single().unwrap_or_else(Local::now)
}

/// A 128 × 64 picture of `style` exactly as the OLED shows it (same drawing and placement), at
/// [`thumbnail_time`]. The settings window shows these in its clock gallery.
pub fn clock_thumbnail(texter: &TextRenderer, style: ClockStyle, twelve_hour: bool, turkish: bool) -> Bitmap {
    render_clock_screen(texter, 128, 64, style, twelve_hour, false, turkish, thumbnail_time(), (0, 0))
}

#[cfg(test)]
mod volume_osd_dedup_tests {
    use super::{clamp_volume_osd_hold, is_new_volume_dial_action, DEFAULT_VOLUME_OSD_HOLD};
    use std::time::{Duration, Instant};

    const HOLD: Duration = DEFAULT_VOLUME_OSD_HOLD;

    #[test]
    fn default_hold_is_two_and_a_half_seconds() {
        assert_eq!(DEFAULT_VOLUME_OSD_HOLD, Duration::from_millis(2500));
    }

    #[test]
    fn duplicate_firmware_reports_do_not_extend_hold() {
        let start = Instant::now();
        let mut previous = None;
        assert!(is_new_volume_dial_action(&mut previous, 20, start, HOLD));
        for milliseconds in [500, 1600, 2400] {
            assert!(!is_new_volume_dial_action(&mut previous, 20, start + Duration::from_millis(milliseconds), HOLD));
        }
    }

    #[test]
    fn volume_changes_rearm_timer() {
        let start = Instant::now();
        let mut previous = None;
        assert!(is_new_volume_dial_action(&mut previous, 20, start, HOLD));
        assert!(is_new_volume_dial_action(&mut previous, 21, start + Duration::from_millis(80), HOLD));
        assert!(is_new_volume_dial_action(&mut previous, 22, start + Duration::from_millis(150), HOLD));
    }

    #[test]
    fn same_level_after_silence_is_new_dial_action() {
        let start = Instant::now();
        let mut previous = None;
        assert!(is_new_volume_dial_action(&mut previous, 20, start, HOLD));
        assert!(!is_new_volume_dial_action(&mut previous, 20, start + Duration::from_millis(200), HOLD));
        assert!(is_new_volume_dial_action(&mut previous, 20, start + Duration::from_millis(2800), HOLD));
    }

    #[test]
    fn quiet_interval_follows_the_configured_hold() {
        let start = Instant::now();
        for (hold_ms, repeat_at_ms, expect_new) in [(1000, 900, false), (1000, 1100, true), (5000, 4900, false), (5000, 5100, true)] {
            let hold = Duration::from_millis(hold_ms);
            let mut previous = None;
            assert!(is_new_volume_dial_action(&mut previous, 20, start, hold));
            assert_eq!(
                is_new_volume_dial_action(&mut previous, 20, start + Duration::from_millis(repeat_at_ms), hold),
                expect_new,
                "hold {hold_ms} ms, repeat after {repeat_at_ms} ms"
            );
        }
    }

    #[test]
    fn configured_hold_is_kept_within_sane_bounds() {
        assert_eq!(clamp_volume_osd_hold(Duration::ZERO), Duration::from_millis(500));
        assert_eq!(clamp_volume_osd_hold(Duration::from_millis(1500)), Duration::from_millis(1500));
        assert_eq!(clamp_volume_osd_hold(Duration::from_secs(60)), Duration::from_secs(10));
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32, s: u32) -> chrono::DateTime<Local> {
        Local.with_ymd_and_hms(2026, 10, 30, h, m, s).single().expect("valid local time")
    }

    /// Bounding box (min_x, min_y, max_x, max_y) of the lit pixels.
    fn bounds(b: &Bitmap) -> Option<(usize, usize, usize, usize)> {
        let mut r: Option<(usize, usize, usize, usize)> = None;
        for y in 0..b.h {
            for x in 0..b.w {
                if b.data[y * b.w + x] {
                    r = Some(match r {
                        None => (x, y, x, y),
                        Some((a, bb, c, d)) => (a.min(x), bb.min(y), c.max(x), d.max(y)),
                    });
                }
            }
        }
        r
    }

    const STYLES: [ClockStyle; 12] = [
        ClockStyle::DigitalOriginal,
        ClockStyle::DigitalBold,
        ClockStyle::AnalogRound,
        ClockStyle::AnalogSquare,
        ClockStyle::CasioF91W,
        ClockStyle::Design(designs::Design::CleanDigital),
        ClockStyle::Design(designs::Design::BigBold),
        ClockStyle::Design(designs::Design::SplitTech),
        ClockStyle::Design(designs::Design::RightCalendar),
        ClockStyle::Design(designs::Design::ModernAnalog),
        ClockStyle::Design(designs::Design::ModernSquare),
        ClockStyle::Design(designs::Design::Segment),
    ];

    #[test]
    fn a_thumbnail_is_the_screen_the_oled_shows() {
        let texter = TextRenderer::new_pixel_operator();
        for style in STYLES {
            let thumb = clock_thumbnail(&texter, style, false, false);
            let screen = render_clock_screen(&texter, 128, 64, style, false, false, false, thumbnail_time(), (0, 0));
            assert_eq!(thumb, screen, "{style:?}");
        }
        // The Casio thumbnail is the real Casio face (it used to be a drawing that did not match the device).
        let casio = clock_thumbnail(&texter, ClockStyle::CasioF91W, false, false);
        assert_eq!(casio, casio::render(thumbnail_time(), false, false));
    }

    #[test]
    fn designs_are_centred_vertically() {
        let texter = TextRenderer::new_pixel_operator();
        for d in [designs::Design::CleanDigital, designs::Design::SplitTech, designs::Design::ModernAnalog] {
            let screen = render_clock_screen(&texter, 128, 64, ClockStyle::Design(d), false, false, false, at(10, 8, 9), (0, 0));
            let (_, y0, _, y1) = bounds(&screen).unwrap();
            assert!(((y0 + y1) as f32 / 2.0 - 31.5).abs() <= 1.5, "{d:?}: rows {y0}..{y1}");
        }
    }

    #[test]
    fn every_clock_style_renders_a_full_screen_with_lit_pixels() {
        let texter = TextRenderer::new_pixel_operator();
        for style in STYLES {
            for twelve in [false, true] {
                let screen = render_clock_screen(&texter, 128, 64, style, twelve, false, false, at(15, 47, 33), (0, 0));
                assert_eq!((screen.w, screen.h), (128, 64), "{style:?}");
                assert!(bounds(&screen).is_some(), "{style:?} 12h={twelve} drew nothing");
            }
        }
    }

    #[test]
    fn different_clock_styles_look_different() {
        let texter = TextRenderer::new_pixel_operator();
        let shots: Vec<Bitmap> =
            STYLES.iter().map(|s| render_clock_screen(&texter, 128, 64, *s, false, false, false, at(15, 47, 33), (0, 0))).collect();
        for i in 0..shots.len() {
            for j in i + 1..shots.len() {
                assert!(shots[i] != shots[j], "{:?} and {:?} render identically", STYLES[i], STYLES[j]);
            }
        }
    }

    #[test]
    fn the_clock_changes_with_the_time() {
        let texter = TextRenderer::new_pixel_operator();
        for style in STYLES {
            let a = render_clock_screen(&texter, 128, 64, style, false, false, false, at(15, 47, 33), (0, 0));
            // Segment shows hours and minutes only.
            let later = if style == ClockStyle::Design(designs::Design::Segment) { at(15, 48, 33) } else { at(15, 47, 34) };
            let b = render_clock_screen(&texter, 128, 64, style, false, false, false, later, (0, 0));
            assert!(a != b, "{style:?} does not change with the time");
        }
    }

    #[test]
    fn digital_clocks_are_centred_and_follow_the_burn_in_offset() {
        let texter = TextRenderer::new_pixel_operator();
        for style in [ClockStyle::DigitalOriginal, ClockStyle::AnalogRound] {
            let plain = render_clock_screen(&texter, 128, 64, style, false, false, false, at(10, 8, 9), (0, 0));
            let (x0, y0, x1, y1) = bounds(&plain).unwrap();
            let centre = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
            assert!((centre.0 - 63.5).abs() <= 4.0, "{style:?} horizontal centre {centre:?}");
            assert!((centre.1 - 31.5).abs() <= 8.0, "{style:?} vertical centre {centre:?}");
            let moved = render_clock_screen(&texter, 128, 64, style, false, false, false, at(10, 8, 9), (5, 2));
            let (mx0, my0, mx1, my1) = bounds(&moved).unwrap();
            assert_eq!((mx0, my0, mx1, my1), (x0 + 5, y0 + 2, x1 + 5, y1 + 2), "{style:?} offset");
        }
    }

    fn solid(w: usize, h: usize, delay_ms: u64) -> Frame {
        Frame { bitmap: Arc::new(Bitmap::new(w, h, true)), delay: Some(Duration::from_millis(delay_ms)) }
    }

    #[test]
    fn gif_preview_centres_frames_and_advances_by_their_delays() {
        assert!(GifPreview::new(vec![]).is_none());
        let mut gif = GifPreview::new(vec![solid(10, 6, 100), solid(20, 8, 250)]).unwrap();
        let t0 = Instant::now();
        let first = gif.screen(t0, 128, 64);
        assert_eq!(bounds(&first), Some((59, 29, 68, 34)), "first frame is centred");
        assert_eq!(bounds(&gif.screen(t0 + Duration::from_millis(99), 128, 64)), Some((59, 29, 68, 34)));
        let second = gif.screen(t0 + Duration::from_millis(100), 128, 64);
        assert_eq!(bounds(&second), Some((54, 28, 73, 35)), "second frame after its predecessor's delay");
        assert_eq!(bounds(&gif.screen(t0 + Duration::from_millis(349), 128, 64)), Some((54, 28, 73, 35)));
        assert_eq!(bounds(&gif.screen(t0 + Duration::from_millis(350), 128, 64)), Some((59, 29, 68, 34)), "wraps around");
    }
}

#[cfg(test)]
mod animation_tests {
    use super::*;

    fn frames(n: usize) -> Vec<Frame> {
        (0..n).map(|_| Frame { bitmap: Arc::new(Bitmap::new(2, 2, false)), delay: Some(Duration::from_millis(100)) }).collect()
    }

    fn state(now: Instant) -> AnimState {
        AnimState { ticks: 0, next_update: now, timing_initialized: false }
    }

    #[test]
    fn a_repeating_animation_wraps_around() {
        let f = frames(3);
        let t0 = Instant::now();
        let mut s = state(t0);
        update_animation_timing(&mut s, &f, t0, true);
        let mut seen = vec![s.ticks];
        for i in 1..=4u64 {
            update_animation_timing(&mut s, &f, t0 + Duration::from_millis(100 * i + 1), true);
            seen.push(s.ticks);
        }
        assert_eq!(seen, [0, 1, 2, 0, 1]);
    }

    #[test]
    fn a_play_once_animation_holds_its_last_frame() {
        let f = frames(3);
        let t0 = Instant::now();
        let mut s = state(t0);
        update_animation_timing(&mut s, &f, t0, false);
        for i in 1..=10u64 {
            update_animation_timing(&mut s, &f, t0 + Duration::from_millis(100 * i + 1), false);
        }
        assert_eq!(s.ticks, 2, "stays on the last frame");
        // Even a long time later it does not wrap.
        update_animation_timing(&mut s, &f, t0 + Duration::from_secs(600), false);
        assert_eq!(s.ticks, 2);
    }

    #[test]
    fn an_empty_animation_is_ignored() {
        let t0 = Instant::now();
        let mut s = state(t0);
        update_animation_timing(&mut s, &[], t0, false);
        assert_eq!(s.ticks, 0);
    }

    /// Frame changes of a two-frame loop with `delay_ms` per frame, rendered every 33.3 ms for `seconds`.
    fn changes_in(seconds: u64, delay_ms: u64) -> u64 {
        let f: Vec<Frame> = (0..2)
            .map(|_| Frame { bitmap: Arc::new(Bitmap::new(2, 2, false)), delay: Some(Duration::from_millis(delay_ms)) })
            .collect();
        let t0 = Instant::now();
        let mut s = state(t0);
        let mut changes = 0;
        let mut last = 0;
        // Render ticks of the 30 fps loop, in microseconds.
        for tick in 0..(seconds * 30) {
            let now = t0 + Duration::from_micros(tick * 33_333);
            update_animation_timing(&mut s, &f, now, true);
            if s.ticks != last {
                changes += 1;
                last = s.ticks;
            }
        }
        changes
    }

    #[test]
    fn delays_between_render_ticks_are_kept_on_average() {
        // 40 ms per frame = 25 frames per second. Counting from the render tick that noticed the frame made
        // this 15 per second (67 ms per frame).
        let n = changes_in(10, 40);
        assert!((245..=255).contains(&n), "25 fps over 10 s should change ~250 times, changed {n}");
        // 50 ms (a very common GIF speed) = 20 per second.
        let n = changes_in(10, 50);
        assert!((195..=205).contains(&n), "20 fps over 10 s should change ~200 times, changed {n}");
        // 100 ms is exactly three ticks.
        let n = changes_in(10, 100);
        assert!((98..=102).contains(&n), "10 fps over 10 s should change ~100 times, changed {n}");
    }

    #[test]
    fn frames_faster_than_the_render_loop_do_not_burst() {
        // 10 ms frames cannot be shown at 30 fps: one change per tick at most (the first tick only starts the
        // clock), never several at once.
        let n = changes_in(10, 10);
        assert_eq!(n, 299, "one change per render tick, no catch-up");
    }

    #[test]
    fn a_stall_is_not_followed_by_a_burst() {
        let f = frames(4); // 100 ms each
        let t0 = Instant::now();
        let mut s = state(t0);
        update_animation_timing(&mut s, &f, t0, true);
        // The render loop stalls for 5 s (volume screen, USB hiccup) ...
        let after = t0 + Duration::from_secs(5);
        update_animation_timing(&mut s, &f, after, true);
        assert_eq!(s.ticks, 1);
        // ... and the next ticks keep that frame for its whole delay instead of rushing on.
        update_animation_timing(&mut s, &f, after + Duration::from_millis(33), true);
        update_animation_timing(&mut s, &f, after + Duration::from_millis(66), true);
        assert_eq!(s.ticks, 1, "the next frame is due a full delay after the stall");
        update_animation_timing(&mut s, &f, after + Duration::from_millis(101), true);
        assert_eq!(s.ticks, 2);
    }

    #[test]
    fn next_due_counts_from_the_due_time_unless_the_loop_is_a_frame_behind() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        // A tick that is 27 ms late still keeps the schedule: the next frame stays due 40 ms after the previous one.
        assert_eq!(next_due(t0, ms(40), t0 + ms(27)), t0 + ms(40));
        // 40 ms behind (or more): restart from now.
        assert_eq!(next_due(t0, ms(40), t0 + ms(500)), t0 + ms(540));
        assert_eq!(next_due(t0, ms(40), t0 + ms(40)), t0 + ms(80));
    }
}

#[cfg(test)]
mod missing_glyph_tests {
    use super::*;

    #[test]
    fn turkish_letters_without_a_glyph_are_drawn_as_plain_letters() {
        let font = TextRenderer::new_pixel_operator();
        // The bundled font has no ş Ş ğ Ğ İ (it would draw boxes) ...
        for c in ['ş', 'Ş', 'ğ', 'Ğ', 'İ'] {
            assert_eq!(font.font.glyph(c).id().0, 0, "{c} unexpectedly exists in the font: the fallback is not needed");
        }
        // ... so the plain shapes are used instead,
        assert_eq!(font.render_lines("Şarkı Doğa İş"), font.render_lines("Sarkı Doga Is"));
        assert_eq!(font.render_lines("ŞşĞğİ"), font.render_lines("SsGgI"));
        // while letters the font has stay as they are.
        assert_ne!(font.render_lines("ı"), font.render_lines("i"));
        assert_eq!(font.render_lines("çöü ÇÖÜ").len(), 1);
    }

    #[test]
    fn text_without_such_letters_is_not_copied() {
        let font = TextRenderer::new_pixel_operator();
        assert!(matches!(font.without_missing_letters("Hello 12:34"), Cow::Borrowed(_)));
        assert!(matches!(font.without_missing_letters("Şarkı"), Cow::Owned(_)));
    }
}

#[cfg(test)]
mod clock_cache_tests {
    use super::*;

    fn key(second: i64) -> ClockKey {
        (ClockStyle::DigitalOriginal, false, false, false, second)
    }

    #[test]
    fn a_clock_is_drawn_once_per_second_not_once_per_frame() {
        let mut cache = None;
        let mut renders = 0;
        for _frame in 0..30 {
            cached_clock(&mut cache, key(100), || {
                renders += 1;
                Bitmap::new(4, 4, false)
            });
        }
        assert_eq!(renders, 1, "30 frames of the same second share one bitmap");
        cached_clock(&mut cache, key(101), || {
            renders += 1;
            Bitmap::new(4, 4, true)
        });
        assert_eq!(renders, 2, "the next second is drawn again");
    }

    #[test]
    fn a_changed_setting_is_never_served_from_the_cache() {
        let mut cache = None;
        let first = cached_clock(&mut cache, key(5), || Bitmap::new(2, 2, false)).clone();
        let other = (ClockStyle::AnalogRound, false, false, false, 5);
        let second = cached_clock(&mut cache, other, || Bitmap::new(3, 3, true)).clone();
        assert_ne!(first, second);
        let twelve = (ClockStyle::AnalogRound, true, false, false, 5);
        let third = cached_clock(&mut cache, twelve, || Bitmap::new(5, 5, false)).clone();
        assert_eq!((third.w, third.h), (5, 5));
    }

    #[test]
    fn the_cached_bitmap_is_what_a_fresh_render_would_give() {
        let texter = TextRenderer::new_pixel_operator();
        let now = Local::now();
        let fresh = render_clock_bitmap(&texter, ClockStyle::DigitalBold, false, false, false, now);
        let mut cache = None;
        let key = (ClockStyle::DigitalBold, false, false, false, now.timestamp());
        let cached = cached_clock(&mut cache, key, || render_clock_bitmap(&texter, ClockStyle::DigitalBold, false, false, false, now));
        assert_eq!(*cached, fresh);
        // Placing a cached bitmap is the same as drawing the clock directly.
        let mut a = Bitmap::new(128, 64, false);
        let mut b = Bitmap::new(128, 64, false);
        blit_clock(&mut a, &texter, ClockStyle::DigitalBold, false, false, false, now, (3, 1), (1, 0));
        place_clock(&mut b, &texter, ClockStyle::DigitalBold, false, cached, (3, 1), (1, 0));
        assert_eq!(a, b);
    }
}

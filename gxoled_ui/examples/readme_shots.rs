//! Renders the pictures of the README with the application's own drawing code: the settings window pages (this
//! crate) and what the OLED shows (`gxoled_draw`, `gxoled_studio`). `tools/make_readme_images.py` runs it and turns
//! the raw output into PNG and GIF files; see `docs/images/gallery/README.md`.
//!
//! ```text
//! cargo run --release -p gxoled_ui --example readme_shots -- <out-dir> [<go-frames-dir>]
//! ```
//!
//! Output (all raw, so no image encoder is needed here):
//! - `ui/<name>.rgba` — frames of the settings window, RGBA8, one after the other; listed in `ui/manifest.tsv` as
//!   `name  width  height  frames  delay_ms`;
//! - `oled/<name>.bits` — 128 × 64 OLED frames, one byte per pixel (0 / 1); listed in `oled/manifest.tsv` as
//!   `name  frames  delay_ms`.
//!
//! `<go-frames-dir>` may hold raw frames of the Go helper (`<animation>.raw`, 1,024 bytes per frame, MSB first) for
//! the OLED mirror of the Animations page.
//!
//! The model of each page is filled the way the application fills it for a default settings file (see
//! `gxoled_app/src/modern_ui.rs`, `snapshot` and `thumbnails`); the window frame of Windows is not part of it.

use gxoled_draw::{
    ClockStyle, TextRenderer,
    battery::{Batteries, Headset},
    designs::Design,
    media::{self, MediaFrame, MediaKind, MediaStyle},
    monitor::{self, HwStats, MonitorStyle},
};
use gxoled_lib::Bitmap;
use gxoled_ui::{
    Ui, ids,
    model::{Image, Lang, Page, StudioModel, UiModel},
    theme::ThemeId,
    studio_bind,
};
use std::{fmt::Write as _, fs, io::Write as _, path::Path, path::PathBuf};

const W: u32 = 1240;
const H: u32 = 860;

/// The animations of the Animations page, in the application's order (`GoAnimation::BUILTIN`).
const ANIMATIONS: [&str; 19] = [
    "Matrix Rain",
    "Hyperspace",
    "Star Wars Intro",
    "Game of Life",
    "Hacker Code",
    "Fire",
    "Snowfall",
    "Pong",
    "Bounce",
    "Fireworks",
    "Snake",
    "Breakout",
    "Falling Blocks",
    "Plasma",
    "3D Wireframe",
    "Rain",
    "Lava Lamp",
    "Maze",
    "Aquarium",
];

/// Gallery id → the clock style it draws (`ids::CLOCK_STYLES` order).
fn clock_style(id: u32) -> ClockStyle {
    match id {
        ids::STYLE_DIGITAL => ClockStyle::DigitalOriginal,
        ids::STYLE_DIGITAL_BOLD => ClockStyle::DigitalBold,
        ids::STYLE_BIG_BOLD => ClockStyle::Design(Design::BigBold),
        ids::STYLE_SEGMENT => ClockStyle::Design(Design::Segment),
        ids::STYLE_CASIO => ClockStyle::CasioF91W,
        ids::STYLE_ANALOG_ROUND => ClockStyle::AnalogRound,
        ids::STYLE_ANALOG_SQUARE => ClockStyle::AnalogSquare,
        ids::STYLE_MODERN_ANALOG => ClockStyle::Design(Design::ModernAnalog),
        ids::STYLE_MODERN_SQUARE => ClockStyle::Design(Design::ModernSquare),
        ids::STYLE_CLEAN => ClockStyle::Design(Design::CleanDigital),
        ids::STYLE_SPLIT => ClockStyle::Design(Design::SplitTech),
        _ => ClockStyle::Design(Design::RightCalendar),
    }
}

/// File-name stem of a clock style.
fn clock_slug(id: u32) -> &'static str {
    match id {
        ids::STYLE_DIGITAL => "digital-standard",
        ids::STYLE_DIGITAL_BOLD => "digital-big",
        ids::STYLE_BIG_BOLD => "monochrome-bold",
        ids::STYLE_SEGMENT => "segment",
        ids::STYLE_CASIO => "casio-digital-dial",
        ids::STYLE_ANALOG_ROUND => "analog-round",
        ids::STYLE_ANALOG_SQUARE => "analog-square",
        ids::STYLE_MODERN_ANALOG => "modern-round",
        ids::STYLE_MODERN_SQUARE => "modern-square",
        ids::STYLE_CLEAN => "clean-digital",
        ids::STYLE_SPLIT => "left-calendar",
        _ => "right-calendar",
    }
}

fn bits(b: &Bitmap) -> Vec<bool> {
    let mut px = vec![false; 128 * 64];
    for y in 0..b.h.min(64) {
        for x in 0..b.w.min(128) {
            px[y * 128 + x] = b.data[y * b.w + x];
        }
    }
    px
}

fn clock_at(texter: &TextRenderer, id: u32, seconds: i64, turkish: bool) -> Vec<bool> {
    let now = gxoled_draw::thumbnail_time() + chrono::TimeDelta::seconds(seconds);
    bits(&gxoled_draw::render_clock_screen(texter, 128, 64, clock_style(id), false, false, turkish, now, (0, 0)))
}

fn track(position_ms: u64, elapsed_ms: u64) -> MediaFrame {
    MediaFrame {
        title: "Midnight City".into(),
        artist: "M83".into(),
        kind: MediaKind::Music,
        position_ms: Some(position_ms),
        duration_ms: Some(215_000),
        playing: true,
        elapsed_ms,
    }
}

fn stats(t: f32) -> HwStats {
    HwStats {
        cpu_load: Some(38.0 + 9.0 * (t * 0.9).sin()),
        cpu_temp: Some(56.0),
        gpu_load: Some(84.0 + 6.0 * (t * 0.6).cos()),
        gpu_temp: Some(62.0),
        ram_used_gb: Some(18.4),
        ram_total_gb: Some(32.0),
        ram_load: Some(57.0),
        fps: Some(144.0),
        show_fps: true,
        cpu_history: (0..61).map(|i| 35.0 + 18.0 * ((i as f32 + t * 4.0) / 5.0).sin()).collect(),
        gpu_history: (0..61).map(|i| 62.0 + 25.0 * ((i as f32 + t * 4.0) / 7.0).cos()).collect(),
    }
}

/// The previews of the Clock, Media and System Monitor galleries (`thumbnails` in `modern_ui.rs`).
fn thumbnails(texter: &TextRenderer, turkish: bool) -> Vec<(u32, Vec<bool>)> {
    let mut out: Vec<(u32, Vec<bool>)> = ids::CLOCK_STYLES
        .iter()
        .map(|id| (*id, bits(&gxoled_draw::clock_thumbnail(texter, clock_style(*id), false, turkish))))
        .collect();
    let t = track(84_000, 0);
    let mut classic = Bitmap::new(128, 64, false);
    let mut y = 12isize;
    for line in texter.render_lines(&format!("{}\n{}", t.title, t.artist)) {
        classic.blit(&line, (128 - line.w as isize) / 2, y, false);
        y += texter.line_height() as isize;
    }
    out.push((ids::MEDIA_STYLE_BASE, bits(&classic)));
    out.push((ids::MEDIA_STYLE_BASE + 1, bits(&media::render(MediaStyle::ModernCard, &t))));
    out.push((ids::MEDIA_STYLE_BASE + 2, bits(&media::render(MediaStyle::CenteredStudio, &t))));
    for (i, style) in [MonitorStyle::ThreeColumn, MonitorStyle::MeterBars, MonitorStyle::CompactSplit, MonitorStyle::History]
        .into_iter()
        .enumerate()
    {
        out.push((ids::MONITOR_STYLE_BASE + i as u32, bits(&monitor::render(style, &stats(0.0)))));
    }
    out
}

/// What the application checks for a default settings file, with `clock` as the clock style.
fn default_checked(clock: u32, lang: Lang, theme: ThemeId) -> Vec<u32> {
    let mut v = vec![
        ids::MODE_TRAY,
        clock,
        ids::MEDIA_STYLE_BASE + 2, // Centered Studio
        ids::TIME_24,
        ids::SHIFT_HIGH,
        ids::BURN_OFF,
        ids::NOTIFY_NOTIFY,
        ids::BATTERY_OFF,
        ids::BATTERY_SECS_BASE + 3, // 5 s
        ids::AUDIO_SOURCE_AUTO,
        ids::QUIT_SCREENSAVER,
        ids::VOLUME_HOLD_BASE + 3, // 2.5 s
        if lang == Lang::Tr { ids::LANG_TR } else { ids::LANG_EN },
        theme.id(),
        ids::IDLE,
        ids::MEDIA,
        ids::VISUALIZER,
        // Widget chips of the default settings (`widgets::ui::checked_ids`).
        ids::SCREEN_SCALE_BASE,
        ids::SCREEN_DITHER_BASE,
        ids::SCREEN_DISPLAY_PRIMARY,
        ids::SCREEN_FPS_BASE + 2, // 30 fps
        ids::WEBCAM_SCALE_BASE + 1,
        ids::WEBCAM_DITHER_BASE,
        ids::WEBCAM_CAMERA_BASE,
        ids::WEBCAM_MIRROR,
        ids::WEBCAM_AUTO_LEVELS,
        ids::MONITOR_STYLE_BASE,
        ids::MONITOR_FPS,
        ids::MONITOR_SRC_HWINFO,
        ids::MONITOR_SRC_AIDA64,
        ids::MONITOR_SRC_LHM,
        ids::MONITOR_SRC_RTSS,
        ids::MONITOR_SRC_CORETEMP,
        ids::CALC_CAPTURE,
    ];
    v.extend(studio_bind::checked_ids(&sample_settings()));
    v.sort_unstable();
    v
}

fn sample_settings() -> gxoled_studio::Settings {
    gxoled_studio::Settings { fit: gxoled_studio::Fit::Cover, ..gxoled_studio::Settings::default() }
}

/// The sample GIF of GIF Studio, opened as the application opens it.
fn sample_studio() -> gxoled_studio::Studio {
    let bytes = include_bytes!("../../gxoled_app/assets/sample-space-cat.gif");
    let source = gxoled_studio::Source::decode(bytes).expect("the sample GIF decodes");
    gxoled_studio::Studio::from_source(PathBuf::from("sample-space-cat.gif"), source, sample_settings(), (128, 64))
}

fn qr_image() -> Option<Image> {
    let img = image::load_from_memory(include_bytes!("../../gxoled_app/assets/donation-usdt-tron.png")).ok()?.to_rgba8();
    Some(Image { w: img.width(), h: img.height(), rgba: img.into_raw() })
}

/// `frame` with the battery indicator drawn over it, as the render thread draws it over every screen (v1.1.0).
fn with_batteries(frame: &[bool], batteries: &Batteries) -> Vec<bool> {
    let mut screen = Bitmap::new(128, 64, false);
    for (i, lit) in frame.iter().enumerate() {
        screen.data.set(i, *lit);
    }
    for (part, x, y) in gxoled_draw::battery::render(batteries, 128) {
        screen.blit(&part, x, y, true);
    }
    bits(&screen)
}

/// Raw frames of the Go helper (1,024 bytes each, MSB first).
fn go_frames(dir: Option<&Path>, name: &str) -> Vec<Vec<bool>> {
    let Some(data) = dir.and_then(|d| fs::read(d.join(format!("{name}.raw"))).ok()) else { return Vec::new() };
    data.chunks_exact(1024).map(|f| (0..128 * 64).map(|i| f[i / 8] & (0x80 >> (i % 8)) != 0).collect()).collect()
}

struct Out {
    dir: PathBuf,
    ui_manifest: String,
    oled_manifest: String,
}

impl Out {
    fn ui(&mut self, name: &str, frames: &[Vec<u8>], delay_ms: u32) {
        let mut f = fs::File::create(self.dir.join("ui").join(format!("{name}.rgba"))).unwrap();
        for frame in frames {
            f.write_all(frame).unwrap();
        }
        writeln!(self.ui_manifest, "{name}\t{W}\t{H}\t{}\t{delay_ms}", frames.len()).unwrap();
    }

    fn oled(&mut self, name: &str, frames: &[Vec<bool>], delay_ms: u32) {
        let mut f = fs::File::create(self.dir.join("oled").join(format!("{name}.bits"))).unwrap();
        for frame in frames {
            f.write_all(&frame.iter().map(|p| *p as u8).collect::<Vec<u8>>()).unwrap();
        }
        writeln!(self.oled_manifest, "{name}\t{}\t{delay_ms}", frames.len()).unwrap();
    }
}

/// One page of the settings window, rendered once per OLED frame.
fn page_frames(ui: &mut Ui, model: UiModel, scroll: f32, oled: &[Vec<bool>], studio: Option<&[(Image, Vec<bool>)]>) -> Vec<Vec<u8>> {
    ui.model = model;
    ui.invalidate();
    let _ = ui.frame();
    ui.scroll_by(-10_000.0);
    ui.scroll_by(scroll);
    let mut out = Vec::new();
    let steps = studio.map_or(oled.len(), |s| s.len()).max(1);
    for i in 0..steps {
        if let Some(frames) = studio {
            let (source, mono) = &frames[i % frames.len()];
            ui.model.studio.source = Some(source.clone());
            ui.model.studio.mono = mono.clone();
            ui.model.studio.mono_w = 128;
            ui.model.studio.mono_h = 64;
            ui.model.oled = mono.clone();
        } else if !oled.is_empty() {
            ui.model.oled = oled[i % oled.len()].clone();
        }
        ui.invalidate();
        let frame = ui.frame().expect("a frame");
        assert_eq!((frame.width, frame.height), (W, H));
        out.push(frame.rgba.to_vec());
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(args.get(1).expect("usage: readme_shots <out-dir> [<go-frames-dir>]"));
    let go_dir = args.get(2).map(PathBuf::from);
    fs::create_dir_all(dir.join("ui")).unwrap();
    fs::create_dir_all(dir.join("oled")).unwrap();
    let mut out = Out { dir: dir.clone(), ui_manifest: String::new(), oled_manifest: String::new() };
    let texter = TextRenderer::new_pixel_operator();
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));

    // ── What the OLED shows ──
    for id in ids::CLOCK_STYLES {
        let frames: Vec<Vec<bool>> = (0..4).map(|s| clock_at(&texter, id, s, false)).collect();
        out.oled(&format!("clock-{}", clock_slug(id)), &frames, 1000);
    }
    let media: Vec<(&str, Option<MediaStyle>)> =
        vec![("media-classic", None), ("media-modern-card", Some(MediaStyle::ModernCard)), ("media-centered-studio", Some(MediaStyle::CenteredStudio))];
    let classic = thumbnails(&texter, false)[ids::CLOCK_STYLES.len()].1.clone();
    for (name, style) in media {
        let frames: Vec<Vec<bool>> = (0..40u64)
            .map(|i| match style {
                Some(s) => bits(&media::render(s, &track(84_000 + i * 100, i * 100))),
                None => classic.clone(),
            })
            .collect();
        out.oled(name, &frames, 100);
    }
    for (name, style) in [
        ("monitor-three-columns", MonitorStyle::ThreeColumn),
        ("monitor-meter-bars", MonitorStyle::MeterBars),
        ("monitor-compact-split", MonitorStyle::CompactSplit),
        ("monitor-history", MonitorStyle::History),
    ] {
        let frames: Vec<Vec<bool>> = (0..4).map(|i| bits(&monitor::render(style, &stats(i as f32)))).collect();
        out.oled(name, &frames, 1000);
    }
    let mut calc = gxoled_draw::calc::Calculator::new();
    let mut calc_frames = vec![bits(&calc.render(false))];
    for key in "(128+40)*2=".chars() {
        calc.press(gxoled_draw::calc::Key::from_char(key).unwrap());
        calc_frames.push(bits(&calc.render(false)));
    }
    out.oled("calculator", &calc_frames, 400);
    let mut meter = gxoled_draw::volume::Meter::new();
    let volume: Vec<Vec<bool>> = (0..75)
        .map(|i| {
            let t = i as f32 * 0.04;
            let beat = if i % 12 < 2 { 1.0 } else { 0.0 };
            let peaks = [0.25 + 0.35 * (t * 7.0).sin().abs() + 0.35 * beat, 0.2 + 0.3 * (t * 5.3).cos().abs() + 0.4 * beat];
            meter.update(&peaks, 0.04);
            let level = if i < 40 { 0.62 } else { 0.62 + (i - 40) as f32 * 0.005 };
            let view = gxoled_draw::volume::VolumeView { level: Some(level), muted: false, channels: meter.channels() };
            bits(&gxoled_draw::volume::render(&view, false))
        })
        .collect();
    out.oled("volume", &volume, 40);
    let mut studio = sample_studio();
    let plan = studio.plan();
    let mut studio_frames: Vec<(Image, Vec<bool>)> = Vec::new();
    let mut gif_frames = Vec::new();
    for step in &plan {
        let mono = studio.frame(step.index).expect("a frame");
        let (w, h, rgba) = studio.source().thumbnail(step.index, 256, 128).expect("a thumbnail");
        let mono = bits(&mono);
        gif_frames.push(mono.clone());
        studio_frames.push((Image { w, h, rgba }, mono));
    }
    let gif_delay = plan.first().map_or(80, |s| s.delay_ms);
    out.oled("gif-studio-sample", &gif_frames, gif_delay);
    // The battery indicator (v1.1.0): the headset (6 of 8) and the spare battery over a clock; the headset charging
    // over its cable and a half-full spare over an animation.
    let on_battery = Batteries { headset: Some(Headset::Battery(6)), spare: 8 };
    let charging = Batteries { headset: Some(Headset::CableCharging), spare: 4 };
    let indicator_clock: Vec<Vec<bool>> = (0..4).map(|s| with_batteries(&clock_at(&texter, ids::STYLE_DIGITAL, s, false), &on_battery)).collect();
    out.oled("battery-clock", &indicator_clock, 1000);
    let fireworks_raw = go_frames(go_dir.as_deref(), "fireworks");
    let indicator_anim: Vec<Vec<bool>> = if fireworks_raw.is_empty() {
        vec![with_batteries(&clock_at(&texter, ids::STYLE_ANALOG_ROUND, 0, false), &charging)]
    } else {
        fireworks_raw.iter().skip(40).take(60).map(|f| with_batteries(f, &charging)).collect()
    };
    out.oled("battery-animation", &indicator_anim, 33);

    // ── The settings window ──
    let mut ui = Ui::new();
    ui.set_size(W, H, 96.0);
    let thumbs = thumbnails(&texter, false);
    let base = |page: Page, clock: u32| UiModel {
        page,
        lang: Lang::En,
        theme: ThemeId::Dark,
        checked: default_checked(clock, Lang::En, ThemeId::Dark),
        profiles: ANIMATIONS.iter().map(|a| format!("{a} — Default")).collect(),
        connected: true,
        device_name: "SteelSeries Arctis Nova Pro Wireless".into(),
        version: version.clone(),
        thumbs: thumbs.clone(),
        qr: qr_image(),
        oled_live: true,
        ..UiModel::default()
    };
    let clock_id = ids::STYLE_BIG_BOLD;
    let clock_frames: Vec<Vec<bool>> = (0..8).map(|s| clock_at(&texter, clock_id, s, false)).collect();
    let still = |frames: &Vec<Vec<bool>>| vec![frames[0].clone()];

    // Scrolled to the end, so the theme gallery (v1.1.0) is whole.
    let general = page_frames(&mut ui, base(Page::General, clock_id), 10_000.0, &clock_frames, None);
    out.ui("general", &general, 1000);
    let clock = page_frames(&mut ui, base(Page::Clock, clock_id), 0.0, &clock_frames, None);
    out.ui("clock", &clock, 1000);

    let fireworks = go_frames(go_dir.as_deref(), "fireworks");
    let mut anim = base(Page::Animations, clock_id);
    anim.profile_selected = 9;
    anim.profile_running = Some(9);
    let anim_oled: Vec<Vec<bool>> = if fireworks.is_empty() { still(&clock_frames) } else { fireworks.iter().skip(20).step_by(2).take(40).cloned().collect() };
    let animations = page_frames(&mut ui, anim, 0.0, &anim_oled, None);
    out.ui("animations", &animations, 66);

    let mut gif = base(Page::GifStudio, clock_id);
    let mut studio_model: StudioModel = studio_bind::model(&studio, Lang::En, None);
    studio_model.playing = true;
    gif.studio = studio_model;
    let shown: Vec<(Image, Vec<bool>)> = studio_frames.iter().take(36).cloned().collect();
    let gif_page = page_frames(&mut ui, gif, 0.0, &[], Some(&shown));
    out.ui("gif-studio", &gif_page, gif_delay);

    let media_oled: Vec<Vec<bool>> = (0..20u64).map(|i| bits(&media::render(MediaStyle::CenteredStudio, &track(84_000 + i * 1000, i * 1000)))).collect();
    let media_page = page_frames(&mut ui, base(Page::Media, clock_id), 0.0, &media_oled, None);
    out.ui("media", &media_page, 500);

    let mut widgets = base(Page::Widgets, clock_id);
    widgets.checked.push(ids::WIDGET_MONITOR_ON);
    let monitor_oled: Vec<Vec<bool>> = (0..8).map(|i| bits(&monitor::render(MonitorStyle::ThreeColumn, &stats(i as f32)))).collect();
    let widgets_page = page_frames(&mut ui, widgets, 0.0, &monitor_oled, None);
    out.ui("widgets", &widgets_page, 1000);

    // Scrolled to the end: the connection icon, the battery indicator, brightness and the volume screen time.
    let display = page_frames(&mut ui, base(Page::Display, clock_id), 10_000.0, &clock_frames, None);
    out.ui("display", &display, 1000);
    let about = page_frames(&mut ui, base(Page::About, clock_id), 0.0, &still(&clock_frames), None);
    out.ui("about", &about, 1000);

    // One of the themes of v1.1.0, in Turkish: the Media page with the visualizer listening to an output chosen from
    // the list (the names are what a PC with SteelSeries Sonar shows).
    let mut themed = base(Page::Media, clock_id);
    themed.lang = Lang::Tr;
    themed.theme = ThemeId::Arctic;
    themed.checked = default_checked(clock_id, Lang::Tr, ThemeId::Arctic);
    themed.checked.retain(|id| *id != ids::AUDIO_SOURCE_AUTO);
    themed.checked.extend([ids::AUDIO_SOURCE_MANUAL, ids::AUDIO_OUTPUT_BASE + 3]);
    themed.thumbs = thumbnails(&texter, true);
    themed.profiles = ANIMATIONS.iter().map(|a| format!("{a} — Hazır")).collect();
    themed.audio_outputs = vec![
        ("Windows varsayılan çıkışı".into(), Some("Hoparlörler (Realtek(R) Audio)".into())),
        ("Hoparlörler (Realtek(R) Audio)".into(), Some("varsayılan".into())),
        ("SteelSeries Sonar - Gaming (SteelSeries Sonar Virtual Audio Device)".into(), None),
        ("SteelSeries Sonar - Media (SteelSeries Sonar Virtual Audio Device)".into(), None),
        ("SteelSeries Sonar - Chat (SteelSeries Sonar Virtual Audio Device)".into(), None),
    ];
    let themed_page = page_frames(&mut ui, themed, 0.0, &media_oled, None);
    out.ui("media-arctic-tr", &themed_page, 500);

    fs::write(dir.join("ui").join("manifest.tsv"), &out.ui_manifest).unwrap();
    fs::write(dir.join("oled").join("manifest.tsv"), &out.oled_manifest).unwrap();
    println!("{}", dir.display());
}

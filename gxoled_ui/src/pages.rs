//! The eight pages. Each page draws its left column and returns the y of its bottom edge;
//! the right column (live OLED etc.) is shared and drawn by `right_column`.

use crate::{
    chrome::{self, GAP, HEADER_H, PAD_L, PAD_R, SIDEBAR_W},
    ctx::{ButtonKind, Ctx},
    ids,
    model::{Lang, Page},
    scene::{HitKind, OverlayKind, Rect, Text},
    theme::{ThemeId, Tone},
};

/// Choices offered for "volume screen time", in milliseconds (same table as the application).
pub const VOLUME_HOLD_MS: [u32; 7] = [1000, 1500, 2000, 2500, 3000, 4000, 5000];
pub const VOLUME_HOLD_DEFAULT_MS: u32 = 2500;

/// How long a change shows the battery indicator, in seconds (same table as the application).
pub const BATTERY_SECS: [u8; 4] = [2, 3, 4, 5];

/// "2.5 s" / "2,5 sn"; with `with_default` the default choice gets a "(default)" suffix.
pub fn volume_label(ms: u32, lang: Lang, with_default: bool) -> String {
    let tr = lang == Lang::Tr;
    let secs = if ms % 1000 == 0 { format!("{}", ms / 1000) } else { format!("{}.{}", ms / 1000, (ms % 1000) / 100) };
    let secs = if tr { secs.replace('.', ",") } else { secs };
    let default = if with_default && ms == VOLUME_HOLD_DEFAULT_MS { if tr { " (varsayılan)" } else { " (default)" } } else { "" };
    format!("{secs} {}{default}", if tr { "sn" } else { "s" })
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub w: f32,
    pub h: f32,
    /// Left column.
    pub lx: f32,
    pub lw: f32,
    /// Right column.
    pub rx: f32,
    pub rw: f32,
    /// Top of the content area (below the header strip).
    pub top: f32,
}

impl Layout {
    /// Widest the page content is allowed to get; on a maximised window it is centred instead of stretched.
    pub const MAX_W: f32 = 1520.0;

    pub fn new(w: f32, h: f32) -> Self {
        let eff = w.min(Self::MAX_W);
        let off = (w - eff) / 2.0;
        let rw = (eff * 0.336).clamp(340.0, 520.0);
        let gap = if eff >= 1400.0 { 52.0 } else { 34.0 };
        let rx = off + eff - PAD_R - rw;
        let lx = off + SIDEBAR_W + PAD_L;
        let lw = (rx - gap - lx).max(300.0);
        Layout { w, h, lx, lw, rx, rw, top: HEADER_H }
    }

    pub fn two_cols(&self) -> bool {
        self.lw >= 560.0
    }

    /// Width of one card when a row holds two.
    pub fn half(&self) -> f32 {
        (self.lw - GAP) / 2.0
    }
}

pub struct Built {
    /// Bottom of the tallest column (content coordinates).
    pub bottom: f32,
}

pub fn build(c: &mut Ctx, l: &Layout) -> Built {
    let page = c.m.page;
    let (title, sub) = heading(c, page);
    let y = l.top + 32.0;
    let after = c.page_heading(l.lx, y, title, sub);
    let y0 = after + 30.0;
    let left_bottom = match page {
        Page::General => general(c, l, y0),
        Page::Clock => clock(c, l, y0),
        Page::Animations => animations(c, l, y0),
        Page::GifStudio => gif_studio(c, l, y0),
        Page::Display => display(c, l, y0),
        Page::Media => media(c, l, y0),
        Page::Widgets => widgets(c, l, y0),
        Page::About => about_left(c, l, y0),
    };
    let right_bottom = right_column(c, l, page);
    Built { bottom: left_bottom.max(right_bottom) }
}

fn heading<'a>(c: &Ctx<'a>, page: Page) -> (&'a str, &'a str) {
    match page {
        Page::General => (
            c.t("General Control", "Genel Kontrol"),
            c.t("Configure application behavior and appearance", "Uygulama davranışını ve görünümünü ayarlayın"),
        ),
        Page::Clock => (
            c.t("Clock Gallery", "Saat Galerisi"),
            c.t("Choose how the time appears on the OLED", "Saatin OLED'de nasıl görüneceğini seçin"),
        ),
        Page::Animations => (
            c.t("Animations", "Animasyonlar"),
            c.t("Run and manage 128×64 animation profiles", "128×64 animasyon profillerini çalıştırın ve yönetin"),
        ),
        Page::GifStudio => (
            c.t("GIF Studio", "GIF Studio"),
            c.t("Edit your GIFs and play them on the OLED", "GIF'lerinizi düzenleyin ve OLED'de oynatın"),
        ),
        Page::Display => (
            c.t("Display Control", "Ekran Kontrolü"),
            c.t("Brightness, burn-in protection and status icon", "Parlaklık, yanık izi koruması ve durum simgesi"),
        ),
        Page::Media => (
            c.t("Media", "Medya"),
            c.t("Show what is playing on the OLED", "Çalan müziği OLED'de gösterin"),
        ),
        Page::Widgets => (
            c.t("Widgets", "Eklentiler"),
            c.t("Mirror your screen or webcam on the OLED", "Ekranınızı veya webcam'inizi OLED'e yansıtın"),
        ),
        Page::About => (
            c.t("About", "Hakkında"),
            c.t("GxOled Advanced and its open-source credits", "GxOled Advanced ve açık kaynak katkıları"),
        ),
    }
}

// ───────────────────────── right column ─────────────────────────

fn right_column(c: &mut Ctx, l: &Layout, page: Page) -> f32 {
    let mut y = l.top + 36.0;
    if page == Page::About {
        let r = qr_card(c, l.rx, y, l.rw);
        let f = chrome::footer_chip(c, l.rx, r.bottom() + GAP, l.rw);
        return f.bottom();
    }
    let live = chrome::live_panel(c, l.rx, y, l.rw);
    y = live.bottom() + GAP;
    let card = if page == Page::General { chrome::settings_summary(c, l.rx, y, l.rw) } else { setup_card(c, l.rx, y, l.rw) };
    let f = chrome::footer_chip(c, l.rx, card.bottom() + GAP, l.rw);
    f.bottom()
}

fn label_of<'a>(c: &Ctx, table: &[(u32, &'a str)]) -> Option<&'a str> {
    table.iter().find(|(id, _)| c.checked(*id)).map(|(_, s)| *s)
}

/// "Current setup" summary shown under the live OLED on every page except General/About.
fn setup_card(c: &mut Ctx, x: f32, y: f32, w: f32) -> Rect {
    let rows = 4.0;
    let r = Rect::new(x, y, w, 24.0 + 35.0 + 12.0 + rows * 31.0 + 18.0);
    let _ = c.card(r, "sliders-horizontal", Tone::Orange, c.t("Current setup", "Mevcut ayarlar"));
    // Every style of the gallery (v0.8.0's designs showed "—" here until v1.0.0).
    let style = ids::CLOCK_STYLES.iter().find(|id| c.checked(**id)).map_or("—", |id| clock_style_name(c, *id));
    let time = label_of(
        c,
        &[(ids::TIME_OFF, c.t("Off", "Kapalı")), (ids::TIME_24, c.t("24-hour", "24 saat")), (ids::TIME_12, c.t("12-hour", "12 saat"))],
    )
    .unwrap_or("—");
    let widget = [
        (ids::WIDGET_SCREEN_ON, c.t("Screen Mirror", "Ekran yansıtma")),
        (ids::WIDGET_WEBCAM_ON, c.t("Webcam Mirror", "Webcam yansıtma")),
        (ids::WIDGET_MONITOR_ON, c.t("System Monitor", "Sistem izleyici")),
        (ids::WIDGET_CALC_ON, c.t("Calculator", "Hesap makinesi")),
        (ids::WIDGET_VOLUME_ON, c.t("Volume", "Ses seviyesi")),
    ]
    .into_iter()
    .find(|(id, _)| c.checked(*id));
    let anim = if let Some((_, name)) = widget {
        name.to_owned()
    } else {
        c.m.profile_running
            .and_then(|i| c.m.profiles.get(i).cloned())
            .unwrap_or_else(|| c.t("None (clock)", "Yok (saat)").to_owned())
    };
    let bright = match c.m.brightness {
        Some(v) => format!("{}%", v as u32 * 10),
        None => c.t("Device default", "Cihaz varsayılanı").to_owned(),
    };
    let mut ry = y + 24.0 + 35.0 + 12.0;
    let (x0, x1) = (x + 24.0, r.right() - 24.0);
    c.kv_row(x0, x1, ry, c.t("Clock style", "Saat tarzı"), style, true);
    ry += 31.0;
    c.kv_row(x0, x1, ry, c.t("Time display", "Saat gösterimi"), time, true);
    ry += 31.0;
    c.kv_row(x0, x1, ry, c.t("Animation", "Animasyon"), &anim, true);
    ry += 31.0;
    c.kv_row(x0, x1, ry, c.t("Brightness", "Parlaklık"), &bright, false);
    r
}

fn qr_card(c: &mut Ctx, x: f32, y: f32, w: f32) -> Rect {
    let p = c.p;
    let qr = (w - 96.0).min(260.0);
    let h = 24.0 + 35.0 + 18.0 + qr + 22.0 + 52.0 + 24.0;
    let r = Rect::new(x, y, w, h);
    let body = c.card(r, "coffee", Tone::Orange, c.t("Buy me a coffee", "Bana bir kahve ısmarla"));
    let qx = x + (w - qr) / 2.0;
    let qrect = Rect::new(qx, body - 2.0, qr, qr);
    c.sc.rect(qrect.inset(-8.0), 12.0, "#ffffff");
    if c.m.qr.is_some() {
        c.sc.overlay(qrect, OverlayKind::Qr, 0.0);
    }
    let cy = qrect.bottom() + 30.0;
    c.sc.text_mid(r.cx(), cy, "USDT · TRON (TRC20)", &Text::new(15.0, 600, p.text).mid());
    c.sc.text_mid(r.cx(), cy + 26.0, c.t("Scan the QR code to support the project.", "Projeyi desteklemek için QR kodu tarayın."), &Text::new(13.0, 400, p.text_muted).mid());
    r
}

// ───────────────────────── General ─────────────────────────

fn general(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    // App opening mode
    let rows_h = 3.0 * 44.0 + 2.0 * 14.0;
    let card = Rect::new(l.lx, y, l.lw, 79.0 + rows_h + 24.0);
    let mut ry = c.card(card, "layout-template", Tone::Orange, c.t("App Opening Mode", "Uygulama Açılış Modu"));
    let selected = c.t("Selected", "Seçili");
    let modes = [
        (ids::MODE_TRAY, c.t("Tray menu", "Tepsi menüsü"), c.t("Minimizes to system tray", "Sistem tepsisine küçülür")),
        (ids::MODE_WINDOW, c.t("Window", "Pencere"), c.t("Tray icon opens settings", "Tepsi simgesi ayarları açar")),
        (ids::MODE_HYBRID, c.t("Hybrid", "Karma"), c.t("Left = window, right = menu", "Sol = pencere, sağ = menü")),
    ];
    for (id, label, hint) in modes {
        c.radio_row_selected_hint(Rect::new(l.lx + 24.0, ry, l.lw - 48.0, 44.0), id, label, hint, selected);
        ry += 58.0;
    }
    let y = card.bottom() + GAP;

    let two = l.two_cols();
    let (hw, col2) = if two { (l.half(), l.lx + l.half() + GAP) } else { (l.lw, l.lx) };

    // Language (left) | When GxOled closes (right); Start with Windows under the language.
    let lang_card = Rect::new(l.lx, y, hw, 141.0);
    let by = c.card(lang_card, "globe", Tone::Indigo, "Language / Dil");
    let r1 = c.chip(l.lx + 24.0, by, 39.0, ids::LANG_EN, "English", None, 0.0);
    c.chip(r1.right() + 14.0, by, 39.0, ids::LANG_TR, "Türkçe", None, 0.0);

    let close_y = if two { y } else { lang_card.bottom() + GAP };
    let close = Rect::new(col2, close_y, hw, 79.0 + 33.0 + 8.5 + 33.0 + 20.0);
    let mut ry = c.card(close, "circle-x", Tone::Red, c.t("When GxOled Closes", "GxOled Kapanırken"));
    c.radio_row(Rect::new(col2 + 24.0, ry, hw - 48.0, 33.0), ids::QUIT_SCREENSAVER, c.t("Screensaver", "Ekran koruyucu"), None);
    ry += 41.5;
    c.radio_row(Rect::new(col2 + 24.0, ry, hw - 48.0, 33.0), ids::QUIT_STOCK_UI, c.t("SteelSeries stock UI", "SteelSeries varsayılanı"), None);

    let start_y = if two { lang_card.bottom() + GAP } else { close.bottom() + GAP };
    let start = Rect::new(l.lx, start_y, hw, 73.0);
    c.toggle_card(start, ids::STARTUP, "power", Tone::Green, c.t("Start with Windows", "Windows ile başlat"), c.t("Launch on system startup", "Sistem açılışında başlat"));

    // Theme gallery (v1.1.0, in the place of the classic window's switch), full width.
    themes(c, l, start.bottom().max(close.bottom()) + GAP)
}

/// The theme tiles of the General page; returns the bottom of the card.
fn themes(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let inner = l.lw - 48.0;
    let gap = 14.0;
    let cols = (((inner + gap) / (112.0 + gap)).floor() as usize).clamp(2, 4);
    let tile_w = (inner - gap * (cols as f32 - 1.0)) / cols as f32;
    let preview_h = (tile_w * 0.56).round();
    let label_h = 32.0;
    let rows = ThemeId::ALL.len().div_ceil(cols);
    let card = Rect::new(l.lx, y, l.lw, 79.0 + rows as f32 * (preview_h + label_h) + (rows as f32 - 1.0) * gap + 18.0);
    let by = c.card(card, "palette", Tone::Violet, c.t("Theme", "Tema"));
    for (i, theme) in ThemeId::ALL.into_iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let r = Rect::new(l.lx + 24.0 + col as f32 * (tile_w + gap), by + row as f32 * (preview_h + label_h + gap), tile_w, preview_h + label_h);
        let (en, tr) = theme.names();
        let name = c.t(en, tr);
        c.theme_tile(r, preview_h, theme.id(), name, theme.palette());
    }
    card.bottom()
}

// ───────────────────────── Clock ─────────────────────────

/// Small vector stand-ins for the five clock faces, drawn on a black "OLED" tile.
fn clock_face(c: &mut Ctx, kind: u32, r: Rect) {
    let white = "#ffffff";
    let (cx, cy) = (r.cx(), r.cy());
    let s = r.h;
    match kind {
        ids::STYLE_DIGITAL => {
            c.sc.text_mid(cx, cy, "10:08", &Text::new(s * 0.34, 500, white).mid().spaced(1.0));
        }
        ids::STYLE_DIGITAL_BOLD => {
            c.sc.text_mid(cx, cy, "10:08", &Text::new(s * 0.56, 700, white).mid());
        }
        ids::STYLE_ANALOG_ROUND => {
            let rad = s * 0.40;
            c.sc.ring(cx, cy, rad, white, 1.6);
            for i in 0..12 {
                let a = (i as f32) * std::f32::consts::TAU / 12.0;
                let (sn, cs) = a.sin_cos();
                c.sc.line(cx + sn * rad * 0.84, cy - cs * rad * 0.84, cx + sn * rad * 0.94, cy - cs * rad * 0.94, white, 1.2);
            }
            c.sc.line(cx, cy, cx + rad * 0.0, cy - rad * 0.62, white, 2.0);
            c.sc.line(cx, cy, cx + rad * 0.5, cy + rad * 0.2, white, 1.6);
        }
        ids::STYLE_ANALOG_SQUARE => {
            let side = s * 0.74;
            c.sc.rect_border(Rect::new(cx - side / 2.0, cy - side / 2.0, side, side), 6.0, "none", white, 1.6);
            for i in 0..4 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_2;
                let (sn, cs) = a.sin_cos();
                let h = side / 2.0;
                c.sc.line(cx + sn * h * 0.74, cy - cs * h * 0.74, cx + sn * h * 0.9, cy - cs * h * 0.9, white, 1.4);
            }
            c.sc.line(cx, cy, cx, cy - side * 0.32, white, 2.0);
            c.sc.line(cx, cy, cx + side * 0.26, cy + side * 0.1, white, 1.6);
        }
        ids::STYLE_CASIO => {
            let w = r.w * 0.72;
            let lcd = Rect::new(cx - w / 2.0, cy - s * 0.30, w, s * 0.60);
            c.sc.rect_border(lcd, 4.0, "none", white, 1.2);
            c.sc.text_mid(cx - w * 0.06, cy + s * 0.02, "10:08", &Text::new(s * 0.30, 700, white).mid());
            c.sc.text_mid(lcd.right() - 8.0, cy + s * 0.08, "58", &Text::new(s * 0.17, 600, white).end());
            c.sc.text_mid(lcd.x + 9.0, cy - s * 0.17, "WED", &Text::new(s * 0.11, 600, white));
        }
        // Everything else has a picture from the application only.
        _ => {}
    }
}

/// A card of selectable 128 × 64 previews (radio tiles): the clock styles, the media styles and the monitor styles.
/// Each tile shows `UiModel::thumbs[id]` when the application supplied it. Returns the card.
fn gallery(c: &mut Ctx, l: &Layout, y: f32, icon: &str, tone: Tone, title: &str, items: &[(u32, String)]) -> Rect {
    let inner = l.lw - 48.0;
    let cols: usize = if inner >= 560.0 { 3 } else if inner >= 360.0 { 2 } else { 1 };
    let gap = 14.0;
    let tw = (inner - gap * (cols as f32 - 1.0)) / cols as f32;
    let pv_h = (tw - 20.0) / 2.0;
    let th = 10.0 + pv_h + 10.0 + 33.0 + 10.0;
    let rows = items.len().div_ceil(cols) as f32;
    let card = Rect::new(l.lx, y, l.lw, 79.0 + rows * th + (rows - 1.0) * gap + 24.0);
    let by = c.card(card, icon, tone, title);
    for (i, (id, label)) in items.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let t = Rect::new(l.lx + 24.0 + col as f32 * (tw + gap), by + row as f32 * (th + gap), tw, th);
        let on = c.checked(*id);
        let (bg, border) = if on {
            (c.p.sel_bg, c.p.sel_border)
        } else if c.pressed(*id) {
            (c.p.sel_bg, c.p.sel_border)
        } else if c.hovered(*id) {
            (c.p.row_hover, c.p.row_border)
        } else {
            (c.p.row, c.p.row_border)
        };
        c.sc.rect_border(t, 13.0, bg, border, 1.0);
        let screen = Rect::new(t.x + 10.0, t.y + 10.0, tw - 20.0, pv_h);
        c.sc.rect_border(screen, 8.0, c.p.oled_bg, c.p.oled_border, 1.0);
        if c.m.thumb(*id).is_some() {
            // The real picture the OLED shows (drawn by the application with the device's own code).
            c.sc.overlay(screen.inset(1.0), OverlayKind::Thumb(*id), 7.0);
        } else {
            clock_face(c, *id, screen);
        }
        let cy = screen.bottom() + 10.0 + 16.5;
        let accent = c.p.accent;
        let ring = c.p.ring;
        if on {
            c.sc.circle(t.x + 24.0, cy, 6.5, accent);
        } else {
            c.sc.ring(t.x + 24.0, cy, 6.5 - 0.75, if c.hovered(*id) { accent } else { ring }, 1.8);
        }
        let fg = if on || c.hovered(*id) { c.p.text } else { c.p.text_dim };
        let label = c.fit(label, 15.0, 400, tw - 24.0 - 22.0);
        c.sc.text_mid(t.x + 40.0, cy, &label, &Text::new(15.0, 400, fg));
        c.sc.hit(t, *id, HitKind::Click, true);
        c.focus_ring(*id, t, 13.0);
    }
    card
}

/// The gallery name of a clock style.
fn clock_style_name(c: &Ctx, id: u32) -> &'static str {
    let (en, tr) = match id {
        ids::STYLE_DIGITAL => ("Digital Standard", "Dijital Standart"),
        ids::STYLE_DIGITAL_BOLD => ("Digital Big", "Dijital Büyük"),
        ids::STYLE_BIG_BOLD => ("Monochrome Bold", "Monokrom Kalın"),
        ids::STYLE_SEGMENT => ("Segment", "Segment"),
        ids::STYLE_CASIO => ("Casio Digital Dial", "Casio Digital Dial"),
        ids::STYLE_ANALOG_ROUND => ("Analog Round", "Analog Yuvarlak"),
        ids::STYLE_ANALOG_SQUARE => ("Analog Square", "Analog Kare"),
        ids::STYLE_MODERN_ANALOG => ("Modern Round", "Modern Yuvarlak"),
        ids::STYLE_MODERN_SQUARE => ("Modern Square", "Modern Kare"),
        ids::STYLE_CLEAN => ("Clean Digital", "Sade Dijital"),
        ids::STYLE_SPLIT => ("Left Calendar", "Takvimli Sol"),
        ids::STYLE_RIGHT_CAL => ("Right Calendar", "Takvimli Sağ"),
        _ => ("", ""),
    };
    c.lang().t(en, tr)
}

fn clock(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let styles: Vec<(u32, String)> = ids::CLOCK_STYLES.iter().map(|id| (*id, clock_style_name(c, *id).to_owned())).collect();
    let title = c.t("Clock style", "Saat tarzı");
    let card = gallery(c, l, y, "watch", Tone::Orange, title, &styles);
    let mut y = card.bottom() + GAP;
    let tcard = Rect::new(l.lx, y, l.lw, 141.0);
    let by = c.card(tcard, "timer", Tone::Blue, c.t("Time display", "Saat gösterimi"));
    let opts = [(ids::TIME_OFF, c.t("Off", "Kapalı")), (ids::TIME_24, c.t("24-hour", "24 saat")), (ids::TIME_12, c.t("12-hour (AM/PM)", "12 saat (ÖÖ/ÖS)"))];
    let mut x = l.lx + 24.0;
    for (id, label) in opts {
        let r = c.chip(x, by, 39.0, id, label, None, 0.0);
        x = r.right() + 14.0;
    }
    y = tcard.bottom();
    y
}

// ───────────────────────── Animations ─────────────────────────

const LIST_ROW_H: f32 = 40.0;
const LIST_VISIBLE: usize = 8;

pub fn list_visible_rows() -> usize {
    LIST_VISIBLE
}

fn animations(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let p = c.p;
    let n = c.m.profiles.len();
    let rows_shown = n.clamp(1, LIST_VISIBLE);
    let list_h = rows_shown as f32 * LIST_ROW_H + (rows_shown as f32 - 1.0) * 6.0;
    let card = Rect::new(l.lx, y, l.lw, 79.0 + list_h + 18.0 + 40.0 + 24.0);
    let by = c.card(card, "film", Tone::Violet, c.t("128×64 animation profiles", "128×64 animasyon profilleri"));
    let area = Rect::new(l.lx + 24.0, by, l.lw - 48.0, list_h);
    c.sc.begin_clip(area, 0.0);
    let first = c.list_offset();
    for (i, name) in c.m.profiles.iter().enumerate().skip(first).take(LIST_VISIBLE) {
        let row_i = i - first;
        let r = Rect::new(area.x, area.y + row_i as f32 * (LIST_ROW_H + 6.0), area.w - if n > LIST_VISIBLE { 14.0 } else { 0.0 }, LIST_ROW_H);
        let id = ids::LIST_BASE + i as u32;
        let sel = c.m.profile_selected == i;
        let running = c.m.profile_running == Some(i);
        let (bg, border, fg) = if sel {
            (p.sel_bg, p.sel_border, p.text)
        } else if c.hovered(id) {
            (p.row_hover, p.row_border, p.text)
        } else {
            (p.row, p.row_border, p.text_dim)
        };
        c.sc.rect_border(r, 10.0, bg, border, 1.0);
        let icon_c = if running { p.green } else if sel { p.accent } else { p.text_muted };
        c.sc.icon(if running { "circle-play" } else { "film" }, r.x + 13.0, r.cy() - 8.5, 17.0, icon_c, 2.0);
        let max = r.w - 44.0 - if running { 100.0 } else { 14.0 };
        let name = c.fit(name, 15.0, 400, max);
        c.sc.text_mid(r.x + 40.0, r.cy(), &name, &Text::new(15.0, 400, fg));
        if running {
            let label = c.t("Running", "Çalışıyor");
            let w = c.eng.text_width(label, 13.0, 600, 0.0) + 22.0;
            let pill = Rect::new(r.right() - 12.0 - w, r.cy() - 12.0, w, 24.0);
            c.sc.rect(pill, 8.0, p.green_bg);
            c.sc.text_mid(pill.cx(), pill.cy(), label, &Text::new(13.0, 600, p.green).mid());
        }
        c.sc.hit(r, id, HitKind::ListRow, true);
        c.focus_ring(id, r, 10.0);
    }
    c.sc.end_group();
    if n > LIST_VISIBLE {
        // Thin scrollbar for the list.
        let track = Rect::new(area.right() - 6.0, area.y, 6.0, area.h);
        c.sc.rect(track, 3.0, p.row);
        let thumb_h = (area.h * LIST_VISIBLE as f32 / n as f32).max(24.0);
        let max_first = (n - LIST_VISIBLE) as f32;
        let ty = area.y + (area.h - thumb_h) * (first as f32 / max_first);
        c.sc.rect(Rect::new(track.x, ty, 6.0, thumb_h), 3.0, p.text_muted);
    }
    c.sc.list_area = Some((area, n));
    let bw = (l.lw - 48.0 - 14.0) / 2.0;
    let by2 = area.bottom() + 18.0;
    c.button(Rect::new(l.lx + 24.0, by2, bw, 40.0), ids::PROFILE_SELECT, c.t("Use selected", "Seçili profili uygula"), ButtonKind::Primary, Some("circle-play"));
    c.button(Rect::new(l.lx + 24.0 + bw + 14.0, by2, bw, 40.0), ids::ANIM_STOP, c.t("Stop animation / Clock", "Animasyonu durdur / Saat"), ButtonKind::Secondary, Some("circle-stop"));

    let y2 = card.bottom() + GAP;
    let note1 = c.t("Create any number of presets or import/export JSON.", "Sınırsız özel profil oluşturun veya JSON içe/dışa aktarın.");
    let note2 = c.t("Custom profiles folder:", "Özel profil klasörü:");
    let folder = "%APPDATA%\\GxOled\\profiles\\custom";
    let note3 = c.t(
        "New opens a clean profile named \"New Profile\"; give it any name in the editor. SteelClock profiles of any screen size can be imported: clock, CPU, memory, disk, network, GPU, FPS (RTSS), battery, keyboard and volume widgets work, up to 8 layered. Widgets that need the internet or read other programs (weather, Telegram, Spotify …) are left out with a note. Lottie (.json) animations are a different format: export them as a GIF and use GIF Studio.",
        "Yeni, \"New Profile\" adlı temiz bir profil açar; düzenleyicide istediğiniz adı verin. Her ekran boyutundaki SteelClock profilleri içe aktarılabilir: saat, CPU, bellek, disk, ağ, GPU, FPS (RTSS), pil, klavye ve ses eklentileri çalışır, üst üste en çok 8 tane. İnternet isteyen veya başka programları okuyan eklentiler (hava durumu, Telegram, Spotify …) bir notla çıkarılır. Lottie (.json) animasyonları farklı bir biçimdir: GIF olarak dışa aktarıp GIF Studio'da kullanın.",
    );
    let text_w = l.lw - 48.0;
    let notes_h = c.paragraph_height(text_w, note1, 13.5) + 8.0 + c.paragraph_height(text_w, note2, 13.5) + c.paragraph_height(text_w, folder, 13.5) + 8.0 + c.paragraph_height(text_w, note3, 13.5);
    let two_rows = l.lw - 48.0 < 520.0;
    let btn_rows = if two_rows { 2.0 } else { 1.0 };
    let card2 = Rect::new(l.lx, y2, l.lw, 79.0 + btn_rows * 40.0 + (btn_rows - 1.0) * 12.0 + 20.0 + notes_h + 20.0);
    let by = c.card(card2, "wand-sparkles", Tone::Orange, c.t("Manage profiles", "Profilleri yönet"));
    let btns: [(u32, &str, &str, ButtonKind); 5] = [
        (ids::PROFILE_EDIT, c.t("Edit…", "Düzenle…"), "square-pen", ButtonKind::Secondary),
        (ids::PROFILE_NEW, c.t("New", "Yeni"), "plus", ButtonKind::Secondary),
        (ids::PROFILE_IMPORT, c.t("Import", "İçe aktar"), "file-up", ButtonKind::Secondary),
        (ids::PROFILE_EXPORT, c.t("Export", "Dışa aktar"), "file-down", ButtonKind::Secondary),
        (ids::PROFILE_DELETE, c.t("Delete", "Sil"), "trash-2", ButtonKind::Danger),
    ];
    let per_row = if two_rows { 3 } else { 5 };
    let bw = (l.lw - 48.0 - 12.0 * (per_row as f32 - 1.0)) / per_row as f32;
    for (i, (id, label, icon, kind)) in btns.iter().enumerate() {
        let (col, row) = (i % per_row, i / per_row);
        let r = Rect::new(l.lx + 24.0 + col as f32 * (bw + 12.0), by + row as f32 * 52.0, bw, 40.0);
        c.button(r, *id, label, *kind, Some(icon));
    }
    let mut ty = by + btn_rows * 40.0 + (btn_rows - 1.0) * 12.0 + 20.0;
    ty = c.paragraph(l.lx + 24.0, ty, text_w, note1, 13.5, p.text_muted) + 8.0;
    ty = c.paragraph(l.lx + 24.0, ty, text_w, note2, 13.5, p.text_muted);
    ty = c.paragraph(l.lx + 24.0, ty, text_w, folder, 13.5, p.text_dim) + 8.0;
    c.paragraph(l.lx + 24.0, ty, text_w, note3, 13.5, p.text_muted);
    card2.bottom()
}

// ───────────────────────── GIF Studio ─────────────────────────

/// Captions of the editor sliders, in the order the application supplies them (`gxoled_studio::Param::ALL`).
const STUDIO_SLIDER_LABELS: [(&str, &str); ids::STUDIO_SLIDER_COUNT] = [
    ("Zoom", "Yakınlaştırma"),
    ("Horizontal shift", "Yatay kaydırma"),
    ("Vertical shift", "Dikey kaydırma"),
    ("Brightness", "Parlaklık"),
    ("Contrast", "Kontrast"),
    ("Gamma", "Gama"),
    ("Threshold", "Eşik"),
    ("Speed", "Hız"),
    ("Minimum frame time", "En kısa kare süresi"),
    ("First frame", "İlk kare"),
    ("Last frame", "Son kare"),
];

const SLIDER_ROW_H: f32 = 52.0;
const GROUP_LABEL_H: f32 = 24.0;
const GROUP_GAP: f32 = 16.0;

/// A labelled group of chips (radio group or toggles) inside a studio card.
struct ChipGroup {
    items: Vec<(u32, String, Option<String>)>,
    icons: Vec<Option<&'static str>>,
    plan: GridPlan,
}

impl ChipGroup {
    fn new(c: &Ctx, w: f32, items: Vec<(u32, String, Option<&'static str>)>, max_cols: usize) -> Self {
        let icons = items.iter().map(|(_, _, i)| *i).collect();
        let items: Vec<(u32, String, Option<String>)> = items.into_iter().map(|(id, label, _)| (id, label, None)).collect();
        let plan = GridPlan::new(c, w, &items, max_cols);
        Self { items, icons, plan }
    }

    /// Height including its caption.
    fn height(&self) -> f32 {
        GROUP_LABEL_H + self.plan.height() + GROUP_GAP
    }

    fn draw(&self, c: &mut Ctx, x: f32, y: f32, caption: &str) -> f32 {
        let color = c.p.text_muted;
        let up = c.lang().upper(caption);
        c.sc.text_mid(x, y + 8.0, &up, &Text::new(12.0, 600, color).spaced(1.5));
        let top = y + GROUP_LABEL_H;
        for (i, (id, label, _)) in self.items.iter().enumerate() {
            let (col, row) = (i % self.plan.cols, i / self.plan.cols);
            let r = Rect::new(
                x + col as f32 * (self.plan.cw + GridPlan::GAP),
                top + row as f32 * (GridPlan::CHIP_H + GridPlan::GAP),
                self.plan.cw,
                GridPlan::CHIP_H,
            );
            c.chip_w(r, *id, label, self.icons[i], None);
        }
        y + self.height()
    }
}

/// Slider track, fill and knob (shared by the brightness slider and the studio sliders).
fn draw_slider_track(c: &mut Ctx, id: u32, track: Rect, frac: f32, filled: bool) {
    let p = c.p;
    c.sc.rect(track, 3.0, p.toggle_off);
    if filled {
        c.sc.rect(Rect::new(track.x, track.y, track.w * frac, track.h), 3.0, p.accent);
    }
    let kx = track.x + track.w * frac;
    if c.hovered(id) || c.ix.pressed == Some(id) {
        c.sc.raw(&format!(r##"<circle cx="{}" cy="{}" r="16" fill="{}" fill-opacity="0.2"/>"##, crate::scene::n(kx), crate::scene::n(track.cy()), p.accent));
    }
    c.sc.circle(kx, track.cy(), 10.5, "#ffffff");
    // On the light theme a white knob needs an outline to stand out from the card.
    if !p.dark {
        c.sc.ring(kx, track.cy(), 10.0, "#c4c8cf", 1.5);
    } else if !filled {
        c.sc.ring(kx, track.cy(), 10.0, p.ring, 1.5);
    }
}

/// One editor slider: caption on the left, value read-out on the right, track below. Returns the next y.
fn studio_slider(c: &mut Ctx, x: f32, y: f32, w: f32, index: usize) -> f32 {
    let id = ids::STUDIO_SLIDER_BASE + index as u32;
    let Some(s) = c.m.studio.slider(id).cloned() else { return y };
    let (en, tr) = STUDIO_SLIDER_LABELS[index];
    let (dim, text) = (c.p.text_dim, c.p.text);
    c.sc.text_mid(x, y + 10.0, c.t(en, tr), &Text::new(14.0, 400, dim));
    c.sc.text_mid(x + w, y + 10.0, &s.text, &Text::new(14.5, 600, text).end());
    let track = Rect::new(x + 10.0, y + 36.0, w - 20.0, 6.0);
    let span = (s.max - s.min).max(1) as f32;
    let frac = ((s.value - s.min) as f32 / span).clamp(0.0, 1.0);
    draw_slider_track(c, id, track, frac, true);
    let hit = Rect::new(x, y + 22.0, w, 30.0);
    c.sc.hit(hit, id, HitKind::Slider { track, min: s.min, max: s.max }, true);
    c.focus_ring(id, hit, 10.0);
    y + SLIDER_ROW_H
}

fn studio_sliders_height(n: usize) -> f32 {
    n as f32 * SLIDER_ROW_H
}

fn gif_studio(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let loaded = c.m.studio.loaded;
    let text_w = l.lw - 48.0;
    let x = l.lx + 24.0;

    // ── Library card ──
    let desc = if loaded {
        c.m.studio.info.clone()
    } else {
        c.t(
            "Add a GIF to edit it: fit, rotate, tone, dither and playback controls appear here. Then start or stop playback on the 128×64 OLED.",
            "Düzenlemek için bir GIF ekleyin: sığdırma, döndürme, ton, dither ve oynatma ayarları burada açılır. Sonra 128×64 OLED'de oynatmayı başlatın veya durdurun.",
        )
        .to_owned()
    };
    let name = if loaded { c.fit(&c.m.studio.name.clone(), 15.0, 600, text_w) } else { String::new() };
    let name_h = if loaded { 26.0 } else { 0.0 };
    let dh = c.paragraph_height(text_w, &desc, 14.0);
    let status = c.m.studio.status.clone();
    let status_h = if status.is_empty() { 0.0 } else { 30.0 };
    let card = Rect::new(l.lx, y, l.lw, 79.0 + name_h + dh + 20.0 + 44.0 + 12.0 + 44.0 + status_h + 24.0);
    let by = c.card(card, "image-play", Tone::Blue, c.t("GIF Library", "GIF Kitaplığı"));
    let mut ty = by - 4.0;
    if loaded {
        let text = c.p.text;
        c.sc.text_mid(x, ty + 10.0, &name, &Text::new(15.0, 600, text));
        ty += name_h;
    }
    let muted = c.p.text_muted;
    let after = c.paragraph(x, ty, text_w, &desc, 14.0, muted);
    let bw = (text_w - 14.0) / 2.0;
    let r1 = after + 20.0;
    c.button(Rect::new(x, r1, bw, 44.0), ids::GIF_ADD, c.t("Add GIF…", "GIF ekle…"), ButtonKind::Primary, Some("folder-plus"));
    c.button(Rect::new(x + bw + 14.0, r1, bw, 44.0), ids::GIF_TOGGLE, c.t("Start / Stop GIF", "GIF başlat / durdur"), ButtonKind::Secondary, Some("circle-play"));
    let r2 = r1 + 56.0;
    let bw3 = (text_w - 28.0) / 3.0;
    c.button(Rect::new(x, r2, bw3, 44.0), ids::STUDIO_OPEN, c.t("Open project…", "Proje aç…"), ButtonKind::Secondary, Some("file-up"));
    c.button(Rect::new(x + bw3 + 14.0, r2, bw3, 44.0), ids::STUDIO_SAVE, c.t("Save project…", "Projeyi kaydet…"), ButtonKind::Secondary, Some("save"));
    c.button(Rect::new(x + 2.0 * (bw3 + 14.0), r2, bw3, 44.0), ids::STUDIO_EXPORT, c.t("Export GIF…", "GIF olarak dışa aktar…"), ButtonKind::Secondary, Some("download"));
    if !status.is_empty() {
        let color = if c.m.studio.status_ok { c.p.green } else { "#ef4444" };
        let shown = c.fit(&status, 13.5, 500, text_w);
        c.sc.text_mid(x, r2 + 44.0 + 20.0, &shown, &Text::new(13.5, 500, color));
    }
    let mut bottom = card.bottom();
    if !loaded {
        return bottom;
    }

    // ── Preview card: source frame and the 1-bit result, side by side ──
    bottom += GAP;
    let pane_w = (text_w - 16.0) / 2.0;
    let pane_h = (pane_w / 2.0).round();
    let card = Rect::new(l.lx, bottom, l.lw, 79.0 + 22.0 + pane_h + 24.0);
    let by = c.card(card, "monitor-play", Tone::Violet, c.t("Preview", "Önizleme"));
    // Play / pause of both previews: a compact button in the header, on the right; beside it a small red trash
    // can that removes this GIF and puts the sample back (paused, Cover).
    let (toggle_label, toggle_icon) = if c.m.studio.playing { (c.t("Pause", "Duraklat"), "pause") } else { (c.t("Play", "Oynat"), "play") };
    let toggle_w = (c.eng.text_width(toggle_label, 15.0, 600, 0.0) + 22.0 + 30.0).max(104.0);
    let toggle = Rect::new(card.right() - 24.0 - toggle_w, card.y + 24.0, toggle_w, 35.0);
    c.button(toggle, ids::STUDIO_PREVIEW_TOGGLE, toggle_label, ButtonKind::Secondary, Some(toggle_icon));
    c.danger_icon_button(Rect::new(toggle.x - 10.0 - 35.0, toggle.y, 35.0, 35.0), ids::STUDIO_EJECT, "trash-2");
    let up = |c: &Ctx, s: &str| c.lang().upper(s);
    let (src_cap, oled_cap) = (up(c, c.t("Source", "Kaynak")), up(c, c.t("OLED result", "OLED sonucu")));
    c.sc.text_mid(x, by - 4.0, &src_cap, &Text::new(12.0, 600, muted).spaced(1.5));
    c.sc.text_mid(x + pane_w + 16.0, by - 4.0, &oled_cap, &Text::new(12.0, 600, muted).spaced(1.5));
    let (oled_bg, oled_border) = (c.p.oled_bg, c.p.oled_border);
    for (i, kind) in [OverlayKind::StudioSource, OverlayKind::StudioMono].into_iter().enumerate() {
        let r = Rect::new(x + i as f32 * (pane_w + 16.0), by + 18.0, pane_w, pane_h);
        c.sc.rect_border(r, 10.0, oled_bg, oled_border, 1.0);
        c.sc.overlay(r.inset(1.0), kind, 9.0);
    }
    bottom = card.bottom() + GAP;

    // ── Picture card ──
    let fit = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::STUDIO_FIT_CONTAIN, c.t("Contain", "Sığdır").to_owned(), Some("scan")),
            (ids::STUDIO_FIT_COVER, c.t("Cover", "Doldur").to_owned(), Some("crop")),
            (ids::STUDIO_FIT_STRETCH, c.t("Stretch", "Uzat").to_owned(), Some("maximize-2")),
        ],
        3,
    );
    let rotate = ChipGroup::new(
        c,
        text_w,
        (0..4u32).map(|i| (ids::STUDIO_ROTATE_BASE + i, format!("{}°", i * 90), Some("rotate-cw"))).collect(),
        4,
    );
    let flips = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::STUDIO_FLIP_H, c.t("Flip horizontally", "Yatay çevir").to_owned(), Some("flip-horizontal-2")),
            (ids::STUDIO_FLIP_V, c.t("Flip vertically", "Dikey çevir").to_owned(), Some("flip-vertical-2")),
        ],
        2,
    );
    let card = Rect::new(l.lx, bottom, l.lw, 79.0 + fit.height() + rotate.height() + flips.height() + studio_sliders_height(3) + 14.0);
    let mut cy = c.card(card, "crop", Tone::Green, c.t("Picture", "Görüntü")) - 4.0;
    cy = fit.draw(c, x, cy, c.t("Fit", "Yerleşim"));
    cy = rotate.draw(c, x, cy, c.t("Rotate", "Döndür"));
    cy = flips.draw(c, x, cy, c.t("Mirror", "Yansıt"));
    for i in 0..3 {
        cy = studio_slider(c, x, cy, text_w, i);
    }
    bottom = card.bottom() + GAP;

    // ── Tone card ──
    let background = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::STUDIO_BG_BLACK, c.t("Black background", "Siyah zemin").to_owned(), None),
            (ids::STUDIO_BG_WHITE, c.t("White background", "Beyaz zemin").to_owned(), None),
        ],
        2,
    );
    let toggles = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::STUDIO_INPUT_INVERT, c.t("Invert source", "Kaynağı ters çevir").to_owned(), Some("contrast")),
            (ids::STUDIO_NORMALIZE, c.t("Auto levels", "Otomatik seviye").to_owned(), Some("wand-sparkles")),
            (ids::STUDIO_INVERT, c.t("Invert result", "Sonucu ters çevir").to_owned(), Some("contrast")),
        ],
        3,
    );
    let dither = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::STUDIO_DITHER_BASE, "Floyd–Steinberg".to_owned(), None),
            (ids::STUDIO_DITHER_BASE + 1, "Atkinson".to_owned(), None),
            (ids::STUDIO_DITHER_BASE + 2, c.t("Ordered (Bayer)", "Sıralı (Bayer)").to_owned(), None),
            (ids::STUDIO_DITHER_BASE + 3, c.t("Threshold only", "Yalnız eşik").to_owned(), None),
            (ids::STUDIO_DITHER_BASE + 4, c.t("None", "Yok").to_owned(), None),
        ],
        3,
    );
    let card = Rect::new(l.lx, bottom, l.lw, 79.0 + background.height() + toggles.height() + dither.height() + studio_sliders_height(4) + 14.0);
    let mut cy = c.card(card, "sliders-horizontal", Tone::Orange, c.t("Tone & dither", "Ton ve dither")) - 4.0;
    cy = background.draw(c, x, cy, c.t("Transparent areas", "Saydam alanlar"));
    cy = toggles.draw(c, x, cy, c.t("Levels", "Seviyeler"));
    for i in 3..7 {
        cy = studio_slider(c, x, cy, text_w, i);
    }
    cy = dither.draw(c, x, cy + 8.0, c.t("Dither", "Dither"));
    let _ = cy;
    bottom = card.bottom() + GAP;

    // ── Playback card ──
    let looping = ChipGroup::new(c, text_w, vec![(ids::STUDIO_LOOP, c.t("Loop", "Döngü").to_owned(), Some("repeat"))], 1);
    let card = Rect::new(l.lx, bottom, l.lw, 79.0 + looping.height() + studio_sliders_height(4) + 14.0 + 44.0 + 24.0);
    let mut cy = c.card(card, "timer", Tone::Blue, c.t("Playback", "Oynatma")) - 4.0;
    cy = looping.draw(c, x, cy, c.t("Repeat", "Tekrar"));
    for i in 7..11 {
        cy = studio_slider(c, x, cy, text_w, i);
    }
    c.button(Rect::new(x, cy + 14.0, text_w, 44.0), ids::STUDIO_RESET, c.t("Reset all settings", "Tüm ayarları sıfırla"), ButtonKind::Danger, Some("rotate-ccw"));
    card.bottom()
}

// ───────────────────────── Display ─────────────────────────

/// Column plan for a grid of equal-width chips: the largest column count (≤ `max_cols`) in which every label fits.
struct GridPlan {
    cols: usize,
    cw: f32,
    rows: usize,
}

impl GridPlan {
    const CHIP_H: f32 = 39.0;
    const GAP: f32 = 10.0;

    fn new(c: &Ctx, w: f32, items: &[(u32, String, Option<String>)], max_cols: usize) -> Self {
        let need = items
            .iter()
            .map(|(_, label, hint)| {
                let lw = c.eng.text_width(label, 16.0, 400, 0.0);
                let hw = hint.as_ref().map_or(0.0, |h| c.eng.text_width(h, 12.5, 400, 0.0) + 10.0);
                40.0 + lw + hw + 12.0
            })
            .fold(0.0, f32::max);
        let mut cols = max_cols.min(items.len()).max(1);
        while cols > 1 && (w - Self::GAP * (cols as f32 - 1.0)) / (cols as f32) < need {
            cols -= 1;
        }
        let cw = (w - Self::GAP * (cols as f32 - 1.0)) / cols as f32;
        Self { cols, cw, rows: items.len().div_ceil(cols) }
    }

    fn height(&self) -> f32 {
        self.rows as f32 * Self::CHIP_H + (self.rows as f32 - 1.0) * Self::GAP
    }

    fn draw(&self, c: &mut Ctx, x: f32, y: f32, items: &[(u32, String, Option<String>)]) {
        for (i, (id, label, hint)) in items.iter().enumerate() {
            let (col, row) = (i % self.cols, i / self.cols);
            let r = Rect::new(
                x + col as f32 * (self.cw + Self::GAP),
                y + row as f32 * (Self::CHIP_H + Self::GAP),
                self.cw,
                Self::CHIP_H,
            );
            c.chip_w(r, *id, label, None, hint.as_deref());
        }
    }
}

/// Card with a vertical list of radio rows (same height for every list of three).
fn radio_card(c: &mut Ctx, r: Rect, icon: &str, tone: Tone, title: &str, items: &[(u32, &str)]) {
    let mut by = c.card(r, icon, tone, title);
    for (id, label) in items {
        c.radio_row(Rect::new(r.x + 24.0, by, r.w - 48.0, 33.0), *id, label, None);
        by += 41.5;
    }
}

fn display(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let two = l.two_cols();
    let hw = l.half();
    let text_w = l.lw - 48.0;

    // Screensaver toggle: full width so its title never needs truncating.
    let idle = Rect::new(l.lx, y, l.lw, 73.0);
    c.toggle_card(
        idle,
        ids::IDLE,
        "moon",
        Tone::Indigo,
        c.t("Screensaver when idle", "Boştayken ekran koruyucu"),
        c.t("Blank the display after a minute without input", "Bir dakika işlem yapılmazsa ekranı karart"),
    );
    let y = idle.bottom() + GAP;

    // OLED screen shift | Clock burn-in protection: two equal radio cards (stacked on narrow windows).
    let radio_h = 79.0 + 3.0 * 33.0 + 2.0 * 8.5 + 20.0;
    let (ra, rb) = if two {
        (Rect::new(l.lx, y, hw, radio_h), Rect::new(l.lx + hw + GAP, y, hw, radio_h))
    } else {
        (Rect::new(l.lx, y, l.lw, radio_h), Rect::new(l.lx, y + radio_h + GAP, l.lw, radio_h))
    };
    radio_card(
        c,
        ra,
        "move",
        Tone::Violet,
        c.t("OLED screen shift", "OLED ekran kaydırma"),
        &[(ids::SHIFT_OFF, c.t("Off", "Kapalı")), (ids::SHIFT_LOW, c.t("Low", "Düşük")), (ids::SHIFT_HIGH, c.t("High", "Yüksek"))],
    );
    radio_card(
        c,
        rb,
        "shield",
        Tone::Green,
        c.t("Clock burn-in protection", "Saat yanık izi koruması"),
        &[
            (ids::BURN_OFF, c.t("Off", "Kapalı")),
            (ids::BURN_WIDE, c.t("Random Movements", "Rastgele hareket")),
            (ids::BURN_NO_OVERLAP, c.t("No overlapping Pixels", "Çakışmayan pikseller")),
        ],
    );
    let y = (if two { ra.bottom() } else { rb.bottom() }) + GAP;

    // Connection status icon: chip grid, full width.
    let notify: Vec<(u32, String, Option<String>)> = [
        (ids::NOTIFY_OFF, c.t("Off", "Kapalı")),
        (ids::NOTIFY_NOTIFY, c.t("Notify", "Bildir")),
        (ids::NOTIFY_ALWAYS, c.t("Always", "Her zaman")),
        (ids::NOTIFY_CONNECTED, c.t("When connected", "Bağlıyken")),
        (ids::NOTIFY_DISCONNECTED, c.t("When disconnected", "Bağlı değilken")),
    ]
    .into_iter()
    .map(|(id, label)| (id, label.to_owned(), None))
    .collect();
    let plan = GridPlan::new(c, text_w, &notify, 3);
    let card = Rect::new(l.lx, y, l.lw, 79.0 + plan.height() + 24.0);
    let by = c.card(card, "wifi", Tone::Blue, c.t("Connection status icon", "Bağlantı durumu simgesi"));
    plan.draw(c, l.lx + 24.0, by, &notify);
    let y = card.bottom() + GAP;

    // Battery indicator over every screen: what it does, the modes (with their hints), and how long a change shows
    // it (choosing a time chooses "On change" too).
    let note = c.t(
        "The headset's battery (top left) and the spare one in the base station (top right), drawn like the base \
         station's own screen, over every clock, animation, GIF and widget.",
        "Kulaklığın pili (sol üst) ve baz istasyonundaki yedek pil (sağ üst), baz istasyonunun kendi ekranındaki gibi; \
         her saatin, animasyonun, GIF'in ve eklentinin üzerinde.",
    );
    let nh = c.paragraph_height(text_w, note, 13.5);
    let tr = c.lang() == Lang::Tr;
    let secs_label = |s: u8| format!("{s} {}", if tr { "sn" } else { "s" });
    let secs: Vec<(u32, String, Option<String>)> =
        BATTERY_SECS.iter().enumerate().map(|(i, s)| (ids::BATTERY_SECS_BASE + i as u32, secs_label(*s), None)).collect();
    // "On change" names the time chosen below.
    let chosen = secs.iter().find(|(id, _, _)| c.checked(*id)).map(|(_, label, _)| label.clone());
    let modes = [
        (ids::BATTERY_OFF, c.t("Off", "Kapalı"), Some(c.t("default", "varsayılan").to_owned())),
        (ids::BATTERY_CHANGE, c.t("On change", "Değişince"), chosen),
        (ids::BATTERY_LOW, c.t("When the headset is low", "Kulaklık pili azalınca"), Some(c.t("2 of 8 or less", "8'de 2 ve altı").to_owned())),
        (ids::BATTERY_ALWAYS, c.t("Always", "Her zaman"), Some(c.t("high burn-in risk", "yüksek yanık izi riski").to_owned())),
    ];
    let plan = GridPlan::new(c, text_w, &secs, 4);
    const ROW: f32 = 41.5;
    const LABEL_H: f32 = 30.0;
    let card = Rect::new(l.lx, y, l.lw, 79.0 + nh + 14.0 + modes.len() as f32 * ROW + LABEL_H + plan.height() + 24.0);
    let by = c.card(card, "zap", Tone::Green, c.t("Battery indicator", "Pil göstergesi"));
    let mut ry = c.paragraph(l.lx + 24.0, by - 6.0, text_w, note, 13.5, c.p.text_muted) + 14.0;
    for (id, label, hint) in modes {
        c.radio_row(Rect::new(l.lx + 24.0, ry, text_w, 33.0), id, label, hint.as_deref());
        ry += ROW;
    }
    let caption = c.t("On change, shown for", "Değişince gösterim süresi");
    let dim = c.p.text_dim;
    c.sc.text_mid(l.lx + 24.0, ry + LABEL_H / 2.0 - 4.0, caption, &Text::new(13.5, 500, dim));
    plan.draw(c, l.lx + 24.0, ry + LABEL_H, &secs);
    let y = card.bottom() + GAP;

    // Brightness
    let bright = Rect::new(l.lx, y, l.lw, 79.0 + 34.0 + 24.0);
    let by = c.card(bright, "sun-medium", Tone::Orange, c.t("Screen brightness", "Ekran parlaklığı"));
    slider(c, Rect::new(l.lx + 24.0, by + 4.0, text_w, 28.0));
    let y = bright.bottom() + GAP;

    // Volume screen time
    let note = c.t(
        "After you turn the DAC knob its own volume screen stays this long, then GxOled returns.",
        "DAC düğmesini çevirince cihazın kendi ses ekranı bu kadar kalır, sonra GxOled geri döner.",
    );
    let nh = c.paragraph_height(text_w, note, 13.5);
    let lang = c.lang();
    let default_word = c.t("default", "varsayılan");
    let volume: Vec<(u32, String, Option<String>)> = VOLUME_HOLD_MS
        .iter()
        .enumerate()
        .map(|(i, ms)| {
            let hint = (*ms == VOLUME_HOLD_DEFAULT_MS).then(|| default_word.to_owned());
            (ids::VOLUME_HOLD_BASE + i as u32, volume_label(*ms, lang, false), hint)
        })
        .collect();
    let plan = GridPlan::new(c, text_w, &volume, 4);
    let vol = Rect::new(l.lx, y, l.lw, 79.0 + nh + 14.0 + plan.height() + 24.0);
    let by = c.card(vol, "volume-2", Tone::Orange, c.t("Volume screen time", "Ses ekranı süresi"));
    let after = c.paragraph(l.lx + 24.0, by - 6.0, text_w, note, 13.5, c.p.text_muted);
    plan.draw(c, l.lx + 24.0, after + 14.0, &volume);
    vol.bottom()
}

/// Brightness slider with value read-out. Registers a `Slider` hit (value 1..=10).
fn slider(c: &mut Ctx, r: Rect) {
    let p = c.p;
    let id = ids::BRIGHTNESS;
    let label_w = 112.0;
    let track = Rect::new(r.x + 8.0, r.cy() - 3.0, r.w - label_w - 24.0, 6.0);
    let value = c.m.brightness;
    let frac = value.map(|v| (v.clamp(1, 10) as f32 - 1.0) / 9.0).unwrap_or(0.5);
    draw_slider_track(c, id, track, frac, value.is_some());
    let text = match value {
        Some(v) => format!("{}%", v as u32 * 10),
        None => c.t("Default", "Varsayılan").to_owned(),
    };
    c.sc.text_mid(r.right() - 4.0, r.cy(), &text, &Text::new(15.0, 600, p.text).end());
    let hit = Rect::new(r.x, r.y - 6.0, r.w - label_w, r.h + 12.0);
    c.sc.hit(hit, id, HitKind::Slider { track, min: 1, max: 10 }, true);
    c.focus_ring(id, hit, 10.0);
}

// ───────────────────────── Media ─────────────────────────

/// Where the visualizer listens (v1.1.0): Automatic (the output that plays) or Manual, which lists the outputs of the
/// PC (`UiModel::audio_outputs`). Returns the card's bottom.
fn audio_source(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let text_w = l.lw - 48.0;
    let note = c.t(
        "Automatic listens to the output that plays, also when SteelSeries Sonar, Voicemeeter or an app sends the sound \
         to another output than the default one. Manual listens to the output you choose.",
        "Otomatik, sesin çaldığı çıkışı dinler; SteelSeries Sonar, Voicemeeter ya da bir uygulama sesi varsayılan \
         çıkıştan başka birine gönderse de. Manuel, seçtiğiniz çıkışı dinler.",
    );
    let nh = c.paragraph_height(text_w, note, 13.5);
    let chips: Vec<(u32, String, Option<String>)> = vec![
        (ids::AUDIO_SOURCE_AUTO, c.t("Automatic", "Otomatik").to_owned(), Some(c.t("default", "varsayılan").to_owned())),
        (ids::AUDIO_SOURCE_MANUAL, c.t("Manual", "Manuel").to_owned(), None),
    ];
    let plan = GridPlan::new(c, text_w, &chips, 2);
    let rows: Vec<(String, Option<String>)> = if c.checked(ids::AUDIO_SOURCE_MANUAL) {
        c.m.audio_outputs.iter().take(ids::AUDIO_OUTPUT_MAX as usize).cloned().collect()
    } else {
        Vec::new()
    };
    const ROW: f32 = 41.5;
    const LABEL_H: f32 = 30.0;
    let list_h = if rows.is_empty() { 0.0 } else { 10.0 + LABEL_H + rows.len() as f32 * ROW - (ROW - 33.0) };
    let card = Rect::new(l.lx, y, l.lw, 79.0 + nh + 14.0 + plan.height() + list_h + 24.0);
    let by = c.card(card, "headphones", Tone::Orange, c.t("Audio source", "Ses kaynağı"));
    let after = c.paragraph(l.lx + 24.0, by - 6.0, text_w, note, 13.5, c.p.text_muted);
    plan.draw(c, l.lx + 24.0, after + 14.0, &chips);
    if !rows.is_empty() {
        let mut ry = after + 14.0 + plan.height() + 10.0;
        let dim = c.p.text_dim;
        c.sc.text_mid(l.lx + 24.0, ry + LABEL_H / 2.0 - 4.0, c.t("Output", "Çıkış"), &Text::new(13.5, 500, dim));
        ry += LABEL_H;
        for (i, (label, hint)) in rows.iter().enumerate() {
            c.radio_row(Rect::new(l.lx + 24.0, ry, text_w, 33.0), ids::AUDIO_OUTPUT_BASE + i as u32, label, hint.as_deref());
            ry += ROW;
        }
    }
    card.bottom()
}

fn media(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let p = c.p;
    let t = Rect::new(l.lx, y, l.lw, 73.0);
    c.toggle_card(t, ids::MEDIA, "music", Tone::Violet, c.t("Show media metadata", "Medya bilgilerini göster"), c.t("Title and artist while music plays", "Müzik çalarken başlık ve sanatçı"));
    let v = Rect::new(l.lx, t.bottom() + GAP, l.lw, 73.0);
    c.toggle_card(
        v,
        ids::VISUALIZER,
        "audio-lines",
        Tone::Orange,
        c.t("Audio Visualizer", "Ses görselleştirici"),
        c.t("Spectrum of the sound while music plays", "Müzik çalarken sesin spektrumu"),
    );
    let source_bottom = audio_source(c, l, v.bottom() + GAP);
    let st = |c: &Ctx, en: &str, tr: &str| c.t(en, tr).to_owned();
    let styles = [
        (ids::MEDIA_STYLE_BASE, st(c, "Classic text", "Klasik metin")),
        (ids::MEDIA_STYLE_BASE + 1, "Modern Card".to_owned()),
        (ids::MEDIA_STYLE_BASE + 2, "Centered Studio".to_owned()),
    ];
    let title = c.t("Media style", "Medya görünümü");
    let gal = gallery(c, l, source_bottom + GAP, "list-music", Tone::Green, title, &styles);
    let y2 = gal.bottom() + GAP;
    let items = [
        c.t("While music plays, the media screen takes the place of the clock; the clock returns when it stops.", "Müzik çalarken medya ekranı saatin yerini alır; müzik durunca saat geri gelir."),
        c.t(
            "With the visualizer on, the sound spectrum is shown; a new track first shows its title for 5 seconds.",
            "Görselleştirici açıksa sesin spektrumu görünür; yeni parçanın adı önce 5 saniye gösterilir.",
        ),
        c.t(
            "Elapsed / total time appears when the player reports it (Spotify, browsers and most players do; VLC 3 does not).",
            "Geçen / toplam süre, oynatıcı bildiriyorsa görünür (Spotify, tarayıcılar ve çoğu oynatıcı bildirir; VLC 3 bildirmez).",
        ),
    ];
    let text_w = l.lw - 48.0 - 34.0;
    let heights: Vec<f32> = items.iter().map(|s| c.paragraph_height(text_w, s, 15.0).max(24.0)).collect();
    let total: f32 = heights.iter().sum::<f32>() + 14.0 * (items.len() as f32 - 1.0);
    let card = Rect::new(l.lx, y2, l.lw, 79.0 + total + 24.0);
    let mut by = c.card(card, "list-music", Tone::Blue, c.t("How it works", "Nasıl çalışır"));
    for (s, h) in items.iter().zip(&heights) {
        c.sc.icon("circle-check", l.lx + 24.0, by + 1.0, 20.0, p.accent, 2.0);
        c.paragraph(l.lx + 24.0 + 34.0, by, text_w, s, 15.0, p.text_dim);
        by += h + 14.0;
    }
    card.bottom()
}

// ───────────────────────── Widgets ─────────────────────────

/// Start / stop button and "Running" pill of a widget card; returns the y below the button.
fn widget_controls(c: &mut Ctx, card: Rect, x: f32, y: f32, w: f32, toggle: u32, running: bool) -> f32 {
    if running {
        let p = c.p;
        let label = c.t("Running", "Çalışıyor");
        let pw = c.eng.text_width(label, 13.0, 600, 0.0) + 22.0;
        let pill = Rect::new(card.right() - 24.0 - pw, card.y + 29.0, pw, 24.0);
        c.sc.rect(pill, 8.0, p.green_bg);
        c.sc.text_mid(pill.cx(), pill.cy(), label, &Text::new(13.0, 600, p.green).mid());
    }
    let (label, kind, icon) = if running {
        (c.t("Stop / Clock", "Durdur / Saat"), ButtonKind::Secondary, "circle-stop")
    } else {
        (c.t("Start on the OLED", "OLED'de başlat"), ButtonKind::Primary, "circle-play")
    };
    c.button(Rect::new(x, y, w.min(320.0), 44.0), toggle, label, kind, Some(icon));
    y + 44.0 + 22.0
}

fn widget_card_height(desc_h: f32, groups: &[&ChipGroup]) -> f32 {
    79.0 + desc_h + 16.0 + 44.0 + 22.0 + groups.iter().map(|g| g.height()).sum::<f32>() + 8.0
}

fn widgets(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let text_w = l.lw - 48.0;
    let x = l.lx + 24.0;
    let muted = c.p.text_muted;
    let s = |c: &Ctx, en: &str, tr: &str| c.t(en, tr).to_owned();

    // ── Screen Mirror (SteelClock's screen_mirror widget) ──
    let running = c.checked(ids::WIDGET_SCREEN_ON);
    let desc = c.t(
        "Shows your screen on the OLED, scaled to 128×64 and converted to black and white. From SteelClock (screen_mirror).",
        "Ekranınızı 128×64'e ölçekleyip siyah-beyaza çevirerek OLED'de gösterir. SteelClock'tan (screen_mirror).",
    );
    let desc_h = c.paragraph_height(text_w, desc, 14.0);
    let scale = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::SCREEN_SCALE_BASE, s(c, "Fit", "Sığdır"), Some("maximize-2")),
            (ids::SCREEN_SCALE_BASE + 1, s(c, "Fill", "Doldur"), Some("crop")),
            (ids::SCREEN_SCALE_BASE + 2, s(c, "Stretch", "Uzat"), Some("move")),
        ],
        3,
    );
    let dither = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::SCREEN_DITHER_BASE, "Floyd–Steinberg".to_owned(), None),
            (ids::SCREEN_DITHER_BASE + 1, s(c, "Ordered", "Düzenli"), None),
            (ids::SCREEN_DITHER_BASE + 2, s(c, "None", "Yok"), None),
        ],
        3,
    );
    let display = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::SCREEN_DISPLAY_PRIMARY, s(c, "Primary display", "Ana ekran"), Some("monitor")),
            (ids::SCREEN_DISPLAY_ALL, s(c, "All displays", "Tüm ekranlar"), Some("layout-grid")),
        ],
        2,
    );
    let fps = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::SCREEN_FPS_BASE, "10 fps".to_owned(), None),
            (ids::SCREEN_FPS_BASE + 1, "15 fps".to_owned(), None),
            (ids::SCREEN_FPS_BASE + 2, "30 fps".to_owned(), None),
        ],
        3,
    );
    let card = Rect::new(l.lx, y, l.lw, widget_card_height(desc_h, &[&scale, &dither, &display, &fps]));
    let by = c.card(card, "screen-share", Tone::Blue, c.t("Screen Mirror", "Ekran yansıtma"));
    let after = c.paragraph(x, by - 4.0, text_w, desc, 14.0, muted);
    let mut gy = widget_controls(c, card, x, after + 16.0, text_w, ids::WIDGET_SCREEN, running);
    gy = scale.draw(c, x, gy, c.t("Scale", "Ölçek"));
    gy = dither.draw(c, x, gy, c.t("Dither", "Dither"));
    gy = display.draw(c, x, gy, c.t("Display", "Ekran"));
    fps.draw(c, x, gy, c.t("Frame rate", "Kare hızı"));
    let mut bottom = card.bottom() + GAP;

    // ── Webcam Mirror (GxOled) ──
    let running = c.checked(ids::WIDGET_WEBCAM_ON);
    let desc = c.t(
        "Shows your webcam on the OLED. The camera is used only while this runs; nothing is recorded or sent anywhere.",
        "Webcam görüntünüzü OLED'de gösterir. Kamera yalnızca bu çalışırken kullanılır; hiçbir şey kaydedilmez veya gönderilmez.",
    );
    let desc_h = c.paragraph_height(text_w, desc, 14.0);
    let wscale = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::WEBCAM_SCALE_BASE, s(c, "Fit", "Sığdır"), Some("maximize-2")),
            (ids::WEBCAM_SCALE_BASE + 1, s(c, "Fill", "Doldur"), Some("crop")),
            (ids::WEBCAM_SCALE_BASE + 2, s(c, "Stretch", "Uzat"), Some("move")),
        ],
        3,
    );
    let wdither = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::WEBCAM_DITHER_BASE, "Floyd–Steinberg".to_owned(), None),
            (ids::WEBCAM_DITHER_BASE + 1, "Atkinson".to_owned(), None),
            (ids::WEBCAM_DITHER_BASE + 2, s(c, "Ordered", "Düzenli"), None),
            (ids::WEBCAM_DITHER_BASE + 3, s(c, "Threshold", "Eşik"), None),
        ],
        4,
    );
    let options = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::WEBCAM_MIRROR, s(c, "Mirror image", "Ayna görüntüsü"), Some("flip-horizontal-2")),
            (ids::WEBCAM_AUTO_LEVELS, s(c, "Auto levels", "Otomatik seviye"), Some("wand-sparkles")),
        ],
        2,
    );
    let camera = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::WEBCAM_CAMERA_BASE, s(c, "Camera 1", "Kamera 1"), Some("webcam")),
            (ids::WEBCAM_CAMERA_BASE + 1, s(c, "Camera 2", "Kamera 2"), Some("webcam")),
            (ids::WEBCAM_CAMERA_BASE + 2, s(c, "Camera 3", "Kamera 3"), Some("webcam")),
        ],
        3,
    );
    let card = Rect::new(l.lx, bottom, l.lw, widget_card_height(desc_h, &[&wscale, &wdither, &options, &camera]));
    let by = c.card(card, "webcam", Tone::Violet, c.t("Webcam Mirror", "Webcam yansıtma"));
    let after = c.paragraph(x, by - 4.0, text_w, desc, 14.0, muted);
    let mut gy = widget_controls(c, card, x, after + 16.0, text_w, ids::WIDGET_WEBCAM, running);
    gy = wscale.draw(c, x, gy, c.t("Scale", "Ölçek"));
    gy = wdither.draw(c, x, gy, c.t("Dither", "Dither"));
    gy = options.draw(c, x, gy, c.t("Picture", "Görüntü"));
    camera.draw(c, x, gy, c.t("Camera", "Kamera"));
    bottom = card.bottom() + GAP;

    // ── System Monitor (v0.8.0) ──
    let running = c.checked(ids::WIDGET_MONITOR_ON);
    let desc = c.t(
        "CPU, GPU and memory load and temperatures, and the frame rate of the running game. GxOled measures the load (and the temperature of an NVIDIA or AMD graphics card) itself. Windows gives other programs no CPU temperature: it comes from a sensor app you run — MSI Afterburner, Core Temp, HWiNFO, AIDA64 or LibreHardwareMonitor; FPS from RivaTuner (RTSS). A value nobody provides shows as --.",
        "CPU, GPU ve bellek yükü ile sıcaklıklar ve çalışan oyunun kare hızı. Yükü (ve NVIDIA ya da AMD ekran kartının sıcaklığını) GxOled kendisi ölçer. Windows işlemci sıcaklığını diğer programlara vermez: çalıştırdığınız bir sensör uygulamasından gelir — MSI Afterburner, Core Temp, HWiNFO, AIDA64 veya LibreHardwareMonitor; FPS ise RivaTuner'dan (RTSS). Hiçbir uygulamanın vermediği bir değer -- olarak görünür.",
    );
    let desc_h = c.paragraph_height(text_w, desc, 14.0);
    let mstyles = [
        (ids::MONITOR_STYLE_BASE, s(c, "3 columns", "3 sütun")),
        (ids::MONITOR_STYLE_BASE + 1, s(c, "Meter bars", "Gösterge çubukları")),
        (ids::MONITOR_STYLE_BASE + 2, s(c, "Compact split", "Kompakt bölmeli")),
        (ids::MONITOR_STYLE_BASE + 3, s(c, "History graphs", "Geçmiş grafikleri")),
    ];
    let extra = ChipGroup::new(c, text_w, vec![(ids::MONITOR_FPS, s(c, "Third column: FPS (else installed memory)", "Üçüncü sütun: FPS (yoksa toplam bellek)"), Some("gauge"))], 1);
    let sources = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::MONITOR_SRC_HWINFO, "HWiNFO".to_owned(), Some("thermometer")),
            (ids::MONITOR_SRC_AIDA64, "AIDA64".to_owned(), Some("thermometer")),
            (ids::MONITOR_SRC_LHM, "LibreHardwareMonitor".to_owned(), Some("thermometer")),
            (ids::MONITOR_SRC_RTSS, "Afterburner / RTSS".to_owned(), Some("gauge")),
            (ids::MONITOR_SRC_CORETEMP, "Core Temp".to_owned(), Some("thermometer")),
        ],
        2,
    );
    let note = c.t(
        "MSI Afterburner: Settings → Monitoring → tick CPU temperature. Core Temp, RTSS: just run them. HWiNFO: Settings → Shared Memory Support (the free version turns it off after 12 hours). AIDA64: Preferences → External Applications → Enable shared memory. LibreHardwareMonitor: Options → Remote Web Server → Run (port 8085, read on this PC only). CPUID HWMonitor offers no interface other programs can read.",
        "MSI Afterburner: Ayarlar → İzleme → CPU sıcaklığını işaretleyin. Core Temp, RTSS: çalıştırmanız yeterli. HWiNFO: Ayarlar → Shared Memory Support (ücretsiz sürüm 12 saat sonra kapatır). AIDA64: Preferences → External Applications → Enable shared memory. LibreHardwareMonitor: Options → Remote Web Server → Run (8085 portu, yalnızca bu bilgisayarda okunur). CPUID HWMonitor başka programların okuyabileceği bir arayüz sunmaz.",
    );
    let note_h = c.paragraph_height(text_w, note, 13.0);
    let card = Rect::new(l.lx, bottom, l.lw, widget_card_height(desc_h, &[&extra, &sources]) + note_h + 12.0);
    let by = c.card(card, "cpu", Tone::Green, c.t("System Monitor", "Sistem monitörü"));
    let after = c.paragraph(x, by - 4.0, text_w, desc, 14.0, muted);
    let mut gy = widget_controls(c, card, x, after + 16.0, text_w, ids::WIDGET_MONITOR, running);
    gy = extra.draw(c, x, gy, c.t("Layout", "Düzen"));
    gy = sources.draw(c, x, gy, c.t("Read from", "Okunacak uygulamalar"));
    c.paragraph(x, gy - 6.0, text_w, note, 13.0, muted);
    let title = c.t("System monitor style", "Sistem monitörü görünümü");
    let gal = gallery(c, l, card.bottom() + GAP, "activity", Tone::Green, title, &mstyles);
    bottom = gal.bottom() + GAP;

    // ── Volume (v0.9.0) ──
    let running = c.checked(ids::WIDGET_VOLUME_ON);
    let desc = c.t(
        "The Windows volume of your default speakers or headphones, and a live left / right level meter of what is playing. Read only: GxOled never changes the volume.",
        "Varsayılan hoparlör veya kulaklığınızın Windows ses seviyesi ve çalan sesin canlı sol / sağ seviye göstergesi. Yalnızca okur: GxOled ses seviyesini değiştirmez.",
    );
    let desc_h = c.paragraph_height(text_w, desc, 14.0);
    let card = Rect::new(l.lx, bottom, l.lw, widget_card_height(desc_h, &[]));
    let by = c.card(card, "volume-2", Tone::Blue, c.t("Volume", "Ses seviyesi"));
    let after = c.paragraph(x, by - 4.0, text_w, desc, 14.0, muted);
    widget_controls(c, card, x, after + 16.0, text_w, ids::WIDGET_VOLUME, running);
    bottom = card.bottom() + GAP;

    // ── Calculator (v0.8.0) ──
    let running = c.checked(ids::WIDGET_CALC_ON);
    let desc = c.t(
        "A calculator on the OLED. Type with the keypad below, with your keyboard while this page is open, or — if you allow it — with the numeric keypad in any app while the calculator runs.",
        "OLED'de bir hesap makinesi. Aşağıdaki tuşlarla, bu sayfa açıkken klavyenizle ya da — izin verirseniz — hesap makinesi çalışırken her uygulamada sayısal tuş takımıyla yazın.",
    );
    let desc_h = c.paragraph_height(text_w, desc, 14.0);
    let opts = ChipGroup::new(
        c,
        text_w,
        vec![
            (ids::CALC_CAPTURE, s(c, "Numeric keypad types into it in every app while it runs", "Çalışırken sayısal tuş takımı her uygulamada ona yazar"), Some("keyboard")),
            (ids::CALC_HOTKEY, s(c, "Ctrl+Insert starts / stops it from anywhere", "Ctrl+Insert her yerden başlatır / durdurur"), Some("keyboard")),
        ],
        1,
    );
    let key_h = 40.0;
    let pad_h = 5.0 * key_h + 4.0 * 8.0;
    let card = Rect::new(l.lx, bottom, l.lw, widget_card_height(desc_h, &[&opts]) + pad_h + 18.0);
    let by = c.card(card, "calculator", Tone::Orange, c.t("Calculator", "Hesap makinesi"));
    let after = c.paragraph(x, by - 4.0, text_w, desc, 14.0, muted);
    let mut gy = widget_controls(c, card, x, after + 16.0, text_w, ids::WIDGET_CALC, running);
    gy = opts.draw(c, x, gy, c.t("Keyboard", "Klavye"));
    // Keypad: 4 columns × 5 rows, at most 360 du wide.
    let pad_w = text_w.min(360.0);
    let kw = (pad_w - 3.0 * 8.0) / 4.0;
    for (i, key) in ids::CALC_KEYS.iter().enumerate() {
        let (col, row) = ((i % 4) as f32, (i / 4) as f32);
        let r = Rect::new(x + col * (kw + 8.0), gy + row * (key_h + 8.0), kw, key_h);
        let label = match key {
            'C' => "C".to_owned(),
            'E' => "CE".to_owned(),
            '<' => "←".to_owned(),
            '*' => "×".to_owned(),
            '/' => "÷".to_owned(),
            '-' => "−".to_owned(),
            '(' => "( )".to_owned(),
            other => other.to_string(),
        };
        let kind = if *key == '=' { ButtonKind::Primary } else { ButtonKind::Secondary };
        c.button(r, ids::CALC_KEY_BASE + i as u32, &label, kind, None);
    }
    card.bottom()
}

// ───────────────────────── About ─────────────────────────

fn about_left(c: &mut Ctx, l: &Layout, y: f32) -> f32 {
    let p = c.p;
    let text_w = l.lw - 48.0;
    let hw = (text_w - 14.0) / 2.0;
    let stack = hw < 230.0;
    let card = Rect::new(l.lx, y, l.lw, 79.0 + 24.0 + if stack { 44.0 * 2.0 + 12.0 } else { 44.0 } + 24.0);
    let by = c.card(card, "info", Tone::Orange, "GxOled Advanced");
    c.sc.text_mid(l.lx + 24.0, by + 2.0, &format!("{} · Bocha-Boston", c.m.version), &Text::new(15.0, 500, p.text_dim));
    let bt = by + 24.0;
    let (b1, b2) = if stack {
        (Rect::new(l.lx + 24.0, bt, text_w, 44.0), Rect::new(l.lx + 24.0, bt + 56.0, text_w, 44.0))
    } else {
        (Rect::new(l.lx + 24.0, bt, hw, 44.0), Rect::new(l.lx + 24.0 + hw + 14.0, bt, hw, 44.0))
    };
    c.button(b1, ids::GITHUB, "GitHub · GxOled Advanced", ButtonKind::Secondary, Some("git-branch"));
    c.button(b2, ids::KOFI, "Ko-fi · Support GxOled", ButtonKind::Primary, Some("heart"));

    // Credits: the projects GxOled was inspired by, the people who contributed code (v1.1.0), the fonts / icons and
    // the main libraries it uses, in small print.
    let inspired: [(&str, &str, &str); 4] = [
        ("JerwuQu/ggoled", "the base station's protocol", "baz istasyonu protokolü"),
        ("pozitronik/steelclock-go", "animations and widgets", "animasyonlar ve eklentiler"),
        ("0z-zy/OLED_Customizer", "clock, media and monitor designs", "saat, medya ve izleyici tasarımları"),
        ("D4rkTT/GGIF-Studio", "GIF processing", "GIF işleme"),
    ];
    let contributed: [(&str, &str, &str); 1] = [(
        "fraustiz",
        "AMD GPU temperature, batteries, Sonar audio, shut-down, HID queries",
        "AMD GPU sıcaklığı, piller, Sonar sesi, kapanış, HID sorguları",
    )];
    let fonts = "Inter · Pixel Operator · DejaVu Sans · Tiny5 · DSEG14 · Lucide";
    let libs = "SDL3 · hidapi · resvg · windows-rs · image · gopsutil · go-wca · go-dsp";
    let (size, line_h) = (13.5, 21.0);
    let name_style = Text::new(size, 600, p.text_dim);
    let desc_style = Text::new(size, 400, p.text_muted);
    let caption = Text::new(12.0, 600, p.text_muted).spaced(1.5);
    // A description that does not fit beside its name goes on its own line.
    let gap = 6.0;
    let rows_of = |c: &Ctx, list: &[(&'static str, &'static str, &'static str)]| -> Vec<(&'static str, String, bool)> {
        list.iter()
            .map(|(name, en, tr)| {
                let desc = format!("— {}", c.t(en, tr));
                let wide = c.eng.text_width(name, size, 600, 0.0) + gap + c.eng.text_width(&desc, size, 400, 0.0) > text_w;
                (*name, desc, wide)
            })
            .collect()
    };
    let inspired_rows = rows_of(c, &inspired);
    let contributor_rows = rows_of(c, &contributed);
    let lines_of = |rows: &[(&str, String, bool)]| rows.iter().map(|r| if r.2 { 2.0 } else { 1.0 }).sum::<f32>();
    let fonts_h = c.paragraph_height(text_w, fonts, size);
    let libs_h = c.paragraph_height(text_w, libs, size);
    let y2 = card.bottom() + GAP;
    // Each list is a caption (22) and its lines; the space between two blocks is 14 - line_h / 2 (see the drawing).
    let between = 14.0 - line_h / 2.0;
    let card2 = Rect::new(
        l.lx,
        y2,
        l.lw,
        79.0 + 2.0
            + 22.0
            + lines_of(&inspired_rows) * line_h
            + between
            + 22.0
            + lines_of(&contributor_rows) * line_h
            + between
            + 10.0
            + fonts_h
            + 14.0
            + 10.0
            + libs_h
            + 22.0,
    );
    let by = c.card(card2, "heart-handshake", Tone::Red, c.t("Credits", "Teşekkürler"));
    let x = l.lx + 24.0;
    let mut cy = by + 2.0;
    for (title, rows) in [(c.t("Inspired by", "Esinlenilen projeler"), &inspired_rows), (c.t("Contributors", "Katkıda bulunanlar"), &contributor_rows)] {
        c.sc.text_mid(x, cy, &c.lang().upper(title), &caption);
        cy += 22.0;
        for (name, desc, wide) in rows.iter() {
            c.sc.text_mid(x, cy, name, &name_style);
            if *wide {
                cy += line_h;
                let shown = c.fit(desc.trim_start_matches("— "), size, 400, text_w - 12.0);
                c.sc.text_mid(x + 12.0, cy, &shown, &desc_style);
            } else {
                c.sc.text_mid(x + c.eng.text_width(name, size, 600, 0.0) + gap, cy, desc, &desc_style);
            }
            cy += line_h;
        }
        cy += between;
    }
    c.sc.text_mid(x, cy, &c.lang().upper(c.t("Fonts and icons", "Yazı tipleri ve simgeler")), &caption);
    let cy = c.paragraph(x, cy + 10.0, text_w, fonts, size, p.text_muted) + 14.0;
    c.sc.text_mid(x, cy, &c.lang().upper(c.t("Libraries", "Kütüphaneler")), &caption);
    c.paragraph(x, cy + 10.0, text_w, libs, size, p.text_muted);

    let lic = c.t(
        "GxOled is free software under the GNU GPL v3. Every component and its licence: THIRD_PARTY_NOTICES.md, next to each download.",
        "GxOled, GNU GPL v3 altında özgür yazılımdır. Tüm bileşenler ve lisansları: THIRD_PARTY_NOTICES.md, her indirmenin yanında.",
    );
    let h2 = c.paragraph_height(text_w, lic, 13.5);
    let y3 = card2.bottom() + GAP;
    let card3 = Rect::new(l.lx, y3, l.lw, 79.0 + h2 + 24.0);
    let by = c.card(card3, "badge-check", Tone::Green, c.t("License & third-party", "Lisans ve üçüncü taraf"));
    c.paragraph(l.lx + 24.0, by - 6.0, text_w, lic, 13.5, p.text_muted);
    card3.bottom()
}

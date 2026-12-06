//! Action identifiers. Most of them are the numeric control ids of the classic Win32 window (removed in v1.1.0),
//! which is why they look scattered; the application maps them to `MenuEvent`s (`modern_ui::menu_event_for`).

pub const MODE_TRAY: u32 = 300;
pub const MODE_WINDOW: u32 = 301;
pub const MODE_HYBRID: u32 = 302;

pub const STYLE_DIGITAL: u32 = 310;
pub const STYLE_DIGITAL_BOLD: u32 = 311;
pub const STYLE_ANALOG_ROUND: u32 = 312;
pub const STYLE_ANALOG_SQUARE: u32 = 313;
pub const STYLE_CASIO: u32 = 314;
// v0.8.0: designs recreated from OLED_Customizer; 346 is the segment clock since v0.9.0 (Minimal Pill before).
pub const STYLE_CLEAN: u32 = 340;
pub const STYLE_BIG_BOLD: u32 = 341;
pub const STYLE_SPLIT: u32 = 342;
pub const STYLE_RIGHT_CAL: u32 = 343;
pub const STYLE_MODERN_ANALOG: u32 = 344;
pub const STYLE_MODERN_SQUARE: u32 = 345;
pub const STYLE_SEGMENT: u32 = 346;
/// Every clock style, in gallery order: left to right (v1.0.0 order; `ConfigClockStyle::ALL` in the app has the same
/// order).
pub const CLOCK_STYLES: [u32; 12] = [
    STYLE_DIGITAL,
    STYLE_DIGITAL_BOLD,
    STYLE_BIG_BOLD,
    STYLE_SEGMENT,
    STYLE_CASIO,
    STYLE_ANALOG_ROUND,
    STYLE_ANALOG_SQUARE,
    STYLE_MODERN_ANALOG,
    STYLE_MODERN_SQUARE,
    STYLE_CLEAN,
    STYLE_SPLIT,
    STYLE_RIGHT_CAL,
];

pub const TIME_OFF: u32 = 320;
pub const TIME_24: u32 = 321;
pub const TIME_12: u32 = 322;

pub const LANG_EN: u32 = 380;
pub const LANG_TR: u32 = 381;
pub const THEME_LIGHT: u32 = 390;
pub const THEME_DARK: u32 = 391;
// v1.1.0: more themes, in the place of the classic window's switch (392 / 393 were Modern / Classic).
pub const THEME_BLACK: u32 = 392;
pub const THEME_ARCTIC: u32 = 393;
pub const THEME_CRIMSON: u32 = 394;
pub const THEME_VIOLET: u32 = 395;
pub const THEME_SAND: u32 = 396;
/// The theme tiles, in the order of `theme::ThemeId::ALL`.
pub const THEMES: [u32; 7] = [THEME_DARK, THEME_LIGHT, THEME_BLACK, THEME_ARCTIC, THEME_CRIMSON, THEME_VIOLET, THEME_SAND];

pub const IDLE: u32 = 354;
pub const MEDIA: u32 = 355;
pub const GITHUB: u32 = 369;
pub const KOFI: u32 = 370;
pub const QUIT: u32 = 371;
pub const PROFILE_EDIT: u32 = 372;
pub const PROFILE_SELECT: u32 = 601;
pub const PROFILE_NEW: u32 = 602;
pub const PROFILE_IMPORT: u32 = 603;
pub const PROFILE_DELETE: u32 = 604;
pub const PROFILE_EXPORT: u32 = 605;
pub const STARTUP: u32 = 606;

pub const SHIFT_OFF: u32 = 620;
pub const SHIFT_LOW: u32 = 621;
pub const SHIFT_HIGH: u32 = 622;
pub const BURN_OFF: u32 = 625;
pub const BURN_WIDE: u32 = 626;
pub const BURN_NO_OVERLAP: u32 = 627;
pub const NOTIFY_OFF: u32 = 651;
pub const NOTIFY_NOTIFY: u32 = 652;
pub const NOTIFY_ALWAYS: u32 = 653;
pub const NOTIFY_CONNECTED: u32 = 654;
pub const NOTIFY_DISCONNECTED: u32 = 655;
/// Battery indicator over every screen: off, on change, when the headset is low, always.
pub const BATTERY_OFF: u32 = 656;
pub const BATTERY_CHANGE: u32 = 657;
pub const BATTERY_LOW: u32 = 658;
pub const BATTERY_ALWAYS: u32 = 659;
/// 690..=693: how long a change shows the battery indicator, one per entry of `pages::BATTERY_SECS` (v1.1.0).
pub const BATTERY_SECS_BASE: u32 = 690;
pub const QUIT_SCREENSAVER: u32 = 660;
pub const QUIT_STOCK_UI: u32 = 661;
/// 670..=676, one per entry of the volume-screen-time choices.
pub const VOLUME_HOLD_BASE: u32 = 670;
pub const BRIGHTNESS: u32 = 680;

pub const GIF_ADD: u32 = 6060;
pub const GIF_TOGGLE: u32 = 6061;
pub const ANIM_STOP: u32 = 6062;

// GIF Studio editor. Chips are radio groups / toggles in `UiModel::checked`; sliders live in `UiModel::studio`.
pub const STUDIO_OPEN: u32 = 6100;
pub const STUDIO_SAVE: u32 = 6101;
pub const STUDIO_EXPORT: u32 = 6102;
pub const STUDIO_RESET: u32 = 6103;
/// Play / pause of the editor's previews.
pub const STUDIO_PREVIEW_TOGGLE: u32 = 6104;
/// Removes the loaded GIF and puts the sample GIF back (with Cover).
pub const STUDIO_EJECT: u32 = 6105;
pub const STUDIO_FIT_CONTAIN: u32 = 6110;
pub const STUDIO_FIT_COVER: u32 = 6111;
pub const STUDIO_FIT_STRETCH: u32 = 6112;
/// 6115..=6118 = 0°, 90°, 180°, 270°.
pub const STUDIO_ROTATE_BASE: u32 = 6115;
pub const STUDIO_FLIP_H: u32 = 6120;
pub const STUDIO_FLIP_V: u32 = 6121;
pub const STUDIO_BG_BLACK: u32 = 6125;
pub const STUDIO_BG_WHITE: u32 = 6126;
pub const STUDIO_INPUT_INVERT: u32 = 6127;
pub const STUDIO_NORMALIZE: u32 = 6128;
pub const STUDIO_INVERT: u32 = 6129;
/// 6130..=6134 = Floyd-Steinberg, Atkinson, Ordered, Threshold, None.
pub const STUDIO_DITHER_BASE: u32 = 6130;
pub const STUDIO_LOOP: u32 = 6140;
/// One id per slider of `StudioModel::sliders`: `STUDIO_SLIDER_BASE + index`.
pub const STUDIO_SLIDER_BASE: u32 = 6200;
/// Number of studio sliders (zoom, shift x/y, brightness, contrast, gamma, threshold, speed, min frame, first/last frame).
pub const STUDIO_SLIDER_COUNT: usize = 11;

// Media page (v0.7.0).
/// Audio visualizer while media plays (toggle).
pub const VISUALIZER: u32 = 6350;
/// Where the visualizer listens (Media page, v1.1.0): the output that plays, or the one chosen in the list below.
pub const AUDIO_SOURCE_AUTO: u32 = 6351;
pub const AUDIO_SOURCE_MANUAL: u32 = 6352;
/// 6420..6435: the rows of the list of outputs (`UiModel::audio_outputs`), shown with `AUDIO_SOURCE_MANUAL`.
pub const AUDIO_OUTPUT_BASE: u32 = 6420;
pub const AUDIO_OUTPUT_MAX: u32 = 16;
/// 6355..=6357 = classic text, Modern Card, Centered Studio.
pub const MEDIA_STYLE_BASE: u32 = 6355;
pub const MEDIA_STYLE_COUNT: u32 = 3;

// Widgets page (v0.7.0).
/// Start / stop buttons.
pub const WIDGET_SCREEN: u32 = 6300;
pub const WIDGET_WEBCAM: u32 = 6301;
/// In `UiModel::checked` while the widget runs (not clickable).
pub const WIDGET_SCREEN_ON: u32 = 6302;
pub const WIDGET_WEBCAM_ON: u32 = 6303;
/// 6310..=6312 = fit, fill, stretch.
pub const SCREEN_SCALE_BASE: u32 = 6310;
/// 6315..=6317 = Floyd-Steinberg, ordered, none.
pub const SCREEN_DITHER_BASE: u32 = 6315;
/// Primary display / all displays (radio).
pub const SCREEN_DISPLAY_PRIMARY: u32 = 6320;
pub const SCREEN_DISPLAY_ALL: u32 = 6321;
/// 6322..=6324 = 10, 15, 30 captures per second.
pub const SCREEN_FPS_BASE: u32 = 6322;
/// 6330..=6332 = fit, fill, stretch.
pub const WEBCAM_SCALE_BASE: u32 = 6330;
/// 6335..=6338 = Floyd-Steinberg, Atkinson, ordered, threshold.
pub const WEBCAM_DITHER_BASE: u32 = 6335;
pub const WEBCAM_MIRROR: u32 = 6340;
pub const WEBCAM_AUTO_LEVELS: u32 = 6341;
/// 6345..=6347 = camera 1, 2, 3.
pub const WEBCAM_CAMERA_BASE: u32 = 6345;

// Widgets page (v0.8.0): system monitor and calculator.
pub const WIDGET_MONITOR: u32 = 6304;
pub const WIDGET_CALC: u32 = 6305;
pub const WIDGET_MONITOR_ON: u32 = 6306;
pub const WIDGET_CALC_ON: u32 = 6307;
// v0.9.0: volume (master volume and level meter; no settings).
pub const WIDGET_VOLUME: u32 = 6308;
pub const WIDGET_VOLUME_ON: u32 = 6309;
/// 6360..=6363 = 3-Column, Meter Bars, Compact Split, History.
pub const MONITOR_STYLE_BASE: u32 = 6360;
pub const MONITOR_STYLE_COUNT: u32 = 4;
/// The third column shows the frame rate (RTSS) instead of the installed memory.
pub const MONITOR_FPS: u32 = 6364;
/// Sensor apps GxOled may read (toggles): HWiNFO, AIDA64, LibreHardwareMonitor, RivaTuner Statistics Server.
pub const MONITOR_SRC_HWINFO: u32 = 6365;
pub const MONITOR_SRC_AIDA64: u32 = 6366;
pub const MONITOR_SRC_LHM: u32 = 6367;
pub const MONITOR_SRC_RTSS: u32 = 6368;
/// While the calculator runs, the numeric keypad types into it in every app.
pub const CALC_CAPTURE: u32 = 6369;
/// Ctrl+Insert starts and stops the calculator from any app.
pub const CALC_HOTKEY: u32 = 6370;
/// v0.9.0: Core Temp as a sensor app of the System Monitor.
pub const MONITOR_SRC_CORETEMP: u32 = 6371;
/// Calculator keypad: `CALC_KEY_BASE + index` of [`CALC_KEYS`].
pub const CALC_KEY_BASE: u32 = 6380;
/// The keypad, row by row (`C` clear, `E` clear entry, `<` backspace).
pub const CALC_KEYS: [char; 20] = ['C', 'E', '<', '/', '7', '8', '9', '*', '4', '5', '6', '-', '1', '2', '3', '+', '(', '0', '.', '='];

/// Chips and toggles of the widget cards (not the start / stop buttons, not the calculator keys).
pub fn is_widget_setting(id: u32) -> bool {
    (SCREEN_SCALE_BASE..WEBCAM_CAMERA_BASE + 3).contains(&id) || (MONITOR_STYLE_BASE..=MONITOR_SRC_CORETEMP).contains(&id)
}

/// The calculator key of a keypad button id.
pub fn calc_key(id: u32) -> Option<char> {
    id.checked_sub(CALC_KEY_BASE).and_then(|i| CALC_KEYS.get(i as usize).copied())
}

pub const EDITOR_SAVE: u32 = 401;
pub const EDITOR_RESET: u32 = 402;
pub const EDITOR_IMPORT: u32 = 403;
pub const EDITOR_EXPORT: u32 = 404;
pub const EDITOR_FORMAT: u32 = 405;

/// Sidebar page buttons: `NAV_BASE + Page::index()`.
pub const NAV_BASE: u32 = 200;
/// Profile list rows: `LIST_BASE + row`.
pub const LIST_BASE: u32 = 7000;

/// Chips, toggles and buttons of the GIF Studio editor (sliders have their own event).
pub fn is_studio_action(id: u32) -> bool {
    (STUDIO_OPEN..STUDIO_SLIDER_BASE).contains(&id)
}

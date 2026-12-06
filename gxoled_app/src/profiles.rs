//! Animation profiles: SteelClock JSON files the embedded Go helper runs (v0.8.0 rules).
//!
//! - Up to 8 widgets of the types in [`ALLOWED_TYPES`], each with its own position; the helper composites them.
//! - Any display size from 1 × 1 to 512 × 512: profiles made for other SteelSeries screens (128 × 40 keyboards,
//!   128 × 36, 128 × 52 …) are centred on the 128 × 64 OLED, larger ones are scaled down.
//! - `refresh_rate_ms` 10 – 1000, at most 64 KiB, fonts given by name only.
//! - `config_name` is the profile's name in GxOled's lists (SteelClock uses the same key).
//!
//! Importing is lenient: widgets of a type GxOled does not run (weather, Telegram, Spotify … need the internet or
//! another program; screen and audio capture run from their own pages) are taken out and named, so the rest of
//! the profile still works. The editor is strict and says what is wrong. The Go helper checks everything again.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use crate::GoAnimation;
use serde_json::Value;

pub const MAX_WIDGETS: usize = 8;
pub const MAX_BYTES: usize = 65_536;
pub const MAX_DISPLAY: u64 = 512;
/// The name a new profile starts with.
pub const NEW_PROFILE_NAME: &str = "New Profile";

/// The widget types an animation profile may use: the Go helper's `visualTypes`. They draw procedurally or show
/// local state of this PC; none reads the screen, records the sound or reaches the network.
pub const ALLOWED_TYPES: [&str; 31] = [
    "matrix",
    "hyperspace",
    "starwars_intro",
    "game_of_life",
    "hacker_code",
    "gx_fire",
    "gx_snow",
    "gx_pong",
    "gx_bounce",
    "gx_fireworks",
    "gx_snake",
    "gx_breakout",
    "gx_blocks",
    "gx_plasma",
    "gx_wireframe",
    "gx_rain",
    "gx_lava",
    "gx_maze",
    "gx_aquarium",
    "clock",
    "cpu",
    "memory",
    "disk",
    "network",
    "gpu",
    "fps",
    "battery",
    "keyboard",
    "keyboard_layout",
    "volume",
    "volume_meter",
];

/// Why a SteelClock widget type does not run in a GxOled animation profile (`None` = it does, or it is unknown).
pub fn refusal(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "screen_mirror" | "audio_visualizer" => "reads the screen or the sound; it runs from its own page",
        "weather" | "telegram" | "telegram_counter" | "spotify" | "claude_code" | "local_llm_usage" | "doom" => {
            "needs the internet"
        }
        "beefweb" | "winamp" | "hwmon" | "bluetooth" | "clipboard" => "reads another program or private data",
        _ => return None,
    })
}

fn allowed(ty: &str) -> bool {
    ALLOWED_TYPES.contains(&ty)
}

/// The built-in profile text of an animation (the helper's embedded copy).
pub fn default_text(a: GoAnimation) -> &'static str {
    macro_rules! profile {
        ($f:literal) => {
            include_str!(concat!("../../go_animations/cmd/renderer/profiles/", $f))
        };
    }
    match a {
        GoAnimation::Matrix => profile!("matrix.json"),
        GoAnimation::Hyperspace => profile!("hyperspace.json"),
        GoAnimation::StarWars => profile!("starwars_intro.json"),
        GoAnimation::GameOfLife => profile!("game_of_life.json"),
        GoAnimation::HackerCode => profile!("hacker_code.json"),
        GoAnimation::Fire => profile!("gx_fire.json"),
        GoAnimation::Snowfall => profile!("gx_snow.json"),
        GoAnimation::Pong => profile!("gx_pong.json"),
        GoAnimation::Bounce => profile!("gx_bounce.json"),
        GoAnimation::Fireworks => profile!("gx_fireworks.json"),
        GoAnimation::Snake => profile!("gx_snake.json"),
        GoAnimation::Breakout => profile!("gx_breakout.json"),
        GoAnimation::Blocks => profile!("gx_blocks.json"),
        GoAnimation::Plasma => profile!("gx_plasma.json"),
        GoAnimation::Wireframe => profile!("gx_wireframe.json"),
        GoAnimation::Rain => profile!("gx_rain.json"),
        GoAnimation::LavaLamp => profile!("gx_lava.json"),
        GoAnimation::Maze => profile!("gx_maze.json"),
        GoAnimation::Aquarium => profile!("gx_aquarium.json"),
        GoAnimation::Custom => NEW_PROFILE,
    }
}

/// What "New" opens: a clean profile with one segment clock, named [`NEW_PROFILE_NAME`].
pub const NEW_PROFILE: &str = r#"{
  "config_name": "New Profile",
  "refresh_rate_ms": 100,
  "display": {
    "width": 128,
    "height": 64,
    "background": 0
  },
  "widgets": [
    {
      "type": "clock",
      "position": {
        "x": 0,
        "y": 0,
        "w": 128,
        "h": 64,
        "z": 0
      },
      "mode": "segment"
    }
  ]
}
"#;

/// The animation a profile's first widget makes it (one of the effects), or `Custom`.
pub fn kind_of(value: &Value) -> GoAnimation {
    match value["widgets"][0]["type"].as_str().unwrap_or("") {
        "matrix" => GoAnimation::Matrix,
        "hyperspace" => GoAnimation::Hyperspace,
        "starwars_intro" => GoAnimation::StarWars,
        "game_of_life" => GoAnimation::GameOfLife,
        "hacker_code" => GoAnimation::HackerCode,
        "gx_fire" => GoAnimation::Fire,
        "gx_snow" => GoAnimation::Snowfall,
        "gx_pong" => GoAnimation::Pong,
        "gx_bounce" => GoAnimation::Bounce,
        "gx_fireworks" => GoAnimation::Fireworks,
        "gx_snake" => GoAnimation::Snake,
        "gx_breakout" => GoAnimation::Breakout,
        "gx_blocks" => GoAnimation::Blocks,
        "gx_plasma" => GoAnimation::Plasma,
        "gx_wireframe" => GoAnimation::Wireframe,
        "gx_rain" => GoAnimation::Rain,
        "gx_lava" => GoAnimation::LavaLamp,
        "gx_maze" => GoAnimation::Maze,
        "gx_aquarium" => GoAnimation::Aquarium,
        _ => GoAnimation::Custom,
    }
}

/// Letters, digits, space, '-', '_' and '.', at most 64 characters, no "..", not a Windows device name (CON,
/// COM1.ttf …): the font names the Go helper accepts.
pub fn plain_font_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.contains("..")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || " -_.".contains(c))
        && !reserved_device_name(name)
}

/// CON, PRN, AUX, NUL, COM0-9, LPT0-9, also with an extension or trailing dots and spaces (as the helper checks).
fn reserved_device_name(name: &str) -> bool {
    let upper = name.trim_end_matches([' ', '.']).to_ascii_uppercase();
    let base = upper.split('.').next().unwrap_or("").trim_end();
    matches!(base, "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit())
}

fn dimension_ok(v: &Value) -> bool {
    v.as_u64().is_some_and(|n| (1..=MAX_DISPLAY).contains(&n))
}

/// Check a profile the way the Go helper does. Returns the animation it belongs to.
pub fn validate(text: &str) -> Result<GoAnimation, String> {
    if text.len() > MAX_BYTES {
        return Err("Profile exceeds 64 KiB".into());
    }
    let value: Value = serde_json::from_str(text).map_err(|e| format!("Invalid JSON: {e}"))?;
    let widgets = value["widgets"].as_array().map(|v| v.as_slice()).unwrap_or(&[]);
    if widgets.is_empty() || widgets.len() > MAX_WIDGETS {
        return Err(format!("A profile needs 1 to {MAX_WIDGETS} widgets"));
    }
    if !dimension_ok(&value["display"]["width"]) || !dimension_ok(&value["display"]["height"]) {
        return Err(format!("display.width and display.height must be 1 to {MAX_DISPLAY}"));
    }
    if !(10..=1000).contains(&value["refresh_rate_ms"].as_u64().unwrap_or(0)) {
        return Err("refresh_rate_ms must be 10 to 1000".into());
    }
    for w in widgets {
        let Some(ty) = w["type"].as_str() else {
            return Err("Every widget needs a type".into());
        };
        if !allowed(ty) {
            return Err(match refusal(ty) {
                Some(why) => format!("Widget type '{ty}' cannot be used in an animation profile: it {why}"),
                None => format!("Widget type '{ty}' is not known to GxOled"),
            });
        }
        let p = &w["position"];
        let side = |v: &Value| v.as_i64().is_some_and(|n| (1..=512).contains(&n));
        let place = |v: &Value| v.is_null() || v.as_i64().is_some_and(|n| (-512..=512).contains(&n));
        if !side(&p["w"]) || !side(&p["h"]) || !place(&p["x"]) || !place(&p["y"]) {
            return Err(format!(
                "Widget '{ty}': position w and h must be 1 to 512, x and y -512 to 512"
            ));
        }
        // A font is a name (internal or a Windows font), never a path: a UNC path would make Windows contact
        // another computer. The Go helper refuses the same.
        // "" is the default font, as in the helper.
        if let Some(font) = w["text"]["font"].as_str().filter(|f| !f.is_empty() && !plain_font_name(f)) {
            return Err(format!("Font '{font}' must be a font name, not a path"));
        }
    }
    // The helper skips widgets with "enabled": false and refuses a profile with nothing left.
    if widgets.iter().all(|w| w["enabled"].as_bool() == Some(false)) {
        return Err("Every widget of the profile is disabled (\"enabled\": false)".into());
    }
    Ok(kind_of(&value))
}

/// Prepare a profile from elsewhere (a SteelClock profile, an export of another GxOled): widgets GxOled does not
/// run are taken out, a missing refresh rate or display gets the SteelClock default, a missing name gets
/// `fallback_name`. Returns the profile text and what was changed, or why nothing of it can run.
pub fn sanitize_import(text: &str, fallback_name: &str) -> Result<(String, Vec<String>), String> {
    if text.len() > MAX_BYTES {
        return Err("Profile exceeds 64 KiB".into());
    }
    let mut value: Value = serde_json::from_str(text).map_err(|e| format!("Invalid JSON: {e}"))?;
    if !value.is_object() {
        return Err("A profile is a JSON object with \"widgets\"".into());
    }
    let mut notes = Vec::new();
    let widgets = value["widgets"].as_array().cloned().unwrap_or_default();
    let (keep, drop): (Vec<Value>, Vec<Value>) = widgets
        .into_iter()
        .partition(|w| w["type"].as_str().is_some_and(allowed));
    // One note per type, in the order of the file (a SteelClock profile can hold the same type several times).
    let mut left_out: Vec<(&str, usize)> = Vec::new();
    for w in &drop {
        let ty = w["type"].as_str().unwrap_or("?");
        match left_out.iter_mut().find(|(t, _)| *t == ty) {
            Some(entry) => entry.1 += 1,
            None => left_out.push((ty, 1)),
        }
    }
    for (ty, n) in left_out {
        let times = if n > 1 { format!(" ({n}×)") } else { String::new() };
        notes.push(match refusal(ty) {
            Some(why) => format!("'{ty}'{times} was left out: it {why}"),
            None => format!("'{ty}'{times} was left out: GxOled does not know this widget"),
        });
    }
    if keep.is_empty() {
        return Err(if notes.is_empty() {
            "The profile has no widgets".to_owned()
        } else {
            notes.join("; ")
        });
    }
    let kept = keep.len();
    value["widgets"] = Value::Array(keep.into_iter().take(MAX_WIDGETS).collect());
    if kept > MAX_WIDGETS {
        notes.push(format!("only the first {MAX_WIDGETS} widgets were kept"));
    }
    let refresh = value["refresh_rate_ms"].as_u64();
    if !refresh.is_some_and(|r| (10..=1000).contains(&r)) {
        value["refresh_rate_ms"] = Value::from(refresh.map_or(100, |r| r.clamp(10, 1000)));
    }
    if !dimension_ok(&value["display"]["width"]) || !dimension_ok(&value["display"]["height"]) {
        value["display"] = serde_json::json!({"width": 128, "height": 64, "background": 0});
        notes.push("the display was set to 128 × 64".to_owned());
    }
    if name_of_value(&value).is_none() {
        value["config_name"] = Value::from(clean_name(fallback_name));
    }
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())? + "\n";
    validate(&text)?;
    Ok((text, notes))
}

fn name_of_value(value: &Value) -> Option<String> {
    value["config_name"].as_str().map(clean_name).filter(|n| !n.is_empty())
}

/// A name as GxOled shows it: one line, at most 64 characters.
pub fn clean_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(64)
        .collect()
}

/// The profile's `config_name`, if it has one.
pub fn name_of(text: &str) -> Option<String> {
    serde_json::from_str::<Value>(text)
        .ok()
        .as_ref()
        .and_then(name_of_value)
}

/// `text` with its `config_name` set to `name`, leaving the rest of the text exactly as it was (the user's
/// layout and key order). An empty name removes nothing and changes nothing.
pub fn with_name(text: &str, name: &str) -> String {
    let name = clean_name(name);
    if name.is_empty() {
        return text.to_owned();
    }
    let literal = serde_json::to_string(&name).unwrap_or_else(|_| "\"\"".to_owned());
    if let Some(span) = config_name_value_span(text) {
        let mut out = String::with_capacity(text.len() + literal.len());
        out.push_str(&text[..span.0]);
        out.push_str(&literal);
        out.push_str(&text[span.1..]);
        return out;
    }
    // No name yet: insert it as the first key.
    match text.find('{') {
        Some(i) => {
            let rest = &text[i + 1..];
            let sep = if rest.trim_start().starts_with('}') { "" } else { "," };
            format!("{}\n  \"config_name\": {literal}{sep}{}", &text[..=i], rest)
        }
        None => text.to_owned(),
    }
}

/// Byte range of the value of the top-level "config_name" key (a string, or whatever else stands there: `null`,
/// a number …, so that it can be replaced). A "config_name" that is a value, not a key, is passed over.
fn config_name_value_span(text: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let (mut depth, mut i) = (0i32, 0usize);
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' => {
                let end = string_end(bytes, i)?;
                if depth == 1 && &text[i..=end] == "\"config_name\"" {
                    // After the key: optional spaces, ':', optional spaces, then the value.
                    let mut j = end + 1;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if bytes.get(j) == Some(&b':') {
                        j += 1;
                        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        return Some((j, value_end(bytes, j)?));
                    }
                }
                i = end;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// End (exclusive) of the JSON value that starts at `start`.
fn value_end(bytes: &[u8], start: usize) -> Option<usize> {
    match *bytes.get(start)? {
        b'"' => Some(string_end(bytes, start)? + 1),
        b'{' | b'[' => {
            let (mut depth, mut j) = (0i32, start);
            while j < bytes.len() {
                match bytes[j] {
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    b'"' => j = string_end(bytes, j)?,
                    _ => {}
                }
                j += 1;
            }
            None
        }
        _ => {
            let len = bytes[start..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.'))
                .count();
            (len > 0).then_some(start + len)
        }
    }
}

/// Index of the closing quote of the JSON string that starts at `start`.
fn string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut j = start + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b'"' => return Some(j),
            _ => j += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(ty: &str) -> Value {
        serde_json::json!({"type": ty, "position": {"x": 0, "y": 0, "w": 128, "h": 64}})
    }

    fn profile(widgets: Vec<Value>) -> String {
        serde_json::json!({"refresh_rate_ms": 33, "display": {"width": 128, "height": 64}, "widgets": widgets})
            .to_string()
    }

    #[test]
    fn every_built_in_is_valid_and_belongs_to_its_animation() {
        for a in GoAnimation::BUILTIN {
            let text = default_text(a);
            let kind = validate(text).unwrap_or_else(|e| panic!("{a:?}: {e}"));
            assert_eq!(kind, a, "{a:?}");
            assert!(!a.arg().is_empty() && a.arg() != "custom");
        }
        assert_eq!(validate(NEW_PROFILE), Ok(GoAnimation::Custom));
        assert_eq!(name_of(NEW_PROFILE).as_deref(), Some(NEW_PROFILE_NAME));
    }

    /// Moved from the classic settings window's tests (v1.1.0).
    #[test]
    fn layered_profiles_are_accepted_and_capture_types_paths_and_too_many_widgets_are_not() {
        let w = |ty: &str, extra: &str| format!(r#"{{"type":"{ty}","position":{{"x":0,"y":0,"w":128,"h":64}}{extra}}}"#);
        let p = |widgets: Vec<String>| format!(r#"{{"refresh_rate_ms":33,"display":{{"width":128,"height":64}},"widgets":[{}]}}"#, widgets.join(","));
        assert_eq!(validate(&p(vec![w("game_of_life", ""), w("hacker_code", r#","text":{"font":"3x5"}"#)])), Ok(GoAnimation::GameOfLife));
        assert!(validate(&p(vec![w("matrix", ""), w("screen_mirror", "")])).is_err());
        assert!(validate(&p(vec![w("audio_visualizer", "")])).is_err());
        assert!(validate(&p((0..9).map(|_| w("matrix", "")).collect())).is_err());
        let unc = w("hacker_code", r#","text":{"font":"\\\\host\\share\\x.ttf"}"#);
        assert!(validate(&p(vec![unc])).unwrap_err().contains("font name"));
        assert!(validate(&p(vec![w("hacker_code", r#","text":{"font":"C:/x.ttf"}"#)])).is_err());
        assert!(validate(&p(vec![w("hacker_code", r#","text":{"font":"consolas"}"#)])).is_ok());
    }

    #[test]
    fn the_rules_of_the_helper() {
        assert!(validate(&profile(vec![w("clock"), w("gx_snow")])).is_ok());
        assert!(validate(&profile(vec![])).is_err());
        assert!(validate(&profile(vec![w("matrix"); 9])).is_err());
        let err = validate(&profile(vec![w("matrix"), w("weather")])).unwrap_err();
        assert!(err.contains("internet"), "{err}");
        let err = validate(&profile(vec![w("screen_mirror")])).unwrap_err();
        assert!(err.contains("own page"), "{err}");
        assert!(
            validate(&profile(vec![w("teleport")]))
                .unwrap_err()
                .contains("not known")
        );
        let keyboard = serde_json::json!({"refresh_rate_ms": 100, "display": {"width": 128, "height": 40}, "widgets": [w("clock")]}).to_string();
        assert!(
            validate(&keyboard).is_ok(),
            "other screen sizes are centred by the helper"
        );
        let huge = serde_json::json!({"refresh_rate_ms": 100, "display": {"width": 9999, "height": 40}, "widgets": [w("clock")]}).to_string();
        assert!(validate(&huge).is_err());
        let slow = serde_json::json!({"refresh_rate_ms": 5000, "display": {"width": 128, "height": 64}, "widgets": [w("clock")]}).to_string();
        assert!(validate(&slow).is_err());
        let font = serde_json::json!({"refresh_rate_ms": 100, "display": {"width": 128, "height": 64},
            "widgets": [{"type": "clock", "position": {"w": 128, "h": 64}, "text": {"font": "\\\\host\\share\\x.ttf"}}]})
        .to_string();
        assert!(validate(&font).unwrap_err().contains("font name"));
        let null_font = serde_json::json!({"refresh_rate_ms": 100, "display": {"width": 128, "height": 64},
            "widgets": [{"type": "clock", "position": {"w": 128, "h": 64}, "text": {"font": null}}]})
        .to_string();
        assert!(
            validate(&null_font).is_ok(),
            "SteelClock writes null for the default font"
        );
        assert_eq!(
            validate(&profile(vec![w("gx_fire"), w("clock")])),
            Ok(GoAnimation::Fire)
        );
        assert_eq!(validate(&profile(vec![w("cpu")])), Ok(GoAnimation::Custom));
        let off = |ty: &str| {
            let mut v = w(ty);
            v["enabled"] = Value::from(false);
            v
        };
        assert!(validate(&profile(vec![off("clock"), off("cpu")])).unwrap_err().contains("disabled"));
        assert!(validate(&profile(vec![off("clock"), w("cpu")])).is_ok());
        let default_font = serde_json::json!({"refresh_rate_ms": 100, "display": {"width": 128, "height": 64},
            "widgets": [{"type": "clock", "position": {"w": 128, "h": 64}, "text": {"font": ""}}]})
        .to_string();
        assert!(validate(&default_font).is_ok(), "an empty font is the default font");
        for name in ["CON", "nul", "COM1", "lpt9", "COM1.ttf", "CON .ttf", "AUX. "] {
            assert!(!plain_font_name(name), "{name}");
        }
        for name in ["COM10", "console", "Lpt", "arial", "Courier New", "my-font_2.ttf"] {
            assert!(plain_font_name(name), "{name}");
        }
    }

    #[test]
    fn import_leaves_out_what_does_not_run_and_keeps_the_rest() {
        let src = serde_json::json!({"config_name": "Desk", "display": {"width": 128, "height": 64},
            "widgets": [w("weather"), w("clock"), w("spotify"), w("cpu")]})
        .to_string();
        let (text, notes) = sanitize_import(&src, "file").unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        let kept: Vec<&str> = v["widgets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["type"].as_str().unwrap())
            .collect();
        assert_eq!(kept, ["clock", "cpu"]);
        assert_eq!(v["refresh_rate_ms"], 100, "SteelClock's default rate");
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("weather") && notes[0].contains("internet"));
        assert_eq!(name_of(&text).as_deref(), Some("Desk"));
        let unnamed = profile(vec![w("matrix")]);
        let (text, _) = sanitize_import(&unnamed, "my-matrix").unwrap();
        assert_eq!(name_of(&text).as_deref(), Some("my-matrix"));
        let nothing = profile(vec![w("telegram")]);
        assert!(sanitize_import(&nothing, "x").unwrap_err().contains("telegram"));
        assert!(sanitize_import("[1,2]", "x").is_err());
        assert!(sanitize_import("not json", "x").is_err());
        // SteelClock's hwmon.json holds the same type several times: one note for it.
        let repeated = profile(vec![w("hwmon"), w("clock"), w("hwmon"), w("hwmon")]);
        let (_, notes) = sanitize_import(&repeated, "x").unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].starts_with("'hwmon' (3×) was left out"), "{notes:?}");
    }

    #[test]
    fn renaming_keeps_the_text_as_it_was() {
        let text =
            "{\n  \"config_name\": \"Old\",\n  \"widgets\": [{\"type\": \"clock\", \"config_name\": \"inner\"}]\n}";
        let renamed = with_name(text, "Yeni \"profil\" ş");
        assert_eq!(
            renamed,
            "{\n  \"config_name\": \"Yeni \\\"profil\\\" ş\",\n  \"widgets\": [{\"type\": \"clock\", \"config_name\": \"inner\"}]\n}"
        );
        assert_eq!(name_of(&renamed).as_deref(), Some("Yeni \"profil\" ş"));
        let without = "{\n  \"refresh_rate_ms\": 33,\n  \"widgets\": []\n}";
        let named = with_name(without, "Mine");
        assert!(
            named.starts_with("{\n  \"config_name\": \"Mine\",\n  \"refresh_rate_ms\""),
            "{named}"
        );
        assert_eq!(name_of(&named).as_deref(), Some("Mine"));
        assert_eq!(with_name("{}", "A"), "{\n  \"config_name\": \"A\"}");
        assert_eq!(with_name(text, "   "), text, "an empty name changes nothing");
        assert_eq!(clean_name("a\nb\tc"), "a b c");
        assert_eq!(clean_name(&"x".repeat(100)).len(), 64);
        // A key that only looks like the name (inside a widget, or in a string) is not touched.
        let tricky = "{\"widgets\": [{\"config_name\": \"w\"}], \"note\": \"\\\"config_name\\\": \\\"x\\\"\"}";
        let out = with_name(tricky, "Top");
        assert!(
            out.contains("\"config_name\": \"Top\"") && out.contains("{\"config_name\": \"w\"}"),
            "{out}"
        );
        assert!(serde_json::from_str::<Value>(&out).is_ok());
        // "config_name" as a value comes first; the key after it is the one renamed.
        let value_first = "{\"description\": \"config_name\", \"config_name\": \"Old\"}";
        assert_eq!(name_of(&with_name(value_first, "New")).as_deref(), Some("New"));
        assert_eq!(with_name(value_first, "New"), "{\"description\": \"config_name\", \"config_name\": \"New\"}");
        // A name that is not a string (null, a number, an object) is replaced, never doubled.
        for v in ["null", "42", "-1.5e3", "true", "{\"a\": [1, \"}\"]}", "[]"] {
            let text = format!("{{\"config_name\": {v}, \"widgets\": []}}");
            let out = with_name(&text, "N");
            assert_eq!(out, "{\"config_name\": \"N\", \"widgets\": []}", "{v}");
        }
    }
}

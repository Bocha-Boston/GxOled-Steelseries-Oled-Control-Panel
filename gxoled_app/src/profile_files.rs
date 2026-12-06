//! The animation profiles on disk, as the Animations page and the profile editor use them: the built-ins (and the
//! user's edited copies of them) and the user's own profiles in `profiles/custom`. Rules, texts and names of the
//! profiles themselves live in `profiles.rs`. (Moved out of the classic settings window, which v1.1.0 removed.)
#![cfg(target_os = "windows")]

use std::path::{Path, PathBuf};

use super::GoAnimation;

/// One row of the profile list.
#[derive(Clone)]
pub struct ProfileEntry {
    pub label: String,
    pub animation: GoAnimation,
    /// File name in `profiles/custom` (`None`: a built-in).
    pub custom: Option<String>,
}

fn profiles_directory() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|base| base.config_dir().join("GxOled").join("profiles"))
}

/// Where the user's edited copy of a built-in is kept.
fn builtin_path(a: GoAnimation) -> Option<PathBuf> {
    profiles_directory().map(|dir| dir.join(format!("{}.json", a.arg())))
}

pub fn custom_directory() -> Option<PathBuf> {
    profiles_directory().map(|dir| dir.join("custom"))
}

/// The text a built-in starts from.
pub fn default_text(a: GoAnimation) -> &'static str {
    crate::profiles::default_text(a)
}

pub fn validate(text: &str) -> Result<GoAnimation, String> {
    crate::profiles::validate(text)
}

/// A custom profile's file name GxOled lists: ASCII only, at most 120 characters, no path.
fn listed_name(name: &str) -> bool {
    name.len() <= 120 && name.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && !name.contains("..")
}

/// The built-ins first, then every valid custom profile (shown by its config_name, else its file name).
pub fn entries(turkish: bool) -> Vec<ProfileEntry> {
    let mut entries: Vec<ProfileEntry> = GoAnimation::BUILTIN
        .iter()
        .map(|a| {
            let (en, tr) = a.names();
            let label = format!("{} — {}", if turkish { tr } else { en }, if turkish { "Hazır" } else { "Default" });
            ProfileEntry { label, animation: *a, custom: None }
        })
        .collect();
    let Some(paths) = custom_directory().and_then(|dir| std::fs::read_dir(dir).ok()) else { return entries };
    for item in paths.flatten() {
        let path = item.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|v| v.to_str()).map(str::to_owned) else { continue };
        if !listed_name(&name) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(kind) = validate(&text)
        {
            let shown = crate::profiles::name_of(&text).unwrap_or_else(|| name.trim_end_matches(".json").to_owned());
            entries.push(ProfileEntry { label: shown, animation: kind, custom: Some(name) });
        }
    }
    entries
}

/// The file behind an entry: the custom file, or the user's copy of a built-in (which may not exist yet).
pub fn path_of(entry: &ProfileEntry) -> Option<PathBuf> {
    match &entry.custom {
        Some(name) => custom_directory().map(|dir| dir.join(name)),
        None => builtin_path(entry.animation),
    }
}

/// A free file name in the custom folder (the name the user sees is the profile's config_name).
pub fn unique_name() -> Option<(String, PathBuf)> {
    let dir = custom_directory()?;
    std::fs::create_dir_all(&dir).ok()?;
    (1..1_000_000u32).map(|n| format!("profile-{n:03}.json")).map(|name| (dir.join(&name), name)).find(|(path, _)| !path.exists()).map(|(path, name)| (name, path))
}

/// Import a profile (lenient: widgets GxOled does not run are left out). Returns the animation, the file name and
/// what was left out or changed.
pub fn create_from_text(text: &str, fallback_name: &str) -> Result<(GoAnimation, String, Vec<String>), String> {
    let (clean, notes) = crate::profiles::sanitize_import(text, fallback_name)?;
    let kind = validate(&clean)?;
    let (name, path) = unique_name().ok_or("Unable to allocate profile filename")?;
    std::fs::write(&path, &clean).map_err(|e| e.to_string())?;
    Ok((kind, name, notes))
}

/// The file stem, as the name of an imported profile that has none.
pub fn stem_of(path: &Path) -> String {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported").to_owned()
}

/// JSON with indentation (unchanged when it does not parse).
pub fn pretty_json(s: &str) -> String {
    serde_json::from_str::<serde_json::Value>(s).ok().and_then(|v| serde_json::to_string_pretty(&v).ok()).unwrap_or_else(|| s.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_ascii_file_names_are_listed() {
        assert!(listed_name("profile-001.json"));
        assert!(listed_name("My_Profile.v2.json"));
        assert!(!listed_name("..\\x.json") && !listed_name("a/b.json") && !listed_name("ü.json"));
        assert!(!listed_name(&format!("{}.json", "x".repeat(120))));
    }

    #[test]
    fn pretty_json_indents_and_leaves_broken_text_alone() {
        assert_eq!(pretty_json(r#"{"a":1}"#), "{\n  \"a\": 1\n}");
        assert_eq!(pretty_json("{oops"), "{oops");
    }

    #[test]
    fn the_built_ins_come_first_with_their_names() {
        let list = entries(false);
        assert!(list.len() >= GoAnimation::BUILTIN.len());
        assert!(list.iter().take(GoAnimation::BUILTIN.len()).all(|e| e.custom.is_none() && e.label.ends_with("— Default")));
        assert!(entries(true)[0].label.ends_with("— Hazır"));
    }
}

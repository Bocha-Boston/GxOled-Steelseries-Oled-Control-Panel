pub const IDLE_TIMEOUT_MS: u32 = 60_000;

const MAX_MEDIA_TITLE_CHARS: usize = 160;
const MAX_MEDIA_ARTIST_CHARS: usize = 96;

/// The playing media as the OS media session reports it.
///
/// Equality compares the TRACK (title and artist) only: the position changes every second, and the classic
/// media text must not be rebuilt for that.
#[derive(Clone, Debug)]
pub struct Media {
    pub title: String,
    pub artist: String,
    /// Music (note icon) or video / browser (play icon), from the player's app id.
    pub video: bool,
    /// Position and length, when the player reports a timeline.
    pub timeline: Option<Timeline>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    pub position_ms: u64,
    pub duration_ms: u64,
    /// Playback rate (1.0 = normal).
    pub rate: f32,
    /// When `position_ms` was true.
    pub sampled: std::time::Instant,
}

impl PartialEq for Media {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title && self.artist == other.artist
    }
}

impl Media {
    /// A track without a timeline (players that report only the metadata).
    pub fn new(title: String, artist: String) -> Self {
        Self { title, artist, video: false, timeline: None }
    }

    /// Limit and sanitize metadata from external media sessions before sending it to the
    /// font renderer. Ordinary metadata is unchanged; control characters become spaces so
    /// a title cannot inject additional OLED text lines or produce an oversized bitmap.
    /// A timeline that makes no sense (no length, position far beyond the end) is dropped.
    pub fn sanitize(self) -> Self {
        let timeline = self.timeline.filter(|t| {
            t.duration_ms > 0 && t.duration_ms < 30 * 24 * 3_600_000 && t.position_ms <= t.duration_ms + 5_000 && t.rate.is_finite()
        });
        Self {
            title: sanitize_media_field(&self.title, MAX_MEDIA_TITLE_CHARS),
            artist: sanitize_media_field(&self.artist, MAX_MEDIA_ARTIST_CHARS),
            video: self.video,
            timeline: timeline.map(|t| Timeline { position_ms: t.position_ms.min(t.duration_ms), rate: t.rate.clamp(0.25, 4.0), ..t }),
        }
    }
}

/// Video players and browsers get the play icon, everything else the note. `app_id` is the media session's
/// application id (Windows: SourceAppUserModelId).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_video_app(app_id: &str) -> bool {
    let id = app_id.to_ascii_lowercase();
    ["chrome", "msedge", "edge", "firefox", "opera", "brave", "vivaldi", "vlc", "netflix", "mpc", "potplayer", "mpv", "video", "movies", "zunevideo", "plex", "youtube", "kodi", "disney", "primevideo"]
        .iter()
        .any(|k| id.contains(k))
}

fn sanitize_media_field(value: &str, max_chars: usize) -> String {
    let mut result = String::with_capacity(value.len().min(max_chars.saturating_mul(4)) + 1);
    let mut chars = value.chars();
    for ch in chars.by_ref().take(max_chars) {
        result.push(if ch.is_control() { ' ' } else { ch });
    }
    if chars.next().is_some() {
        result.push('…');
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{MAX_MEDIA_ARTIST_CHARS, MAX_MEDIA_TITLE_CHARS, Media, Timeline, is_video_app};

    #[test]
    fn media_metadata_is_bounded_and_control_characters_are_sanitized() {
        let media = Media::new(format!("{}\nInjected line", "T".repeat(MAX_MEDIA_TITLE_CHARS + 4)), "Artist\r\nName".to_owned())
            .sanitize();

        assert_eq!(media.title.chars().count(), MAX_MEDIA_TITLE_CHARS + 1);
        assert!(media.title.ends_with('…'));
        assert_eq!(media.artist, "Artist  Name");
        assert!(media.artist.chars().count() <= MAX_MEDIA_ARTIST_CHARS);
    }

    #[test]
    fn a_track_is_the_same_track_whatever_its_position() {
        let now = std::time::Instant::now();
        let mut a = Media::new("T".into(), "A".into());
        a.timeline = Some(Timeline { position_ms: 1_000, duration_ms: 9_000, rate: 1.0, sampled: now });
        let mut b = a.clone();
        b.timeline = Some(Timeline { position_ms: 2_000, ..a.timeline.unwrap() });
        assert!(a == b, "the classic media text is not rebuilt every second");
        assert!(a != Media::new("U".into(), "A".into()));
    }

    #[test]
    fn nonsense_timelines_are_dropped_and_rates_bounded() {
        let now = std::time::Instant::now();
        let with = |position_ms, duration_ms, rate| {
            let mut m = Media::new("T".into(), "A".into());
            m.timeline = Some(Timeline { position_ms, duration_ms, rate, sampled: now });
            m.sanitize().timeline
        };
        assert!(with(0, 0, 1.0).is_none(), "no length");
        assert!(with(90_000, 10_000, 1.0).is_none(), "far past the end");
        assert!(with(1_000, 10_000, f32::NAN).is_none());
        assert_eq!(with(10_500, 10_000, 9.0).map(|t| (t.position_ms, t.rate)), Some((10_000, 4.0)));
    }

    #[test]
    fn video_players_and_browsers_get_the_play_icon() {
        for id in ["Chrome", "MSEdge", "308046B0AF4A39CB", "VideoLAN.VLC", "4DF9E0F8.Netflix_mcm4njqhnhss8!Netflix.App", "Microsoft.ZuneVideo_8wekyb3d8bbwe!Microsoft.ZuneVideo"] {
            let expected = id != "308046B0AF4A39CB";
            assert_eq!(is_video_app(id), expected, "{id}");
        }
        assert!(!is_video_app("Spotify.exe"));
    }
}

pub trait OSFeatures {
    fn new() -> Self
    where
        Self: Sized;

    fn supports_media(&self) -> bool;
    fn get_media(&mut self) -> Option<Media>;

    fn supports_idle(&self) -> bool;
    fn is_idle(&mut self) -> bool;
}

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::OSImpl;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::OSImpl;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::OSImpl;

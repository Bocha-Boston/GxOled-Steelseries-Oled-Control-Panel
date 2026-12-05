use super::{IDLE_TIMEOUT_MS, Media, OSFeatures, Timeline, is_video_app};
use std::mem::size_of;
use std::time::{Duration, Instant};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager, GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows_sys::Win32::{
    System::SystemInformation::GetTickCount,
    UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
};

pub struct OSImpl {
    mgr: Option<GlobalSystemMediaTransportControlsSessionManager>,
    /// When the media session manager could not be had (e.g. right after logon, when GxOled starts with Windows),
    /// the next attempt.
    retry_at: Instant,
}

/// How often a failed request for the media session manager is repeated.
const MEDIA_RETRY: Duration = Duration::from_secs(30);

fn media_manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync().map(|req| req.join().ok()).ok().flatten()
}

impl OSFeatures for OSImpl {
    fn new() -> Self {
        Self { mgr: media_manager(), retry_at: Instant::now() + MEDIA_RETRY }
    }

    /// Windows 10 and 11 have the media session API; a request that fails at start is repeated (`get_media`), so
    /// the media settings are not switched off because of it.
    fn supports_media(&self) -> bool {
        true
    }
    fn get_media(&mut self) -> Option<Media> {
        if self.mgr.is_none() && Instant::now() >= self.retry_at {
            self.mgr = media_manager();
            self.retry_at = Instant::now() + MEDIA_RETRY;
        }
        if let Some(mgr) = &self.mgr {
            (|| {
                let session = mgr.GetCurrentSession()?;
                let playing = session.GetPlaybackInfo()?.PlaybackStatus()?
                    == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                if playing {
                    let request = session.TryGetMediaPropertiesAsync()?;
                    let media = request.join()?;
                    let app = session.SourceAppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default();
                    let mut result = Media::new(media.Title()?.to_string_lossy(), media.Artist()?.to_string_lossy());
                    result.video = is_video_app(&app);
                    result.timeline = timeline(&session).ok().flatten();
                    anyhow::Ok(Some(result))
                } else {
                    anyhow::Ok(None)
                }
            })()
            .ok()
            .flatten()
        } else {
            None
        }
    }

    fn supports_idle(&self) -> bool {
        true
    }
    fn is_idle(&mut self) -> bool {
        unsafe {
            let mut lastinput = LASTINPUTINFO {
                cbSize: size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            GetLastInputInfo(&mut lastinput) != 0 && GetTickCount().wrapping_sub(lastinput.dwTime) >= IDLE_TIMEOUT_MS
        }
    }
}

/// Position and length of the session's media, moved on to "now": Windows reports the position at its
/// `LastUpdatedTime`, and players update it only now and then (some only on seek or pause).
fn timeline(session: &windows::Media::Control::GlobalSystemMediaTransportControlsSession) -> anyhow::Result<Option<Timeline>> {
    let props = session.GetTimelineProperties()?;
    // TimeSpan / DateTime count 100 ns ticks; DateTime counts from 1601-01-01 UTC.
    // Players report any values: checked arithmetic only (a panic here would stop the main loop).
    let start = props.StartTime()?.Duration;
    let end = props.EndTime()?.Duration;
    let (Some(mut position), Some(duration)) =
        (props.Position()?.Duration.checked_sub(start), end.checked_sub(start))
    else {
        return Ok(None);
    };
    if duration <= 0 {
        return Ok(None);
    }
    // No rate reported means normal speed; 0 (buffering, stalled) means the position stands still.
    let rate = session
        .GetPlaybackInfo()
        .and_then(|i| i.PlaybackRate())
        .and_then(|r| r.Value())
        .ok()
        .filter(|r| r.is_finite() && *r >= 0.0)
        .unwrap_or(1.0)
        .min(16.0);
    const UNIX_EPOCH_AS_FILETIME_TICKS: i64 = 116_444_736_000_000_000;
    if let Ok(updated) = props.LastUpdatedTime() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| (d.as_nanos() / 100) as i64 + UNIX_EPOCH_AS_FILETIME_TICKS)
            .unwrap_or(0);
        let since = now.checked_sub(updated.UniversalTime).unwrap_or(-1);
        // Only a plausible gap (some players report 0 or a date in the future).
        if updated.UniversalTime > UNIX_EPOCH_AS_FILETIME_TICKS && since > 0 && since < 864_000_000_000 {
            position = position.saturating_add((since as f64 * rate) as i64);
        }
    }
    let position = position.clamp(0, duration);
    Ok(Some(Timeline {
        position_ms: (position / 10_000) as u64,
        duration_ms: (duration / 10_000) as u64,
        rate: rate as f32,
        sampled: std::time::Instant::now(),
    }))
}

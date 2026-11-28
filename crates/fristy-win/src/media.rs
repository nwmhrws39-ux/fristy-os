//! Now-playing information and transport controls through the documented
//! WinRT `GlobalSystemMediaTransportControlsSessionManager` (works with
//! Spotify, browsers, Media Player and any app using SMTC).

use serde::Serialize;
use windows::Media::Control::*;

#[derive(Debug, Clone, Serialize, Default)]
pub struct NowPlaying {
    pub app_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position_secs: Option<f64>,
    pub duration_secs: Option<f64>,
    pub can_next: bool,
    pub can_prev: bool,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    Stop,
}

fn session() -> Option<GlobalSystemMediaTransportControlsSession> {
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?.get().ok()?;
    mgr.GetCurrentSession().ok()
}

pub fn now_playing() -> Option<NowPlaying> {
    let s = session()?;
    let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let pb = s.GetPlaybackInfo().ok()?;
    let ctl = pb.Controls().ok()?;
    let tl = s.GetTimelineProperties().ok();
    let ticks = |t: windows::Foundation::TimeSpan| t.Duration as f64 / 1e7;
    Some(NowPlaying {
        app_id: s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default(),
        title: props.Title().map(|h| h.to_string()).unwrap_or_default(),
        artist: props.Artist().map(|h| h.to_string()).unwrap_or_default(),
        album: props.AlbumTitle().map(|h| h.to_string()).unwrap_or_default(),
        playing: pb.PlaybackStatus().map(|p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing).unwrap_or(false),
        position_secs: tl.as_ref().and_then(|t| t.Position().ok()).map(ticks),
        duration_secs: tl.as_ref().and_then(|t| t.EndTime().ok()).map(ticks).filter(|d| *d > 0.0),
        can_next: ctl.IsNextEnabled().unwrap_or(false),
        can_prev: ctl.IsPreviousEnabled().unwrap_or(false),
    })
}

pub fn command(c: MediaCommand) -> bool {
    let Some(s) = session() else { return false };
    let op = match c {
        MediaCommand::PlayPause => s.TryTogglePlayPauseAsync(),
        MediaCommand::Next => s.TrySkipNextAsync(),
        MediaCommand::Previous => s.TrySkipPreviousAsync(),
        MediaCommand::Stop => s.TryStopAsync(),
    };
    op.ok().and_then(|o| o.get().ok()).unwrap_or(false)
}

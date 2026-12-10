use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

#[derive(Debug, Clone, Default)]
pub struct MediaMetrics {
    pub active: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
}

pub fn sample_media() -> MediaMetrics {
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaMetrics::default();
    };
    let Ok(mgr) = op.get() else {
        return MediaMetrics::default();
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return MediaMetrics::default();
    };
    let playback = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|p| p.PlaybackStatus().ok())
        .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let source_app = session
        .SourceAppUserModelId()
        .map(|s| {
            let raw = s.to_string_lossy();
            raw.split('!').next().unwrap_or(&raw).to_string()
        })
        .unwrap_or_default();

    let (title, artist, album) = if let Ok(pop) = session.TryGetMediaPropertiesAsync() {
        if let Ok(props) = pop.get() {
            (
                props.Title().map(|h| h.to_string_lossy()).unwrap_or_default(),
                props.Artist().map(|h| h.to_string_lossy()).unwrap_or_default(),
                props.AlbumTitle().map(|h| h.to_string_lossy()).unwrap_or_default(),
            )
        } else {
            (String::new(), String::new(), String::new())
        }
    } else {
        (String::new(), String::new(), String::new())
    };

    MediaMetrics {
        active: !title.is_empty() || playback,
        is_playing: playback,
        title,
        artist,
        album,
        source_app,
    }
}

fn init_thread_com() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }
}

pub fn media_play_pause() {
    std::thread::spawn(|| {
        init_thread_com();
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(mgr) = op.get() {
                if let Ok(s) = mgr.GetCurrentSession() {
                    if let Ok(act) = s.TryTogglePlayPauseAsync() {
                        let _ = act.get();
                    }
                }
            }
        }
    });
}

pub fn media_next() {
    std::thread::spawn(|| {
        init_thread_com();
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(mgr) = op.get() {
                if let Ok(s) = mgr.GetCurrentSession() {
                    if let Ok(act) = s.TrySkipNextAsync() {
                        let _ = act.get();
                    }
                }
            }
        }
    });
}

pub fn media_prev() {
    std::thread::spawn(|| {
        init_thread_com();
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(mgr) = op.get() {
                if let Ok(s) = mgr.GetCurrentSession() {
                    if let Ok(act) = s.TrySkipPreviousAsync() {
                        let _ = act.get();
                    }
                }
            }
        }
    });
}

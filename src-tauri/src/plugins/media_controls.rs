use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use log::{info, warn};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use tauri::{AppHandle, Manager, Runtime};

use crate::libs::track::Track;
use crate::plugins::cover::get_cover_file_path;

pub struct MediaControlsHandle {
    inner: Mutex<Option<MediaControls>>,
    last_track_id: Mutex<Option<String>>,
}

impl MediaControlsHandle {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            last_track_id: Mutex::new(None),
        }
    }

    pub fn init_for_window<R: Runtime>(
        &self,
        window: &tauri::WebviewWindow<R>,
        on_event: impl Fn(MediaControlEvent) + Send + 'static,
    ) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.is_some() {
            return;
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let has_session_bus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
                || std::env::var_os("XDG_RUNTIME_DIR")
                    .map(|dir| PathBuf::from(dir).join("bus").exists())
                    .unwrap_or(false);
            if !has_session_bus {
                info!("Skipping MPRIS media controls: no D-Bus session bus detected");
                return;
            }
        }

        #[cfg(target_os = "windows")]
        let hwnd = window.hwnd().ok().map(|h| h.0 as *mut std::ffi::c_void);
        #[cfg(not(target_os = "windows"))]
        let hwnd = {
            let _ = window;
            None
        };

        let config = PlatformConfig {
            dbus_name: "io.museeks.app",
            display_name: "Museeks",
            hwnd,
        };

        match MediaControls::new(config) {
            Ok(mut controls) => {
                if let Err(err) = controls.attach(on_event) {
                    warn!("Failed to attach OS media controls: {:?}", err);
                    return;
                }
                info!("OS media controls initialized");
                *guard = Some(controls);
            }
            Err(err) => {
                warn!("Failed to create OS media controls: {:?}", err);
            }
        }
    }

    pub fn sync_track(&self, track: Option<&Track>) {
        let next_id = track.map(|t| t.id.clone());
        {
            let mut last = match self.last_track_id.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if *last == next_id {
                return;
            }
            *last = next_id;
        }

        let Some(track) = track else {
            if let Ok(mut guard) = self.inner.lock()
                && let Some(controls) = guard.as_mut()
            {
                let _ = controls.set_metadata(MediaMetadata::default());
                let _ = controls.set_playback(MediaPlayback::Stopped);
            }
            return;
        };

        let cover_url = get_cover_file_path(&track.path).and_then(|p| path_to_cover_url(&p));
        let artist = track.artists.join(", ");
        let duration = (track.duration > 0).then(|| Duration::from_secs(track.duration as u64));

        if let Ok(mut guard) = self.inner.lock()
            && let Some(controls) = guard.as_mut()
        {
            let _ = controls.set_metadata(MediaMetadata {
                title: Some(&track.title),
                album: Some(&track.album),
                artist: Some(&artist),
                cover_url: cover_url.as_deref(),
                duration,
            });
        }
    }

    pub fn sync_playback(&self, has_track: bool, is_paused: bool, position_secs: f64) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let Some(controls) = guard.as_mut() else {
            return;
        };

        let progress = Some(MediaPosition(Duration::from_secs_f64(
            position_secs.max(0.0),
        )));
        let playback = if !has_track {
            MediaPlayback::Stopped
        } else if is_paused {
            MediaPlayback::Paused { progress }
        } else {
            MediaPlayback::Playing { progress }
        };

        let _ = controls.set_playback(playback);
    }

    pub fn sync_volume(&self, volume: f32) {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Ok(mut guard) = self.inner.lock()
                && let Some(controls) = guard.as_mut()
            {
                let _ = controls.set_volume(f64::from(volume.clamp(0.0, 1.0)));
            }
        }
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        {
            let _ = volume;
        }
    }

    pub fn sync_shuffle(&self, shuffle: bool) {
        #[cfg(target_os = "macos")]
        {
            if let Ok(mut guard) = self.inner.lock()
                && let Some(controls) = guard.as_mut()
            {
                let _ = controls.set_shuffle(Some(shuffle));
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = shuffle;
        }
    }
}

fn path_to_cover_url(path: &Path) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        Some(format!("file://{}", path.to_string_lossy()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        tauri::Url::from_file_path(path).ok().map(String::from)
    }
}

pub fn handle_raise_or_quit<R: Runtime>(app_handle: &AppHandle<R>, event: &MediaControlEvent) -> bool {
    match event {
        MediaControlEvent::Raise => {
            if let Some(window) = app_handle.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
            true
        }
        MediaControlEvent::Quit => {
            app_handle.exit(0);
            true
        }
        _ => false,
    }
}

pub fn seek_delta_secs(direction: SeekDirection, offset: Duration) -> f64 {
    let secs = offset.as_secs_f64();
    match direction {
        SeekDirection::Forward => secs,
        SeekDirection::Backward => -secs,
    }
}

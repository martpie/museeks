use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use souvlaki::MediaControlEvent;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::libs::audio::{AudioEngine, EngineCommand, EngineEvent};
use crate::libs::error::{AnyResult, MuseeksError};
use crate::libs::events::IPCEvent;
use crate::libs::playback::{
    PlaybackState, PlayerErrorPayload, PlayerStateSnapshot, QueueOrigin,
};
use crate::libs::track::Track;
use crate::plugins::config::{ConfigManager, Repeat};
use crate::plugins::media_controls::{MediaControlsHandle, handle_raise_or_quit, seek_delta_secs};
use crate::plugins::sleepblocker;

const DEFAULT_SEEK_STEP: Duration = Duration::from_secs(10);

pub struct PlayerManager {
    state: Mutex<PlaybackState>,
    engine: AudioEngine,
    media: MediaControlsHandle,
    volume_save_gen: Arc<AtomicU64>,
}

impl PlayerManager {
    pub fn new<R: Runtime>(
        app_handle: AppHandle<R>,
        volume: f32,
        muted: bool,
        playback_rate: Option<f32>,
        repeat: Repeat,
        shuffle: bool,
    ) -> Self {
        let initial_rate = playback_rate.unwrap_or(1.0);
        let event_app = app_handle.clone();

        let engine = AudioEngine::spawn(volume, muted, initial_rate, move |event| {
            handle_engine_event(&event_app, event);
        });

        Self {
            state: Mutex::new(PlaybackState::new(
                volume,
                muted,
                playback_rate,
                repeat,
                shuffle,
            )),
            engine,
            media: MediaControlsHandle::new(),
            volume_save_gen: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn init_media_controls<R: Runtime>(&self, window: &tauri::WebviewWindow<R>) {
        let app_handle = window.app_handle().clone();
        self.media.init_for_window(window, move |event| {
            handle_media_control_event(&app_handle, event);
        });

        if let Ok(state) = self.state.lock() {
            self.media.sync_volume(state.volume());
            self.media.sync_shuffle(state.shuffle());
        }
    }

    pub fn snapshot(&self) -> AnyResult<PlayerStateSnapshot> {
        let state = self
            .state
            .lock()
            .map_err(|e| MuseeksError::Config(format!("Player state lock poisoned: {}", e)))?;
        Ok(state.snapshot())
    }

    fn apply<R: Runtime, F>(
        &self,
        app_handle: &AppHandle<R>,
        mutate: F,
    ) -> AnyResult<PlayerStateSnapshot>
    where
        F: FnOnce(&mut PlaybackState) -> Vec<EngineCommand>,
    {
        let (cmds, snapshot, current_track, is_playing) = {
            let mut state = self
                .state
                .lock()
                .map_err(|e| MuseeksError::Config(format!("Player state lock poisoned: {}", e)))?;
            let cmds = mutate(&mut state);
            let snapshot = state.snapshot();
            let current_track = state.current_track().cloned();
            let is_playing = state.is_playing();
            (cmds, snapshot, current_track, is_playing)
        };

        for cmd in cmds {
            self.engine.send(cmd);
        }

        sleepblocker::sync_playback(app_handle, is_playing);
        self.media.sync_track(current_track.as_ref());
        self.media.sync_playback(
            current_track.is_some(),
            snapshot.is_paused,
            snapshot.current_time,
        );

        let _ = app_handle.emit(IPCEvent::PlayerStateChanged.as_ref(), &snapshot);
        Ok(snapshot)
    }

    pub fn start<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        tracks: Vec<Track>,
        track_id: Option<String>,
        queue_origin: QueueOrigin,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.start(tracks, track_id, queue_origin))
    }

    pub fn play<R: Runtime>(&self, app_handle: &AppHandle<R>) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.play())
    }

    pub fn pause<R: Runtime>(&self, app_handle: &AppHandle<R>) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.pause())
    }

    pub fn play_pause<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.play_pause())
    }

    pub fn stop<R: Runtime>(&self, app_handle: &AppHandle<R>) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.stop())
    }

    pub fn next<R: Runtime>(&self, app_handle: &AppHandle<R>) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.next())
    }

    pub fn previous<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.previous())
    }

    pub fn start_from_queue<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        index: usize,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| s.start_from_queue(index))
    }

    pub fn add_to_queue<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        tracks: Vec<Track>,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| {
            s.add_to_queue(tracks);
            Vec::new()
        })
    }

    pub fn add_next_in_queue<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        tracks: Vec<Track>,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| {
            s.add_next_in_queue(tracks);
            Vec::new()
        })
    }

    pub fn remove_from_queue<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        index: usize,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| {
            s.remove_from_queue(index);
            Vec::new()
        })
    }

    pub fn clear_queue<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| {
            s.clear_queue();
            Vec::new()
        })
    }

    pub fn set_queue<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        tracks: Vec<Track>,
    ) -> AnyResult<PlayerStateSnapshot> {
        self.apply(app_handle, |s| {
            s.set_queue(tracks);
            Vec::new()
        })
    }

    pub fn toggle_shuffle<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
    ) -> AnyResult<PlayerStateSnapshot> {
        let mut new_shuffle = false;
        let snapshot = self.apply(app_handle, |s| {
            new_shuffle = s.toggle_shuffle();
            Vec::new()
        })?;
        self.media.sync_shuffle(new_shuffle);
        if let Some(config) = app_handle.try_state::<ConfigManager>() {
            let _ = config.set_audio_shuffle(new_shuffle);
        }
        Ok(snapshot)
    }

    pub fn set_shuffle<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        enabled: bool,
    ) -> AnyResult<PlayerStateSnapshot> {
        let mut changed = false;
        let snapshot = self.apply(app_handle, |s| {
            changed = s.set_shuffle(enabled);
            Vec::new()
        })?;
        if changed {
            self.media.sync_shuffle(enabled);
            if let Some(config) = app_handle.try_state::<ConfigManager>() {
                let _ = config.set_audio_shuffle(enabled);
            }
        }
        Ok(snapshot)
    }

    pub fn toggle_repeat<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
    ) -> AnyResult<PlayerStateSnapshot> {
        let mut new_repeat = Repeat::None;
        let snapshot = self.apply(app_handle, |s| {
            new_repeat = s.toggle_repeat();
            Vec::new()
        })?;
        if let Some(config) = app_handle.try_state::<ConfigManager>() {
            let _ = config.set_audio_repeat(new_repeat);
        }
        Ok(snapshot)
    }

    pub fn seek<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        time: f64,
    ) -> AnyResult<PlayerStateSnapshot> {
        let snapshot = self.apply(app_handle, |s| s.seek(time))?;
        let _ = app_handle.emit(IPCEvent::PlayerTimeUpdate.as_ref(), snapshot.current_time);
        Ok(snapshot)
    }

    pub fn seek_by<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        delta_secs: f64,
    ) -> AnyResult<PlayerStateSnapshot> {
        let target = {
            let state = self
                .state
                .lock()
                .map_err(|e| MuseeksError::Config(format!("Player state lock poisoned: {}", e)))?;
            state.current_time() + delta_secs
        };
        self.seek(app_handle, target)
    }

    pub fn set_volume<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        volume: f32,
    ) -> AnyResult<PlayerStateSnapshot> {
        let snapshot = self.apply(app_handle, |s| s.set_volume(volume))?;
        self.media.sync_volume(snapshot.volume);

        let save_version = self.volume_save_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let save_gen = Arc::clone(&self.volume_save_gen);
        let app = app_handle.clone();
        let vol = snapshot.volume;
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(400)).await;
            if save_gen.load(Ordering::Acquire) == save_version
                && let Some(config) = app.try_state::<ConfigManager>()
            {
                let _ = config.set_audio_volume(vol);
            }
        });

        Ok(snapshot)
    }

    pub fn toggle_mute<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
    ) -> AnyResult<PlayerStateSnapshot> {
        let snapshot = self.apply(app_handle, |s| s.toggle_mute())?;
        if let Some(config) = app_handle.try_state::<ConfigManager>() {
            let _ = config.set_audio_muted(snapshot.muted);
        }
        Ok(snapshot)
    }

    pub fn unmute<R: Runtime>(&self, app_handle: &AppHandle<R>) -> AnyResult<PlayerStateSnapshot> {
        let snapshot = self.apply(app_handle, |s| s.unmute())?;
        if let Some(config) = app_handle.try_state::<ConfigManager>() {
            let _ = config.set_audio_muted(false);
        }
        Ok(snapshot)
    }

    pub fn set_playback_rate<R: Runtime>(
        &self,
        app_handle: &AppHandle<R>,
        rate: Option<f32>,
    ) -> AnyResult<PlayerStateSnapshot> {
        let mut persisted_rate = None;
        let snapshot = self.apply(app_handle, |s| {
            let (persisted, cmds) = s.set_playback_rate(rate);
            persisted_rate = persisted;
            cmds
        })?;
        if let Some(config) = app_handle.try_state::<ConfigManager>() {
            let _ = config.set_audio_playback_rate(persisted_rate);
        }
        Ok(snapshot)
    }
}

fn handle_engine_event<R: Runtime>(app_handle: &AppHandle<R>, event: EngineEvent) {
    let Some(manager) = app_handle.try_state::<PlayerManager>() else {
        return;
    };

    match event {
        EngineEvent::TimeUpdate(pos) => {
            if let Ok(mut state) = manager.state.lock() {
                state.set_current_time_from_engine(pos);
            }
            let _ = app_handle.emit(IPCEvent::PlayerTimeUpdate.as_ref(), pos);
        }
        EngineEvent::Ended => {
            let _ = app_handle.emit(IPCEvent::PlayerTrackEnded.as_ref(), ());
            let _ = manager.next(app_handle);
        }
        EngineEvent::Error { kind, message } => {
            let _ = manager.stop(app_handle);
            let _ = app_handle.emit(
                IPCEvent::PlayerError.as_ref(),
                PlayerErrorPayload { kind, message },
            );
        }
        EngineEvent::Playing => {
            sleepblocker::sync_playback(app_handle, true);
        }
        EngineEvent::Paused | EngineEvent::Stopped => {
            sleepblocker::sync_playback(app_handle, false);
        }
    }
}

fn handle_media_control_event<R: Runtime>(app_handle: &AppHandle<R>, event: MediaControlEvent) {
    if handle_raise_or_quit(app_handle, &event) {
        return;
    }

    let Some(manager) = app_handle.try_state::<PlayerManager>() else {
        return;
    };

    match event {
        MediaControlEvent::Play => {
            let _ = manager.play(app_handle);
        }
        MediaControlEvent::Pause => {
            let _ = manager.pause(app_handle);
        }
        MediaControlEvent::Toggle => {
            let _ = manager.play_pause(app_handle);
        }
        MediaControlEvent::Next => {
            let _ = manager.next(app_handle);
        }
        MediaControlEvent::Previous => {
            let _ = manager.previous(app_handle);
        }
        MediaControlEvent::Stop => {
            let _ = manager.stop(app_handle);
        }
        MediaControlEvent::SetPosition(pos) => {
            let _ = manager.seek(app_handle, pos.0.as_secs_f64());
        }
        MediaControlEvent::Seek(direction) => {
            let _ = manager.seek_by(app_handle, seek_delta_secs(direction, DEFAULT_SEEK_STEP));
        }
        MediaControlEvent::SeekBy(direction, offset) => {
            let _ = manager.seek_by(app_handle, seek_delta_secs(direction, offset));
        }
        MediaControlEvent::SetVolume(vol) => {
            let _ = manager.set_volume(app_handle, vol as f32);
        }
        MediaControlEvent::SetShuffle(enabled) => {
            let _ = manager.set_shuffle(app_handle, enabled);
        }
        _ => {}
    }
}

#[tauri::command]
fn get_state(player: State<'_, PlayerManager>) -> AnyResult<PlayerStateSnapshot> {
    player.snapshot()
}

#[tauri::command]
fn play<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.play(&app_handle)
}

#[tauri::command]
fn pause<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.pause(&app_handle)
}

#[tauri::command]
fn play_pause<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.play_pause(&app_handle)
}

#[tauri::command]
fn stop<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.stop(&app_handle)
}

#[tauri::command]
fn next<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.next(&app_handle)
}

#[tauri::command]
fn previous<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.previous(&app_handle)
}

#[tauri::command]
fn start<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    tracks: Vec<Track>,
    track_id: Option<String>,
    queue_origin: QueueOrigin,
) -> AnyResult<PlayerStateSnapshot> {
    player.start(&app_handle, tracks, track_id, queue_origin)
}

#[tauri::command]
fn start_from_queue<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    index: usize,
) -> AnyResult<PlayerStateSnapshot> {
    player.start_from_queue(&app_handle, index)
}

#[tauri::command]
fn add_to_queue<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    tracks: Vec<Track>,
) -> AnyResult<PlayerStateSnapshot> {
    player.add_to_queue(&app_handle, tracks)
}

#[tauri::command]
fn add_next_in_queue<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    tracks: Vec<Track>,
) -> AnyResult<PlayerStateSnapshot> {
    player.add_next_in_queue(&app_handle, tracks)
}

#[tauri::command]
fn remove_from_queue<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    index: usize,
) -> AnyResult<PlayerStateSnapshot> {
    player.remove_from_queue(&app_handle, index)
}

#[tauri::command]
fn clear_queue<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.clear_queue(&app_handle)
}

#[tauri::command]
fn set_queue<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    tracks: Vec<Track>,
) -> AnyResult<PlayerStateSnapshot> {
    player.set_queue(&app_handle, tracks)
}

#[tauri::command]
fn toggle_shuffle<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.toggle_shuffle(&app_handle)
}

#[tauri::command]
fn toggle_repeat<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.toggle_repeat(&app_handle)
}

#[tauri::command]
fn seek<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    time: f64,
) -> AnyResult<PlayerStateSnapshot> {
    player.seek(&app_handle, time)
}

#[tauri::command]
fn set_volume<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    volume: f32,
) -> AnyResult<PlayerStateSnapshot> {
    player.set_volume(&app_handle, volume)
}

#[tauri::command]
fn toggle_mute<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.toggle_mute(&app_handle)
}

#[tauri::command]
fn unmute<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
) -> AnyResult<PlayerStateSnapshot> {
    player.unmute(&app_handle)
}

#[tauri::command]
fn set_playback_rate<R: Runtime>(
    app_handle: AppHandle<R>,
    player: State<'_, PlayerManager>,
    rate: Option<f32>,
) -> AnyResult<PlayerStateSnapshot> {
    player.set_playback_rate(&app_handle, rate)
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::<R>::new("player")
        .invoke_handler(tauri::generate_handler![
            get_state,
            play,
            pause,
            play_pause,
            stop,
            next,
            previous,
            start,
            start_from_queue,
            add_to_queue,
            add_next_in_queue,
            remove_from_queue,
            clear_queue,
            set_queue,
            toggle_shuffle,
            toggle_repeat,
            seek,
            set_volume,
            toggle_mute,
            unmute,
            set_playback_rate,
        ])
        .setup(|app_handle, _api| {
            let config = app_handle.state::<ConfigManager>().get()?;
            let manager = PlayerManager::new(
                app_handle.clone(),
                config.audio_volume,
                config.audio_muted,
                config.audio_playback_rate,
                config.audio_repeat,
                config.audio_shuffle,
            );
            app_handle.manage(manager);
            Ok(())
        })
        .on_window_ready(|window| {
            if window.label() == "main"
                && let Some(webview) = window.app_handle().get_webview_window("main")
            {
                let manager = window.app_handle().state::<PlayerManager>();
                manager.init_media_controls(&webview);
            }
        })
        .build()
}

use std::path::PathBuf;

use rand::RngExt;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::libs::audio::{EngineCommand, PlayerErrorKind, normalize_playback_rate};
use crate::libs::track::Track;
use crate::plugins::config::Repeat;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub enum QueueOrigin {
    Library,
    Playlist {
        #[serde(rename = "playlistID")]
        #[ts(rename = "playlistID")]
        playlist_id: String,
    },
    Artist {
        #[serde(rename = "artistID")]
        #[ts(rename = "artistID")]
        artist_id: String,
    },
    Compilations,
    FileAssociations,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct PlayerStateSnapshot {
    pub queue: Vec<Track>,
    pub queue_cursor: Option<usize>,
    pub queue_origin: Option<QueueOrigin>,
    pub repeat: Repeat,
    pub shuffle: bool,
    pub volume: f32,
    pub muted: bool,
    pub playback_rate: f32,
    pub is_paused: bool,
    pub current_time: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/generated/typings.ts")]
pub struct PlayerErrorPayload {
    pub kind: PlayerErrorKind,
    pub message: String,
}

pub struct PlaybackState {
    queue: Vec<Track>,
    old_queue: Vec<Track>,
    queue_cursor: Option<usize>,
    queue_origin: Option<QueueOrigin>,
    repeat: Repeat,
    shuffle: bool,
    volume: f32,
    muted: bool,
    playback_rate: f32,
    is_paused: bool,
    current_time: f64,
    loaded_track_id: Option<String>,
}

impl PlaybackState {
    pub fn new(
        volume: f32,
        muted: bool,
        playback_rate: Option<f32>,
        repeat: Repeat,
        shuffle: bool,
    ) -> Self {
        Self {
            queue: Vec::new(),
            old_queue: Vec::new(),
            queue_cursor: None,
            queue_origin: None,
            repeat,
            shuffle,
            volume: volume.clamp(0.0, 1.0),
            muted,
            playback_rate: normalize_playback_rate(playback_rate),
            is_paused: true,
            current_time: 0.0,
            loaded_track_id: None,
        }
    }

    pub fn snapshot(&self) -> PlayerStateSnapshot {
        PlayerStateSnapshot {
            queue: self.queue.clone(),
            queue_cursor: self.queue_cursor,
            queue_origin: self.queue_origin.clone(),
            repeat: self.repeat.clone(),
            shuffle: self.shuffle,
            volume: self.volume,
            muted: self.muted,
            playback_rate: self.playback_rate,
            is_paused: self.is_paused,
            current_time: self.current_time,
        }
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.queue_cursor.and_then(|idx| self.queue.get(idx))
    }

    pub fn is_playing(&self) -> bool {
        !self.is_paused && self.current_track().is_some()
    }

    pub fn current_time(&self) -> f64 {
        self.current_time
    }

    pub fn set_current_time_from_engine(&mut self, time: f64) {
        if time.is_finite() {
            self.current_time = time.max(0.0);
        }
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn start(
        &mut self,
        tracks: Vec<Track>,
        track_id: Option<String>,
        queue_origin: QueueOrigin,
    ) -> Vec<EngineCommand> {
        if tracks.is_empty() {
            return Vec::new();
        }

        let queue_position = match track_id {
            Some(ref id) => match tracks.iter().position(|t| &t.id == id) {
                Some(idx) => idx,
                None => return Vec::new(),
            },
            None => 0,
        };

        let old_queue = tracks.clone();
        let (queue, queue_cursor) = if self.shuffle {
            (shuffle_tracks(tracks, queue_position), 0)
        } else {
            (tracks, queue_position)
        };

        let track = queue[queue_cursor].clone();
        self.queue = queue;
        self.old_queue = old_queue;
        self.queue_cursor = Some(queue_cursor);
        self.queue_origin = Some(queue_origin);
        self.is_paused = false;
        self.current_time = 0.0;
        self.loaded_track_id = Some(track.id);

        vec![EngineCommand::Load {
            path: PathBuf::from(track.path),
            autoplay: true,
        }]
    }

    pub fn play(&mut self) -> Vec<EngineCommand> {
        let Some(track) = self.current_track().cloned() else {
            return Vec::new();
        };

        self.is_paused = false;
        if self.loaded_track_id.as_deref() != Some(track.id.as_str()) {
            self.loaded_track_id = Some(track.id);
            self.current_time = 0.0;
            vec![EngineCommand::Load {
                path: PathBuf::from(track.path),
                autoplay: true,
            }]
        } else {
            vec![EngineCommand::Play]
        }
    }

    pub fn pause(&mut self) -> Vec<EngineCommand> {
        self.is_paused = true;
        vec![EngineCommand::Pause]
    }

    pub fn play_pause(&mut self) -> Vec<EngineCommand> {
        if self.is_paused && !self.queue.is_empty() {
            self.play()
        } else {
            self.pause()
        }
    }

    pub fn stop(&mut self) -> Vec<EngineCommand> {
        self.queue.clear();
        self.old_queue.clear();
        self.queue_cursor = None;
        self.queue_origin = None;
        self.is_paused = true;
        self.current_time = 0.0;
        self.loaded_track_id = None;
        vec![EngineCommand::Stop]
    }

    pub fn next(&mut self) -> Vec<EngineCommand> {
        let Some(cursor) = self.queue_cursor else {
            return Vec::new();
        };

        let new_cursor = match self.repeat {
            Repeat::One => cursor,
            Repeat::All if cursor + 1 >= self.queue.len() => 0,
            _ => cursor + 1,
        };

        let Some(track) = self.queue.get(new_cursor).cloned() else {
            return self.stop();
        };

        let same_loaded_track =
            new_cursor == cursor && self.loaded_track_id.as_deref() == Some(track.id.as_str());

        self.queue_cursor = Some(new_cursor);
        self.is_paused = false;
        self.current_time = 0.0;

        if same_loaded_track {
            vec![EngineCommand::Seek(0.0), EngineCommand::Play]
        } else {
            self.loaded_track_id = Some(track.id);
            vec![EngineCommand::Load {
                path: PathBuf::from(track.path),
                autoplay: true,
            }]
        }
    }

    pub fn previous(&mut self) -> Vec<EngineCommand> {
        let Some(cursor) = self.queue_cursor else {
            return Vec::new();
        };

        if self.current_time >= 5.0 {
            self.current_time = 0.0;
            self.is_paused = false;
            return vec![EngineCommand::Seek(0.0), EngineCommand::Play];
        }

        let new_cursor = if cursor > 0 {
            Some(cursor - 1)
        } else if matches!(self.repeat, Repeat::All) && !self.queue.is_empty() {
            Some(self.queue.len() - 1)
        } else {
            None
        };

        let Some(next_idx) = new_cursor else {
            return self.stop();
        };

        let Some(track) = self.queue.get(next_idx).cloned() else {
            return self.stop();
        };

        self.queue_cursor = Some(next_idx);
        self.is_paused = false;
        self.current_time = 0.0;
        self.loaded_track_id = Some(track.id);

        vec![EngineCommand::Load {
            path: PathBuf::from(track.path),
            autoplay: true,
        }]
    }

    pub fn start_from_queue(&mut self, index: usize) -> Vec<EngineCommand> {
        let Some(track) = self.queue.get(index).cloned() else {
            return Vec::new();
        };

        self.queue_cursor = Some(index);
        self.is_paused = false;
        self.current_time = 0.0;
        self.loaded_track_id = Some(track.id);

        vec![EngineCommand::Load {
            path: PathBuf::from(track.path),
            autoplay: true,
        }]
    }

    pub fn add_to_queue(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        self.old_queue.extend(tracks.iter().cloned());
        self.queue.extend(tracks);
        if self.queue_cursor.is_none() {
            self.queue_cursor = Some(0);
        }
    }

    pub fn add_next_in_queue(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }

        match self.queue_cursor {
            None => {
                self.old_queue = tracks.clone();
                self.queue = tracks;
                self.queue_cursor = Some(0);
            }
            Some(cursor) => {
                let insert_at = (cursor + 1).min(self.queue.len());
                let current_id = self.queue.get(cursor).map(|t| t.id.clone());
                self.queue
                    .splice(insert_at..insert_at, tracks.iter().cloned());

                if let Some(id) = current_id
                    && let Some(old_pos) = self.old_queue.iter().position(|t| t.id == id)
                {
                    let old_insert = (old_pos + 1).min(self.old_queue.len());
                    self.old_queue.splice(old_insert..old_insert, tracks);
                } else {
                    self.old_queue.extend(tracks);
                }
            }
        }
    }

    pub fn remove_from_queue(&mut self, relative_index: usize) {
        let Some(cursor) = self.queue_cursor else {
            return;
        };

        let absolute_index = cursor + relative_index + 1;
        if absolute_index >= self.queue.len() {
            return;
        }

        let removed = self.queue.remove(absolute_index);
        if let Some(pos) = self.old_queue.iter().rposition(|t| t.id == removed.id) {
            self.old_queue.remove(pos);
        }
    }

    pub fn clear_queue(&mut self) {
        let Some(cursor) = self.queue_cursor else {
            return;
        };

        let keep_len = (cursor + 1).min(self.queue.len());
        self.queue.truncate(keep_len);

        let kept_ids: std::collections::HashSet<&str> =
            self.queue.iter().map(|t| t.id.as_str()).collect();
        self.old_queue.retain(|t| kept_ids.contains(t.id.as_str()));
    }

    pub fn set_queue(&mut self, tracks: Vec<Track>) {
        let current_id = self.current_track().map(|t| t.id.clone());
        self.queue = tracks;

        if let Some(id) = current_id {
            if let Some(new_idx) = self.queue.iter().position(|t| t.id == id) {
                self.queue_cursor = Some(new_idx);
            } else if self.queue.is_empty() {
                self.queue_cursor = None;
            } else if let Some(cursor) = self.queue_cursor {
                self.queue_cursor = Some(cursor.min(self.queue.len() - 1));
            }
        } else if self.queue.is_empty() {
            self.queue_cursor = None;
        }

        if !self.shuffle {
            self.old_queue = self.queue.clone();
        }
    }

    pub fn set_shuffle(&mut self, enabled: bool) -> bool {
        if self.shuffle == enabled {
            return false;
        }

        if let Some(cursor) = self.queue_cursor
            && let Some(current_id) = self.queue.get(cursor).map(|t| t.id.clone())
        {
            if enabled {
                self.old_queue = self.queue.clone();
                self.queue = shuffle_tracks(self.queue.clone(), cursor);
                self.queue_cursor = Some(0);
            } else if let Some(original_idx) =
                self.old_queue.iter().position(|t| t.id == current_id)
            {
                self.queue = self.old_queue.clone();
                self.queue_cursor = Some(original_idx);
            }
        }

        self.shuffle = enabled;
        true
    }

    pub fn toggle_shuffle(&mut self) -> bool {
        let next = !self.shuffle;
        self.set_shuffle(next);
        self.shuffle
    }

    pub fn toggle_repeat(&mut self) -> Repeat {
        self.repeat = match self.repeat {
            Repeat::None => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::None,
        };
        self.repeat.clone()
    }

    pub fn seek(&mut self, time: f64) -> Vec<EngineCommand> {
        let Some(track) = self.current_track() else {
            return Vec::new();
        };
        let target = if !time.is_finite() {
            0.0
        } else if track.duration > 0 {
            time.clamp(0.0, track.duration as f64)
        } else {
            time.max(0.0)
        };

        self.current_time = target;
        vec![EngineCommand::Seek(target)]
    }

    pub fn set_volume(&mut self, volume: f32) -> Vec<EngineCommand> {
        let clamped = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.volume = clamped;
        vec![EngineCommand::SetVolume(clamped)]
    }

    pub fn toggle_mute(&mut self) -> Vec<EngineCommand> {
        self.muted = !self.muted;
        vec![EngineCommand::SetMuted(self.muted)]
    }

    pub fn unmute(&mut self) -> Vec<EngineCommand> {
        self.muted = false;
        vec![EngineCommand::SetMuted(false)]
    }

    pub fn set_playback_rate(&mut self, rate: Option<f32>) -> (Option<f32>, Vec<EngineCommand>) {
        let valid_opt = rate.filter(|r| r.is_finite() && (0.5..=5.0).contains(r));
        let normalized = valid_opt.unwrap_or(1.0);
        self.playback_rate = normalized;
        (valid_opt, vec![EngineCommand::SetPlaybackRate(normalized)])
    }
}

pub fn shuffle_tracks(mut tracks: Vec<Track>, current_index: usize) -> Vec<Track> {
    if tracks.len() <= 1 || current_index >= tracks.len() {
        return tracks;
    }

    let current_track = tracks.remove(current_index);
    let mut rng = rand::rng();
    for i in (1..tracks.len()).rev() {
        let j = rng.random_range(0..=i);
        tracks.swap(i, j);
    }

    tracks.insert(0, current_track);
    tracks
}

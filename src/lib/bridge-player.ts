import { invoke } from '@tauri-apps/api/core';

import type {
  PlayerStateSnapshot,
  QueueOrigin,
  Track,
} from '../generated/typings';

export interface PlayerBridgeInterface {
  getState(): Promise<PlayerStateSnapshot>;
  play(): Promise<PlayerStateSnapshot>;
  pause(): Promise<PlayerStateSnapshot>;
  playPause(): Promise<PlayerStateSnapshot>;
  stop(): Promise<PlayerStateSnapshot>;
  next(): Promise<PlayerStateSnapshot>;
  previous(): Promise<PlayerStateSnapshot>;
  start(
    tracks: Track[],
    trackID: string | null,
    queueOrigin: QueueOrigin,
  ): Promise<PlayerStateSnapshot>;
  startFromQueue(index: number): Promise<PlayerStateSnapshot>;
  addToQueue(tracks: Track[]): Promise<PlayerStateSnapshot>;
  addNextInQueue(tracks: Track[]): Promise<PlayerStateSnapshot>;
  removeFromQueue(index: number): Promise<PlayerStateSnapshot>;
  clearQueue(): Promise<PlayerStateSnapshot>;
  setQueue(tracks: Track[]): Promise<PlayerStateSnapshot>;
  toggleShuffle(): Promise<PlayerStateSnapshot>;
  toggleRepeat(): Promise<PlayerStateSnapshot>;
  seek(time: number): Promise<PlayerStateSnapshot>;
  setVolume(volume: number): Promise<PlayerStateSnapshot>;
  toggleMute(): Promise<PlayerStateSnapshot>;
  unmute(): Promise<PlayerStateSnapshot>;
  setPlaybackRate(rate: number | null): Promise<PlayerStateSnapshot>;
}

const PlayerBridge: PlayerBridgeInterface = {
  getState() {
    return invoke<PlayerStateSnapshot>('plugin:player|get_state');
  },

  play() {
    return invoke<PlayerStateSnapshot>('plugin:player|play');
  },

  pause() {
    return invoke<PlayerStateSnapshot>('plugin:player|pause');
  },

  playPause() {
    return invoke<PlayerStateSnapshot>('plugin:player|play_pause');
  },

  stop() {
    return invoke<PlayerStateSnapshot>('plugin:player|stop');
  },

  next() {
    return invoke<PlayerStateSnapshot>('plugin:player|next');
  },

  previous() {
    return invoke<PlayerStateSnapshot>('plugin:player|previous');
  },

  start(tracks, trackID, queueOrigin) {
    return invoke<PlayerStateSnapshot>('plugin:player|start', {
      tracks,
      trackId: trackID,
      queueOrigin,
    });
  },

  startFromQueue(index) {
    return invoke<PlayerStateSnapshot>('plugin:player|start_from_queue', {
      index,
    });
  },

  addToQueue(tracks) {
    return invoke<PlayerStateSnapshot>('plugin:player|add_to_queue', {
      tracks,
    });
  },

  addNextInQueue(tracks) {
    return invoke<PlayerStateSnapshot>('plugin:player|add_next_in_queue', {
      tracks,
    });
  },

  removeFromQueue(index) {
    return invoke<PlayerStateSnapshot>('plugin:player|remove_from_queue', {
      index,
    });
  },

  clearQueue() {
    return invoke<PlayerStateSnapshot>('plugin:player|clear_queue');
  },

  setQueue(tracks) {
    return invoke<PlayerStateSnapshot>('plugin:player|set_queue', {
      tracks,
    });
  },

  toggleShuffle() {
    return invoke<PlayerStateSnapshot>('plugin:player|toggle_shuffle');
  },

  toggleRepeat() {
    return invoke<PlayerStateSnapshot>('plugin:player|toggle_repeat');
  },

  seek(time) {
    return invoke<PlayerStateSnapshot>('plugin:player|seek', { time });
  },

  setVolume(volume) {
    return invoke<PlayerStateSnapshot>('plugin:player|set_volume', { volume });
  },

  toggleMute() {
    return invoke<PlayerStateSnapshot>('plugin:player|toggle_mute');
  },

  unmute() {
    return invoke<PlayerStateSnapshot>('plugin:player|unmute');
  },

  setPlaybackRate(rate) {
    return invoke<PlayerStateSnapshot>('plugin:player|set_playback_rate', {
      rate,
    });
  },
};

export default PlayerBridge;

import EventEmitter from 'eventemitter3';

import type {
  PlayerErrorPayload,
  PlayerStateSnapshot,
  QueueOrigin,
  Repeat,
  Track,
} from '../generated/typings';
import ConfigBridge from './bridge-config';
import PlayerBridge from './bridge-player';
import { logAndNotifyError } from './utils';

interface PlayerOptions {
  playbackRate?: number;
  volume?: number;
  muted?: boolean;
  repeat?: Repeat;
  shuffle?: boolean;
}

export interface PlayerState {
  queue: Track[];
  queueCursor: number | null;
  queueOrigin: QueueOrigin | null;
  repeat: Repeat;
  shuffle: boolean;
  volume: number;
  muted: boolean;
  isPaused: boolean;
}

export interface PlayerEvents {
  play: () => void;
  pause: () => void;
  stop: () => void;
  ended: () => void;
  error: (error: PlayerErrorPayload) => void;
  timeupdate: (currentTime: number) => void;
  loadstart: () => void;
  stateChange: (state: PlayerState) => void;
  trackChange: (track: Track | null) => void;
}

class Player extends EventEmitter<PlayerEvents> {
  private queue: Track[];
  private queueCursor: number | null;
  private queueOrigin: QueueOrigin | null;
  private repeat: Repeat;
  private shuffle: boolean;
  private volume: number;
  private muted: boolean;
  private playbackRate: number;
  private paused: boolean;
  private currentTime: number;
  private state: PlayerState | null = null;

  constructor(options?: PlayerOptions) {
    super();

    const mergedOptions = {
      playbackRate: 1,
      volume: 1,
      muted: false,
      repeat: 'None' as Repeat,
      shuffle: false,
      ...options,
    };

    this.queue = [];
    this.queueCursor = null;
    this.queueOrigin = null;
    this.repeat = mergedOptions.repeat;
    this.shuffle = mergedOptions.shuffle;
    this.volume = mergedOptions.volume;
    this.muted = mergedOptions.muted;
    this.playbackRate = mergedOptions.playbackRate;
    this.paused = true;
    this.currentTime = 0;

    this.play = this.play.bind(this);
    this.pause = this.pause.bind(this);
    this.playPause = this.playPause.bind(this);
    this.previous = this.previous.bind(this);
    this.next = this.next.bind(this);
    this.stop = this.stop.bind(this);
    this.start = this.start.bind(this);
    this.startFromQueue = this.startFromQueue.bind(this);
    this.addToQueue = this.addToQueue.bind(this);
    this.addNextInQueue = this.addNextInQueue.bind(this);
    this.removeFromQueue = this.removeFromQueue.bind(this);
    this.clearQueue = this.clearQueue.bind(this);
    this.setQueue = this.setQueue.bind(this);
    this.toggleShuffle = this.toggleShuffle.bind(this);
    this.toggleRepeat = this.toggleRepeat.bind(this);
    this.setCurrentTime = this.setCurrentTime.bind(this);
    this.setVolume = this.setVolume.bind(this);
    this.toggleMute = this.toggleMute.bind(this);
    this.unmute = this.unmute.bind(this);
    this.setPlaybackRate = this.setPlaybackRate.bind(this);
    this.hydrate = this.hydrate.bind(this);
  }

  private emitStateChange() {
    this.state = null;
    this.emit('stateChange', this.getState());
  }

  applySnapshot(snapshot: PlayerStateSnapshot) {
    const prevTrack = this.getTrack();
    const prevPaused = this.paused;
    const prevTime = this.currentTime;

    this.queue = snapshot.queue;
    this.queueCursor = snapshot.queue_cursor;
    this.queueOrigin = snapshot.queue_origin;
    this.repeat = snapshot.repeat;
    this.shuffle = snapshot.shuffle;
    this.volume = snapshot.volume;
    this.muted = snapshot.muted;
    this.playbackRate = snapshot.playback_rate;
    this.paused = snapshot.is_paused;
    this.currentTime = snapshot.current_time;

    const nextTrack = this.getTrack();
    const trackChanged = prevTrack?.id !== nextTrack?.id;

    this.emitStateChange();

    if (prevTime !== this.currentTime) {
      this.emit('timeupdate', this.currentTime);
    }

    if (trackChanged) {
      this.emit('trackChange', nextTrack);
      if (nextTrack !== null) {
        this.emit('loadstart');
      }
    }

    if (nextTrack === null && prevTrack !== null) {
      this.emit('stop');
    } else if (!this.paused && (prevPaused || trackChanged)) {
      this.emit('play');
    } else if (this.paused && !prevPaused) {
      this.emit('pause');
    }
  }

  applyTimeUpdate(time: number) {
    this.currentTime = time;
    this.emit('timeupdate', time);
  }

  emitEnded() {
    this.emit('ended');
  }

  emitError(error: PlayerErrorPayload) {
    this.emit('error', error);
  }

  async hydrate() {
    const snapshot = await PlayerBridge.getState();
    this.applySnapshot(snapshot);
  }

  getState(): PlayerState {
    if (this.state !== null) {
      return this.state;
    }

    this.state = {
      queue: [...this.queue],
      queueCursor: this.queueCursor,
      queueOrigin: this.queueOrigin,
      repeat: this.repeat,
      shuffle: this.shuffle,
      volume: this.volume,
      muted: this.muted,
      isPaused: this.paused,
    };

    return this.state;
  }

  async play() {
    const snapshot = await PlayerBridge.play();
    this.applySnapshot(snapshot);
  }

  pause() {
    PlayerBridge.pause()
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  stop() {
    PlayerBridge.stop()
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  async playPause() {
    try {
      const snapshot = await PlayerBridge.playPause();
      this.applySnapshot(snapshot);
    } catch (error) {
      logAndNotifyError(error);
    }
  }

  async next() {
    const snapshot = await PlayerBridge.next();
    this.applySnapshot(snapshot);
  }

  async previous() {
    const snapshot = await PlayerBridge.previous();
    this.applySnapshot(snapshot);
  }

  async start(
    tracks: Track[],
    trackID: string | null,
    queueOrigin: QueueOrigin,
  ) {
    if (tracks.length === 0) {
      return;
    }
    const snapshot = await PlayerBridge.start(tracks, trackID, queueOrigin);
    this.applySnapshot(snapshot);
  }

  async startFromQueue(index: number) {
    const snapshot = await PlayerBridge.startFromQueue(index);
    this.applySnapshot(snapshot);
  }

  addToQueue(tracks: Track[]) {
    PlayerBridge.addToQueue(tracks)
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  addNextInQueue(tracks: Track[]) {
    PlayerBridge.addNextInQueue(tracks)
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  removeFromQueue(index: number) {
    PlayerBridge.removeFromQueue(index)
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  clearQueue() {
    PlayerBridge.clearQueue()
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  setQueue(tracks: Track[]) {
    PlayerBridge.setQueue(tracks)
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  getQueue(): Track[] {
    return [...this.queue];
  }

  getQueueCursor(): number | null {
    return this.queueCursor;
  }

  getQueueOrigin(): QueueOrigin | null {
    return this.queueOrigin;
  }

  async toggleShuffle() {
    const snapshot = await PlayerBridge.toggleShuffle();
    this.applySnapshot(snapshot);
  }

  async toggleRepeat() {
    const snapshot = await PlayerBridge.toggleRepeat();
    this.applySnapshot(snapshot);
  }

  getShuffle(): boolean {
    return this.shuffle;
  }

  getRepeat(): Repeat {
    return this.repeat;
  }

  getTrack(): Track | null {
    if (this.queue.length > 0 && this.queueCursor !== null) {
      return this.queue[this.queueCursor] ?? null;
    }
    return null;
  }

  setCurrentTime(time: number) {
    this.currentTime = Math.max(0, time);
    this.emit('timeupdate', this.currentTime);
    PlayerBridge.seek(time)
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  getCurrentTime(): number {
    return this.currentTime;
  }

  setVolume(volume: number) {
    this.volume = Math.max(0, Math.min(1, volume));
    this.emitStateChange();
    PlayerBridge.setVolume(volume)
      .then((snapshot) => this.applySnapshot(snapshot))
      .catch(logAndNotifyError);
  }

  getVolume(): number {
    return this.volume;
  }

  async toggleMute() {
    const snapshot = await PlayerBridge.toggleMute();
    this.applySnapshot(snapshot);
  }

  async unmute() {
    const snapshot = await PlayerBridge.unmute();
    this.applySnapshot(snapshot);
  }

  isMuted(): boolean {
    return this.muted;
  }

  isPaused(): boolean {
    return this.paused;
  }

  async setPlaybackRate(rate: number) {
    const normalized =
      !Number.isNaN(rate) && rate >= 0.5 && rate <= 5 ? rate : null;
    const snapshot = await PlayerBridge.setPlaybackRate(normalized);
    this.applySnapshot(snapshot);
  }

  getPlaybackRate(): number {
    return this.playbackRate;
  }
}

export type PlayerInstance = InstanceType<typeof Player>;

const playerInstance = new Player({
  volume: ConfigBridge.getInitial('audio_volume'),
  playbackRate: ConfigBridge.getInitial('audio_playback_rate') ?? 1,
  muted: ConfigBridge.getInitial('audio_muted'),
  repeat: ConfigBridge.getInitial('audio_repeat'),
  shuffle: ConfigBridge.getInitial('audio_shuffle'),
});

export default playerInstance;

window.__MUSEEKS_PLAYER = playerInstance;

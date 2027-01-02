import { convertFileSrc } from '@tauri-apps/api/core';
import EventEmitter from 'eventemitter3';
import debounce from 'lodash-es/debounce';

import type { Repeat, Track } from '../generated/typings';
import type { QueueOrigin } from '../types/museeks';
import ConfigBridge from './bridge-config';
import { getCover } from './cover';
import { logAndNotifyError } from './utils';
import { shuffleTracks } from './utils-player';

interface PlayerOptions {
  playbackRate?: number;
  volume?: number;
  muted?: boolean;
  repeat?: Repeat;
  shuffle?: boolean;
}

/**
 * Player state that gets emitted on changes
 */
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

/**
 * Events emitted by the Player
 */
export interface PlayerEvents {
  // Playback events
  play: () => void;
  pause: () => void;
  stop: () => void;
  ended: () => void;
  error: (error: MediaError) => void;
  timeupdate: (currentTime: number) => void;
  loadstart: () => void;

  // State change event (for React hooks)
  stateChange: (state: PlayerState) => void;

  // Track change event
  trackChange: (track: Track | null) => void;
}

/**
 * Enhanced Player class that manages both audio playback and queue state.
 * Extends EventEmitter to notify React components of state changes.
 */
class Player extends EventEmitter<PlayerEvents> {
  private readonly audio: HTMLAudioElement;

  // Queue state
  private queue: Track[];
  private oldQueue: Track[]; // Backup for shuffle/unshuffle
  private queueCursor: number | null;
  private queueOrigin: QueueOrigin | null;

  // Playback modes
  private repeat: Repeat;
  private shuffle: boolean;

  // Cached state for useSyncExternalStore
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

    this.audio = new Audio();
    this.queue = [];
    this.oldQueue = [];
    this.queueCursor = null;
    this.queueOrigin = null;
    this.repeat = mergedOptions.repeat;
    this.shuffle = mergedOptions.shuffle;

    this.audio.defaultPlaybackRate = mergedOptions.playbackRate;
    this.audio.playbackRate = mergedOptions.playbackRate;
    this.audio.volume = mergedOptions.volume;
    this.audio.muted = mergedOptions.muted;

    this.setupAudioListeners();
    this.setupMediaSession();

    // Bind methods that are used as callbacks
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
    this.setTrack = this.setTrack.bind(this);
    this.setCurrentTime = this.setCurrentTime.bind(this);
    this.setVolume = this.setVolume.bind(this);
    this.toggleMute = this.toggleMute.bind(this);
    this.unmute = this.unmute.bind(this);
    this.setPlaybackRate = this.setPlaybackRate.bind(this);
  }

  /**
   * Setup internal audio element event listeners
   */
  private setupAudioListeners() {
    this.audio.addEventListener('play', () => {
      this.emit('play');
      this.emitStateChange();
    });

    this.audio.addEventListener('pause', () => {
      this.emit('pause');
      this.emitStateChange();
    });

    this.audio.addEventListener('ended', async () => {
      this.emit('ended');
      // Auto-advance to next track (passes autoAdvance=true so Repeat One replays)
      await this.next(true);
    });

    this.audio.addEventListener('error', () => {
      if (this.audio.error) {
        this.emit('error', this.audio.error);
      }
    });

    this.audio.addEventListener('timeupdate', () => {
      this.emit('timeupdate', this.audio.currentTime);
    });

    this.audio.addEventListener('loadstart', () => {
      this.emit('loadstart');
    });

    // Emit volume changes
    this.audio.addEventListener('volumechange', () => {
      this.emitStateChange();
    });
  }

  /**
   * Setup MediaSession integration (for OS media controls, MPRIS, etc.)
   */
  private setupMediaSession() {
    if (!('mediaSession' in navigator)) {
      return;
    }

    // Update playback state when audio plays
    this.audio.addEventListener('play', () => {
      navigator.mediaSession.playbackState = 'playing';
    });

    // Update playback state when audio pauses
    this.audio.addEventListener('pause', () => {
      navigator.mediaSession.playbackState = 'paused';
    });

    // Sync metadata when track loads
    this.audio.addEventListener('loadstart', async () => {
      await this.syncMediaSession();
    });

    // Setup action handlers
    navigator.mediaSession.setActionHandler('play', () => {
      this.play().catch(logAndNotifyError);
    });
    navigator.mediaSession.setActionHandler('pause', () => {
      this.pause();
    });
    navigator.mediaSession.setActionHandler('previoustrack', () => {
      this.previous().catch(logAndNotifyError);
    });
    navigator.mediaSession.setActionHandler('nexttrack', () => {
      this.next().catch(logAndNotifyError);
    });
  }

  /**
   * Sync current track metadata with MediaSession API
   */
  private async syncMediaSession() {
    if (!('mediaSession' in navigator) || !('MediaMetadata' in globalThis)) {
      return;
    }

    const track = this.getTrack();
    if (!track) {
      return;
    }

    const cover = await getCover(track.path);

    navigator.mediaSession.metadata = new MediaMetadata({
      title: track.title,
      artist: track.artists.join(', '),
      album: track.album,
      artwork: cover ? [{ src: cover }] : undefined,
    });
  }

  /**
   * Emit state change event for React hooks
   */
  private emitStateChange() {
    // Invalidate cache when state changes
    this.state = null;
    this.emit('stateChange', this.getState());
  }

  /**
   * Get current player state snapshot with caching for useSyncExternalStore.
   * Returns the same reference when called multiple times without state changes.
   */
  getState(): PlayerState {
    // Return cached state if available
    if (this.state !== null) {
      return this.state;
    }

    // Create new state object
    this.state = {
      queue: [...this.queue],
      queueCursor: this.queueCursor,
      queueOrigin: this.queueOrigin,
      repeat: this.repeat,
      shuffle: this.shuffle,
      volume: this.audio.volume,
      muted: this.audio.muted,
      isPaused: this.audio.paused,
    };

    return this.state;
  }

  // ============================================================================
  // Playback controls
  // ============================================================================

  async play() {
    if (!this.audio.src) {
      throw new Error('Trying to play a track but no audio.src is defined');
    }

    try {
      await this.audio.play();
    } catch (error) {
      // Rapid track switches or pause/stop during load abort the in-flight play()
      if (error instanceof DOMException && error.name === 'AbortError') {
        return;
      }
      throw error;
    }
  }

  pause() {
    this.audio.pause();
  }

  stop() {
    this.audio.pause();

    this.queue = [];
    this.oldQueue = [];
    this.queueCursor = null;
    this.queueOrigin = null;
    this.emit('stop');
    this.emitStateChange();
  }

  async playPause() {
    try {
      if (this.audio.paused && this.queue.length > 0) {
        await this.play();
      } else {
        this.pause();
      }
    } catch (error) {
      logAndNotifyError(error);
    }
  }

  /**
   * Jump to next track in queue.
   * When `autoAdvance` is true (natural track end), Repeat One replays the current track.
   * Manual Next always advances, regardless of Repeat One.
   */
  async next(autoAdvance = false) {
    if (this.queueCursor === null) {
      return;
    }

    let newQueueCursor: number;

    if (this.repeat === 'One' && autoAdvance === true) {
      newQueueCursor = this.queueCursor;
    } else if (
      this.repeat === 'All' &&
      this.queueCursor === this.queue.length - 1
    ) {
      // Last track with repeat all -> go to first
      newQueueCursor = 0;
    } else {
      newQueueCursor = this.queueCursor + 1;
    }

    const track = this.queue[newQueueCursor];

    if (track !== undefined) {
      this.queueCursor = newQueueCursor;
      await this.setTrack(track);
      await this.play();
    } else {
      this.stop();
    }
  }

  /**
   * Jump to previous track, or restart current track if > 5 seconds.
   * On the first track with Repeat All, wraps to the last track.
   * On the first track otherwise, restarts the current track.
   */
  async previous() {
    if (this.queueCursor === null) {
      return;
    }

    let newQueueCursor = this.queueCursor;

    // If track started less than 5 seconds ago, play the previous track
    if (this.audio.currentTime < 5) {
      if (this.queueCursor > 0) {
        newQueueCursor = this.queueCursor - 1;
      } else if (this.repeat === 'All' && this.queue.length > 0) {
        newQueueCursor = this.queue.length - 1;
      } else {
        newQueueCursor = 0;
      }
    }

    const track = this.queue[newQueueCursor];

    if (track !== undefined) {
      this.queueCursor = newQueueCursor;
      await this.setTrack(track);
      await this.play();
    } else {
      this.stop();
    }
  }

  // ============================================================================
  // Queue management
  // ============================================================================

  /**
   * Start playing a new queue
   */
  async start(
    tracks: Track[],
    trackID: string | null,
    queueOrigin: QueueOrigin,
  ) {
    if (tracks.length === 0) {
      return;
    }

    const targetTrackID = trackID ?? tracks[0].id;
    const queuePosition = tracks.findIndex((t) => t.id === targetTrackID);

    if (queuePosition === -1) {
      return;
    }

    let queue = [...tracks];
    let queueCursor = queuePosition;
    const oldQueue = [...tracks];

    // Apply shuffle if enabled
    if (this.shuffle) {
      queue = shuffleTracks(queue, queueCursor);
      queueCursor = 0;
    }

    this.queue = queue;
    this.oldQueue = oldQueue;
    this.queueCursor = queueCursor;
    this.queueOrigin = queueOrigin;

    const track = queue[queueCursor];
    await this.setTrack(track);
    await this.play().catch(logAndNotifyError);
  }

  /**
   * Start playing from a specific position in the current queue
   */
  async startFromQueue(index: number) {
    const track = this.queue[index];
    if (!track) {
      return;
    }

    this.queueCursor = index;
    await this.setTrack(track);
    await this.play();
  }

  /**
   * Add tracks to the end of the queue.
   * If the queue was empty, loads the first track so Play succeeds.
   */
  addToQueue(tracks: Track[]) {
    if (tracks.length === 0) {
      return;
    }

    const wasEmpty = this.queueCursor === null;
    this.queue = [...this.queue, ...tracks];

    if (this.shuffle) {
      this.oldQueue = [...this.oldQueue, ...tracks];
    }

    if (wasEmpty) {
      // If queue was empty, set cursor to 0 and load the track
      this.queueCursor = 0;
      void this.setTrack(tracks[0]);
      return;
    }

    this.emitStateChange();
  }

  /**
   * Add tracks after the currently playing track.
   * If the queue was empty, loads the first track so Play succeeds.
   */
  addNextInQueue(tracks: Track[]) {
    if (tracks.length === 0) {
      return;
    }

    if (this.queueCursor === null) {
      this.queue = [...tracks];
      if (this.shuffle) {
        this.oldQueue = [...tracks];
      }
      this.queueCursor = 0;
      void this.setTrack(tracks[0]);
      return;
    }

    this.queue.splice(this.queueCursor + 1, 0, ...tracks);

    if (this.shuffle) {
      const currentTrackID = this.queue[this.queueCursor]?.id;
      const oldIndex = this.oldQueue.findIndex(
        (track) => track.id === currentTrackID,
      );
      if (oldIndex !== -1) {
        this.oldQueue.splice(oldIndex + 1, 0, ...tracks);
      } else {
        this.oldQueue = [...this.oldQueue, ...tracks];
      }
    }

    this.emitStateChange();
  }

  /**
   * Remove a track from the queue (relative to the current track).
   * Also removes it from oldQueue when shuffle is active.
   */
  removeFromQueue(index: number) {
    if (this.queueCursor === null) {
      return;
    }

    // Convert relative index to absolute
    const absoluteIndex = this.queueCursor + index + 1;
    const [removedTrack] = this.queue.splice(absoluteIndex, 1);

    if (this.shuffle && removedTrack !== undefined) {
      const oldIndex = this.oldQueue.findIndex(
        (track) => track.id === removedTrack.id,
      );
      if (oldIndex !== -1) {
        this.oldQueue.splice(oldIndex, 1);
      }
    }

    this.emitStateChange();
  }

  /**
   * Clear all tracks after the current one.
   * Also prunes removed tracks from oldQueue when shuffle is active.
   */
  clearQueue() {
    if (this.queueCursor === null) {
      return;
    }

    this.queue = this.queue.slice(0, this.queueCursor + 1);

    if (this.shuffle) {
      const remainingCounts = new Map<string, number>();
      for (const track of this.queue) {
        remainingCounts.set(track.id, (remainingCounts.get(track.id) ?? 0) + 1);
      }
      this.oldQueue = this.oldQueue.filter((track) => {
        const count = remainingCounts.get(track.id) ?? 0;
        if (count > 0) {
          remainingCounts.set(track.id, count - 1);
          return true;
        }
        return false;
      });
    }

    this.emitStateChange();
  }

  /**
   * Set the entire queue (used for reordering).
   * Also syncs oldQueue when shuffle is active.
   */
  setQueue(tracks: Track[]) {
    this.queue = tracks;

    if (this.shuffle) {
      const newCounts = new Map<string, number>();
      for (const track of tracks) {
        newCounts.set(track.id, (newCounts.get(track.id) ?? 0) + 1);
      }
      const syncedOldQueue = this.oldQueue.filter((track) => {
        const count = newCounts.get(track.id) ?? 0;
        if (count > 0) {
          newCounts.set(track.id, count - 1);
          return true;
        }
        return false;
      });
      for (const track of tracks) {
        const count = newCounts.get(track.id) ?? 0;
        if (count > 0) {
          syncedOldQueue.push(track);
          newCounts.set(track.id, count - 1);
        }
      }
      this.oldQueue = syncedOldQueue;
    }

    this.emitStateChange();
  }

  /**
   * Get the current queue
   */
  getQueue(): Track[] {
    return [...this.queue];
  }

  /**
   * Get queue cursor
   */
  getQueueCursor(): number | null {
    return this.queueCursor;
  }

  /**
   * Get queue origin
   */
  getQueueOrigin(): QueueOrigin | null {
    return this.queueOrigin;
  }

  // ============================================================================
  // Shuffle & Repeat
  // ============================================================================

  /**
   * Toggle shuffle mode.
   * When enabling, shuffles the queue and backs up the original order to oldQueue.
   * When disabling, restores the original order from oldQueue.
   */
  async toggleShuffle() {
    const nextShuffleState = !this.shuffle;

    if (this.queueCursor === null) {
      this.shuffle = nextShuffleState;
      this.emitStateChange();
      await ConfigBridge.set('audio_shuffle', nextShuffleState);
      return;
    }

    const currentTrack = this.queue[this.queueCursor];

    if (nextShuffleState) {
      // Enable shuffle
      const newQueue = shuffleTracks([...this.queue], this.queueCursor);
      this.oldQueue = [...this.queue];
      this.queue = newQueue;
      this.queueCursor = 0;
    } else {
      // Disable shuffle - restore original order
      const restoredQueue =
        this.oldQueue.length > 0 ? [...this.oldQueue] : [...this.queue];
      const currentTrackIndex = currentTrack
        ? restoredQueue.findIndex((track) => track.id === currentTrack.id)
        : -1;
      this.queue = restoredQueue;
      this.queueCursor =
        currentTrackIndex !== -1
          ? currentTrackIndex
          : restoredQueue.length > 0
            ? 0
            : null;
    }

    this.shuffle = nextShuffleState;
    this.emitStateChange();
    await ConfigBridge.set('audio_shuffle', nextShuffleState);
  }

  /**
   * Toggle repeat mode (cycles through None -> All -> One -> None)
   */
  async toggleRepeat() {
    let nextRepeatState: Repeat = 'None';

    // Cycle through modes
    switch (this.repeat) {
      case 'None':
        nextRepeatState = 'All';
        break;
      case 'All':
        nextRepeatState = 'One';
        break;
      case 'One':
        nextRepeatState = 'None';
        break;
    }

    this.repeat = nextRepeatState;
    this.emitStateChange();
    await ConfigBridge.set('audio_repeat', nextRepeatState);
  }

  /**
   * Get shuffle state
   */
  getShuffle(): boolean {
    return this.shuffle;
  }

  /**
   * Get repeat state
   */
  getRepeat(): Repeat {
    return this.repeat;
  }

  // ============================================================================
  // Track management
  // ============================================================================

  async setTrack(track: Track) {
    this.audio.src = convertFileSrc(track.path);

    this.emit('trackChange', track);
    this.emitStateChange();
  }

  /**
   * Get the currently playing track (from queue at cursor position)
   */
  getTrack(): Track | null {
    if (this.queue.length > 0 && this.queueCursor !== null) {
      return this.queue[this.queueCursor];
    }
    return null;
  }

  // ============================================================================
  // Audio controls
  // ============================================================================

  setCurrentTime(time: number) {
    this.audio.currentTime = time;
  }

  getCurrentTime(): number {
    return this.audio.currentTime;
  }

  setVolume(volume: number) {
    this.audio.volume = volume;
    this.emitStateChange();
    this.saveVolumeDebounced(volume);
  }

  /**
   * Debounced volume save to avoid too many writes to config
   */
  private readonly saveVolumeDebounced = debounce((volume: number) => {
    void ConfigBridge.set('audio_volume', volume);
  }, 500);

  getVolume(): number {
    return this.audio.volume;
  }

  async toggleMute() {
    this.audio.muted = !this.audio.muted;
    this.emitStateChange();
    await ConfigBridge.set('audio_muted', this.audio.muted);
  }

  async unmute() {
    this.audio.muted = false;
    this.emitStateChange();
    await ConfigBridge.set('audio_muted', this.audio.muted);
  }

  isMuted(): boolean {
    return this.audio.muted;
  }

  isPaused(): boolean {
    return this.audio.paused;
  }

  async setPlaybackRate(rate: number) {
    // Validate range
    if (!Number.isNaN(rate) && rate >= 0.5 && rate <= 5) {
      this.audio.playbackRate = rate;
      this.audio.defaultPlaybackRate = rate;
      this.emitStateChange();
      await ConfigBridge.set('audio_playback_rate', rate);
    } else {
      this.audio.playbackRate = 1.0;
      this.audio.defaultPlaybackRate = 1.0;
      this.emitStateChange();
      await ConfigBridge.set('audio_playback_rate', null);
    }
  }

  getPlaybackRate(): number {
    return this.audio.playbackRate;
  }
}

export type PlayerInstance = InstanceType<typeof Player>;

/**
 * Create and export singleton player instance
 */
const playerInstance = new Player({
  volume: ConfigBridge.getInitial('audio_volume'),
  playbackRate: ConfigBridge.getInitial('audio_playback_rate') ?? 1,
  muted: ConfigBridge.getInitial('audio_muted'),
  repeat: ConfigBridge.getInitial('audio_repeat'),
  shuffle: ConfigBridge.getInitial('audio_shuffle'),
});

export default playerInstance;

// Expose for debugging
window.__MUSEEKS_PLAYER = playerInstance;

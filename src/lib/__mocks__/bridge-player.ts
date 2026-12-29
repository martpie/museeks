import type {
  PlayerStateSnapshot,
  QueueOrigin,
  Repeat,
  Track,
} from '../../generated/typings';
import type { PlayerBridgeInterface } from '../bridge-player';
import { shuffleTracks } from '../utils-player';
import ConfigBridge from './bridge-config';

let queue: Track[] = [];
let oldQueue: Track[] = [];
let queueCursor: number | null = null;
let queueOrigin: QueueOrigin | null = null;
let repeat: Repeat = 'None';
let shuffle = false;
let volume = 1.0;
let muted = false;
let playbackRate = 1.0;
let isPaused = true;
let currentTime = 0;

function snapshot(): PlayerStateSnapshot {
  return {
    queue: [...queue],
    queue_cursor: queueCursor,
    queue_origin: queueOrigin,
    repeat,
    shuffle,
    volume,
    muted,
    playback_rate: playbackRate,
    is_paused: isPaused,
    current_time: currentTime,
  };
}

const PlayerBridge: PlayerBridgeInterface = {
  async getState() {
    return snapshot();
  },

  async play() {
    if (queueCursor !== null && queue[queueCursor] !== undefined) {
      isPaused = false;
    }
    return snapshot();
  },

  async pause() {
    isPaused = true;
    return snapshot();
  },

  async playPause() {
    if (isPaused && queue.length > 0) {
      isPaused = false;
    } else {
      isPaused = true;
    }
    return snapshot();
  },

  async stop() {
    queue = [];
    oldQueue = [];
    queueCursor = null;
    queueOrigin = null;
    isPaused = true;
    currentTime = 0;
    return snapshot();
  },

  async next() {
    if (queueCursor === null) {
      return snapshot();
    }

    let nextCursor: number;
    if (repeat === 'One') {
      nextCursor = queueCursor;
    } else if (repeat === 'All' && queueCursor === queue.length - 1) {
      nextCursor = 0;
    } else {
      nextCursor = queueCursor + 1;
    }

    if (queue[nextCursor] !== undefined) {
      queueCursor = nextCursor;
      isPaused = false;
      currentTime = 0;
      return snapshot();
    }

    return this.stop();
  },

  async previous() {
    if (queueCursor === null) {
      return snapshot();
    }

    if (currentTime >= 5) {
      currentTime = 0;
      isPaused = false;
      return snapshot();
    }

    let prevCursor: number | null;
    if (queueCursor > 0) {
      prevCursor = queueCursor - 1;
    } else if (repeat === 'All' && queue.length > 0) {
      prevCursor = queue.length - 1;
    } else {
      prevCursor = null;
    }

    if (prevCursor !== null && queue[prevCursor] !== undefined) {
      queueCursor = prevCursor;
      isPaused = false;
      currentTime = 0;
      return snapshot();
    }

    return this.stop();
  },

  async start(tracks, trackID, origin) {
    if (tracks.length === 0) {
      return snapshot();
    }

    const targetID = trackID ?? tracks[0].id;
    const pos = tracks.findIndex((t) => t.id === targetID);
    if (pos === -1) {
      return snapshot();
    }

    oldQueue = [...tracks];
    if (shuffle) {
      queue = shuffleTracks([...tracks], pos);
      queueCursor = 0;
    } else {
      queue = [...tracks];
      queueCursor = pos;
    }

    queueOrigin = origin;
    isPaused = false;
    currentTime = 0;
    return snapshot();
  },

  async startFromQueue(index) {
    if (queue[index] !== undefined) {
      queueCursor = index;
      isPaused = false;
      currentTime = 0;
    }
    return snapshot();
  },

  async addToQueue(tracks) {
    if (tracks.length === 0) {
      return snapshot();
    }
    oldQueue = [...oldQueue, ...tracks];
    queue = [...queue, ...tracks];
    if (queueCursor === null) {
      queueCursor = 0;
    }
    return snapshot();
  },

  async addNextInQueue(tracks) {
    if (tracks.length === 0) {
      return snapshot();
    }
    if (queueCursor === null) {
      queue = [...tracks];
      oldQueue = [...tracks];
      queueCursor = 0;
    } else {
      queue.splice(queueCursor + 1, 0, ...tracks);
      oldQueue = [...oldQueue, ...tracks];
    }
    return snapshot();
  },

  async removeFromQueue(index) {
    if (queueCursor === null) {
      return snapshot();
    }
    const absIndex = queueCursor + index + 1;
    if (absIndex < queue.length) {
      const [removed] = queue.splice(absIndex, 1);
      const oldIdx = oldQueue.findLastIndex((t) => t.id === removed.id);
      if (oldIdx !== -1) {
        oldQueue.splice(oldIdx, 1);
      }
    }
    return snapshot();
  },

  async clearQueue() {
    if (queueCursor === null) {
      return snapshot();
    }
    queue = queue.slice(0, queueCursor + 1);
    const keptIds = new Set(queue.map((t) => t.id));
    oldQueue = oldQueue.filter((t) => keptIds.has(t.id));
    return snapshot();
  },

  async setQueue(tracks) {
    const currentId = queueCursor !== null ? queue[queueCursor]?.id : null;
    queue = [...tracks];
    if (currentId !== null) {
      const newIdx = queue.findIndex((t) => t.id === currentId);
      if (newIdx !== -1) {
        queueCursor = newIdx;
      }
    }
    if (!shuffle) {
      oldQueue = [...queue];
    }
    return snapshot();
  },

  async toggleShuffle() {
    const nextShuffle = !shuffle;
    if (queueCursor !== null && queue[queueCursor] !== undefined) {
      const currentID = queue[queueCursor].id;
      if (nextShuffle) {
        oldQueue = [...queue];
        queue = shuffleTracks([...queue], queueCursor);
        queueCursor = 0;
      } else {
        const idx = oldQueue.findIndex((t) => t.id === currentID);
        if (idx !== -1) {
          queue = [...oldQueue];
          queueCursor = idx;
        }
      }
    }
    shuffle = nextShuffle;
    await ConfigBridge.set('audio_shuffle', shuffle);
    return snapshot();
  },

  async toggleRepeat() {
    switch (repeat) {
      case 'None':
        repeat = 'All';
        break;
      case 'All':
        repeat = 'One';
        break;
      case 'One':
        repeat = 'None';
        break;
    }
    await ConfigBridge.set('audio_repeat', repeat);
    return snapshot();
  },

  async seek(time) {
    currentTime = Math.max(0, time);
    return snapshot();
  },

  async setVolume(nextVolume) {
    volume = Math.max(0, Math.min(1, nextVolume));
    await ConfigBridge.set('audio_volume', volume);
    return snapshot();
  },

  async toggleMute() {
    muted = !muted;
    await ConfigBridge.set('audio_muted', muted);
    return snapshot();
  },

  async unmute() {
    muted = false;
    await ConfigBridge.set('audio_muted', false);
    return snapshot();
  },

  async setPlaybackRate(rate) {
    if (rate !== null && !Number.isNaN(rate) && rate >= 0.5 && rate <= 5) {
      playbackRate = rate;
      await ConfigBridge.set('audio_playback_rate', rate);
    } else {
      playbackRate = 1.0;
      await ConfigBridge.set('audio_playback_rate', null);
    }
    return snapshot();
  },
};

export default PlayerBridge;

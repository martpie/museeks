import { listen } from '@tauri-apps/api/event';
import { useEffect } from 'react';

import type {
  IPCEvent,
  PlayerErrorPayload,
  PlayerStateSnapshot,
} from '../generated/typings';
import player from '../lib/player';
import { logAndNotifyError } from '../lib/utils';

function IPCPlayerEvents() {
  useEffect(() => {
    player.hydrate().catch(logAndNotifyError);

    const unlistenerPromises = [
      listen<PlayerStateSnapshot>(
        'PlayerStateChanged' satisfies IPCEvent,
        ({ payload }) => {
          player.applySnapshot(payload);
        },
      ),
      listen<number>('PlayerTimeUpdate' satisfies IPCEvent, ({ payload }) => {
        player.applyTimeUpdate(payload);
      }),
      listen('PlayerTrackEnded' satisfies IPCEvent, () => {
        player.emitEnded();
      }),
      listen<PlayerErrorPayload>(
        'PlayerError' satisfies IPCEvent,
        ({ payload }) => {
          player.emitError(payload);
        },
      ),
    ];

    return function cleanup() {
      void Promise.all(unlistenerPromises).then((unlisteners) => {
        unlisteners.forEach((unlisten) => {
          unlisten();
        });
      });
    };
  }, []);

  return null;
}

export default IPCPlayerEvents;

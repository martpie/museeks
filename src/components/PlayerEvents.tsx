import { useNavigate } from '@tanstack/react-router';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { sendNotification } from '@tauri-apps/plugin-notification';
import { useEffect } from 'react';

import type { PlayerErrorPayload } from '../generated/typings';
import { usePlayerState } from '../hooks/usePlayer';
import ConfigBridge from '../lib/bridge-config';
import { getCover } from '../lib/cover';
import player from '../lib/player';
import { goToPlayingTrack } from '../lib/queue-origin';
import toastManager from '../lib/toast-manager';
import { logAndNotifyError } from '../lib/utils';

const AUDIO_ERRORS = {
  aborted: 'The audio playback was aborted.',
  corrupt: 'The audio playback was aborted due to a corruption problem.',
  notFound:
    'The track file could not be found. It may be due to a file move or an unmounted partition.',
  unsupportedFormat: 'The audio format is not supported.',
  device: 'Could not open an audio output device.',
  unknown: 'An unknown error occurred.',
};

function PlayerEvents() {
  const queueOrigin = usePlayerState((state) => state.queueOrigin);
  const navigate = useNavigate();

  useEffect(() => {
    function handleAudioError(error: PlayerErrorPayload) {
      switch (error.kind) {
        case 'Aborted':
          toastManager.add({ title: AUDIO_ERRORS.aborted, type: 'warning' });
          break;
        case 'Corrupt':
          toastManager.add({ title: AUDIO_ERRORS.corrupt, type: 'danger' });
          break;
        case 'NotFound':
          toastManager.add({ title: AUDIO_ERRORS.notFound, type: 'danger' });
          break;
        case 'UnsupportedFormat':
          toastManager.add({
            title: AUDIO_ERRORS.unsupportedFormat,
            type: 'danger',
          });
          break;
        case 'Device':
          toastManager.add({ title: AUDIO_ERRORS.device, type: 'danger' });
          break;
        default:
          toastManager.add({ title: AUDIO_ERRORS.unknown, type: 'danger' });
          break;
      }
    }

    async function notifyTrackChange() {
      const track = player.getTrack();
      const isEnabled = await ConfigBridge.get('notifications');
      const isMinimized = await getCurrentWindow()
        .isMinimized()
        .catch(logAndNotifyError);
      const isFocused = await getCurrentWindow()
        .isFocused()
        .catch(logAndNotifyError);

      if (track == null || !isEnabled || isFocused || !isMinimized) {
        return;
      }

      const cover = await getCover(track.path);

      sendNotification({
        title: track.title,
        body: `${track.artists.join(', ')}\n${track.album}`,
        silent: true,
        icon: cover ?? undefined,
      });
    }

    async function onTrackEnded() {
      const isFocused = await getCurrentWindow().isFocused();

      if (
        (await ConfigBridge.get('audio_follow_playing_track')) &&
        !isFocused
      ) {
        goToPlayingTrack(queueOrigin, navigate);
      }
    }

    player.on('play', notifyTrackChange);
    player.on('error', handleAudioError);
    player.on('ended', onTrackEnded);

    return function cleanup() {
      player.off('play', notifyTrackChange);
      player.off('error', handleAudioError);
      player.off('ended', onTrackEnded);
    };
  }, [queueOrigin, navigate]);

  return null;
}

export default PlayerEvents;

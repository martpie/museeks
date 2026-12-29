import { i18n } from '@lingui/core';
import { beforeEach, vi } from 'vite-plus/test';
import { page } from 'vite-plus/test/context';
import { render } from 'vitest-browser-react';

import { MOCK_CONFIG } from '../lib/__mocks__/bridge-config.ts';
import { messages } from '../translations/en.po';

type Whatever = () => void | Promise<void>;
type TauriEventCallback = (event: { event: string; payload: unknown }) => void;

const tauriEventCallbacks = new Map<number, TauriEventCallback>();
const tauriEventListeners = new Map<string, Set<number>>();
let nextTauriCallbackId = 1;

export function emitTauriEvent(event: string, payload?: unknown) {
  const listenerIds = tauriEventListeners.get(event);
  if (!listenerIds) {
    return;
  }

  for (const id of listenerIds) {
    tauriEventCallbacks.get(id)?.({ event, payload });
  }
}

/**
 * E2E test setup, stubbing globals, bridges, setting up i18n and rendering the app
 */
export function beforeEachSetup() {
  beforeEach(async () => {
    tauriEventCallbacks.clear();
    tauriEventListeners.clear();
    nextTauriCallbackId = 1;

    // Stub Museeks Globals
    vi.stubGlobal('__MUSEEKS_INITIAL_CONFIG', MOCK_CONFIG);
    vi.stubGlobal('__MUSEEKS_INITIAL_QUEUE', []);
    vi.stubGlobal('__MUSEEKS_PLATFORM', import.meta.env.PLATFORM);

    // Stub Tauri Globals
    vi.stubGlobal('__TAURI_INTERNALS__', {
      __TAURI_PATTERN__: { pattern: 'brownfield' },
      plugins: { path: { sep: '/', delimiter: ':' } },
      metadata: {
        currentWindow: { label: 'main' },
        currentWebview: { label: 'main' },
      },
      callbacks: new Map(),
      // mocks
      invoke: vi.fn<(cmd: string, args?: Record<string, unknown>) => unknown>(
        (cmd, args) => {
          if (cmd === 'plugin:event|listen' && args) {
            const eventName = args.event as string;
            const handlerId = args.handler as number;
            const listeners = tauriEventListeners.get(eventName) ?? new Set();
            listeners.add(handlerId);
            tauriEventListeners.set(eventName, listeners);
            return handlerId;
          }
          return undefined;
        },
      ),
      convertFileSrc: (path: string) => path,
      ipc: vi.fn<Whatever>(),
      postMessage: vi.fn<Whatever>(),
      runCallback: vi.fn<Whatever>(),
      transformCallback: vi.fn<(callback?: TauriEventCallback) => number>(
        (callback) => {
          const id = nextTauriCallbackId++;
          if (callback) {
            tauriEventCallbacks.set(id, callback);
          }
          return id;
        },
      ),
      unregisterCallback: vi.fn<(id: number) => void>((id) => {
        tauriEventCallbacks.delete(id);
        for (const listeners of tauriEventListeners.values()) {
          listeners.delete(id);
        }
      }),
    });
    vi.stubGlobal('__TAURI_EVENT_PLUGIN_INTERNALS__', {
      unregisterListener: vi.fn<(event: string, id: number) => void>(
        (event, id) => {
          tauriEventListeners.get(event)?.delete(id);
        },
      ),
    });
    vi.stubGlobal('__TAURI_OS_PLUGIN_INTERNALS__', {
      // TODO: replace that with Linux values
      arch: 'aarch64',
      eol: '↵',
      exe_extension: '',
      family: 'unix',
      os_type: 'macos',
      platform: 'macos',
      version: '15.5.0',
    });

    // Activate Lingui
    i18n.load('en', messages);
    i18n.activate('en');

    // Mock Bridges
    vi.doMock('../lib/bridge-database');
    vi.doMock('../lib/bridge-config');
    vi.doMock('../lib/cover');

    // Reset mock database, config, player, and library store state between tests
    const { default: DatabaseBridge } = await import('../lib/bridge-database');
    await DatabaseBridge.reset();
    const { default: ConfigBridge } = await import('../lib/bridge-config');
    await ConfigBridge.multiSet(MOCK_CONFIG);
    const { default: player } = await import('../lib/player');
    player.stop();
    while (player.getRepeat() !== 'None') {
      await player.toggleRepeat();
    }
    if (player.getShuffle()) {
      await player.toggleShuffle();
    }
    await player.unmute();
    player.setVolume(1);
    await player.setPlaybackRate(1);
    const { default: useLibraryStore } = await import('../lib/store');
    useLibraryStore.setState({ search: '' });
    const { default: queryClient } = await import('../lib/query-client');
    queryClient.clear();

    // Initial Location
    window.location.hash = '#/library';

    // Render the app and navigate to /library so prior tests don't leak route state
    const { app } = await import('../main.tsx');
    await render(app, {
      wrapper: ({ children }) => <div id="wrap">{children}</div>,
    });
    await getMainNavigation().getByRole('link', { name: 'Library' }).click();
  });
}

/** ----------------------------------------------------------------------------
 * Various helpers for triggering common actions on e2e tests
 * -------------------------------------------------------------------------- */

// Get the main navigation element for main navigation between library, settings, etc
export function getMainNavigation() {
  return page.getByRole('navigation', { name: 'Main navigation' });
}

// Get the track list element
export function getTrackList() {
  return page.getByRole('listbox', { name: 'Track list' });
}

// Get a track row by its title
export function getTrackByName(name: string | RegExp) {
  return getTrackList().getByRole('option', { name });
}

// Get a track row by its position in the list
export function getTrackAt(index: number) {
  return getTrackList().getByRole('option').nth(index);
}

// Get a sort button from the track list header by column name
export function getSortButton(name: string) {
  return page
    .getByRole('group', { name: 'Track list sorting options' })
    .getByRole('button', { name });
}

// Trigger a fake scan of the library based on mocks
export async function setupScannedLibrary() {
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await page.getByRole('button', { name: 'Scan' }).click();
  await getMainNavigation().getByRole('link', { name: 'Library' }).click();
}

import { afterEach, describe, expect, test, vi } from 'vite-plus/test';

import CoverBridge from '../bridge-cover';

const TRACK_ID = '550e8400-e29b-41d4-a716-446655440000';

function stubTauriInternals(
  os: 'unix' | 'windows',
  invokeMock = vi.fn<(...args: unknown[]) => Promise<unknown>>(),
) {
  vi.stubGlobal('window', {
    __TAURI_INTERNALS__: {
      convertFileSrc: (id: string, protocol = 'asset') => {
        const encoded = encodeURIComponent(id);
        return os === 'windows'
          ? `http://${protocol}.localhost/${encoded}`
          : `${protocol}://localhost/${encoded}`;
      },
      invoke: invokeMock,
    },
  });
  return invokeMock;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('CoverBridge.getUrl', () => {
  test('builds cover:// protocol URLs on macOS/Linux with optional resolution and cache-bust version', () => {
    stubTauriInternals('unix');

    expect(CoverBridge.getUrl(TRACK_ID)).toBe(`cover://localhost/${TRACK_ID}`);
    expect(CoverBridge.getUrl(TRACK_ID, 'default')).toBe(
      `cover://localhost/${TRACK_ID}`,
    );
    expect(CoverBridge.getUrl(TRACK_ID, 'small')).toBe(
      `cover://localhost/${TRACK_ID}?resolution=small`,
    );
    expect(CoverBridge.getUrl(TRACK_ID, 'default', 3)).toBe(
      `cover://localhost/${TRACK_ID}?v=3`,
    );
    expect(CoverBridge.getUrl(TRACK_ID, 'small', 3)).toBe(
      `cover://localhost/${TRACK_ID}?resolution=small&v=3`,
    );
  });

  test('builds http://cover.localhost URLs on Windows', () => {
    stubTauriInternals('windows');

    expect(CoverBridge.getUrl(TRACK_ID, 'small')).toBe(
      `http://cover.localhost/${TRACK_ID}?resolution=small`,
    );
  });

  test('returns null for empty track IDs', () => {
    stubTauriInternals('unix');
    expect(CoverBridge.getUrl('')).toBeNull();
  });
});

describe('CoverBridge.getPath', () => {
  test('invokes plugin:cover|get_cover_path with track ID and optional resolution', async () => {
    const invokeMock = stubTauriInternals('unix');
    invokeMock.mockResolvedValue('/tmp/cache/covers/default/abc123.jpg');

    const defaultResult = await CoverBridge.getPath(TRACK_ID);
    expect(defaultResult).toBe('/tmp/cache/covers/default/abc123.jpg');
    expect(invokeMock).toHaveBeenCalledWith(
      'plugin:cover|get_cover_path',
      { id: TRACK_ID },
      undefined,
    );

    await CoverBridge.getPath(TRACK_ID, 'small');
    expect(invokeMock).toHaveBeenCalledWith(
      'plugin:cover|get_cover_path',
      { id: TRACK_ID, resolution: 'small' },
      undefined,
    );
  });

  test('returns null without calling IPC for empty track IDs', async () => {
    const invokeMock = stubTauriInternals('unix');

    const result = await CoverBridge.getPath('');

    expect(result).toBeNull();
    expect(invokeMock).not.toHaveBeenCalled();
  });
});

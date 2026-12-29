import { afterEach, describe, expect, test, vi } from 'vite-plus/test';

import { getCoverPath, getCoverUrl } from '../cover';

function stubTauriInternals(
  os: 'unix' | 'windows',
  invokeMock = vi.fn<(...args: unknown[]) => Promise<unknown>>(),
) {
  vi.stubGlobal('window', {
    __TAURI_INTERNALS__: {
      convertFileSrc: (filePath: string, protocol = 'asset') => {
        const encoded = encodeURIComponent(filePath);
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

describe('getCoverUrl', () => {
  test('builds cover:// protocol URLs on macOS/Linux with size and cache-bust version', () => {
    stubTauriInternals('unix');

    expect(getCoverUrl('/Users/Édith/Music/Track #1?.mp3')).toBe(
      'cover://localhost/%2FUsers%2F%C3%89dith%2FMusic%2FTrack%20%231%3F.mp3?size=md',
    );
    expect(getCoverUrl('/music/song.flac', 'sm')).toBe(
      'cover://localhost/%2Fmusic%2Fsong.flac?size=sm',
    );
    expect(getCoverUrl('/music/song.flac', 'md', 3)).toBe(
      'cover://localhost/%2Fmusic%2Fsong.flac?size=md&v=3',
    );
  });

  test('builds http://cover.localhost URLs on Windows', () => {
    stubTauriInternals('windows');

    expect(getCoverUrl('C:\\Music\\Album\\01.mp3', 'sm')).toBe(
      'http://cover.localhost/C%3A%5CMusic%5CAlbum%5C01.mp3?size=sm',
    );
  });

  test('returns null for empty paths', () => {
    stubTauriInternals('unix');
    expect(getCoverUrl('')).toBeNull();
  });
});

describe('getCoverPath', () => {
  test('invokes plugin:cover|get_cover_path with path and size', async () => {
    const invokeMock = stubTauriInternals('unix');
    invokeMock.mockResolvedValue('/tmp/cache/covers/md/abc123.jpg');

    const result = await getCoverPath('/music/song.mp3', 'md');

    expect(result).toBe('/tmp/cache/covers/md/abc123.jpg');
    expect(invokeMock).toHaveBeenCalledWith(
      'plugin:cover|get_cover_path',
      { path: '/music/song.mp3', size: 'md' },
      undefined,
    );
  });

  test('returns null without calling IPC for empty paths', async () => {
    const invokeMock = stubTauriInternals('unix');

    const result = await getCoverPath('');

    expect(result).toBeNull();
    expect(invokeMock).not.toHaveBeenCalled();
  });
});

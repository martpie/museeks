import { i18n } from '@lingui/core';
import { I18nProvider } from '@lingui/react';
import { beforeEach, describe, expect, test, vi } from 'vite-plus/test';
import { render } from 'vitest-browser-react';

import type { Track } from '../../generated/typings';
import * as coverModule from '../../lib/cover';
import useLibraryStore from '../../lib/store';
import { messages } from '../../translations/en.po';
import Cover from '../Cover';

vi.mock('../../lib/cover', () => ({
  getCoverUrl:
    vi.fn<
      (
        path: string,
        size?: coverModule.CoverSize,
        version?: number,
      ) => string | null
    >(),
  getCoverPath:
    vi.fn<
      (path: string, size?: coverModule.CoverSize) => Promise<string | null>
    >(),
}));

const VALID_IMAGE_URL =
  'data:image/svg+xml,' +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="red"/></svg>',
  );

const VALID_IMAGE_URL_2 =
  'data:image/svg+xml,' +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="blue"/></svg>',
  );

function makeTrack(path: string): Track {
  return {
    id: path,
    path,
    title: 'Test Track',
    album: 'Test Album',
    album_artist: 'Test Artist',
    album_artist_sort: 'Test Artist',
    artists: ['Test Artist'],
    genres: [],
    year: 2025,
    duration: 180,
    track_no: 1,
    track_of: 1,
    disk_no: 1,
    disk_of: 1,
    is_compilation: false,
  };
}

describe('Cover', () => {
  beforeEach(() => {
    i18n.load('en', messages);
    i18n.activate('en');
    useLibraryStore.setState({ coverCacheVersion: 0 });
    vi.mocked(coverModule.getCoverUrl).mockReset();
  });

  test('renders image with lazy/async loading and reveals it on load', async () => {
    vi.mocked(coverModule.getCoverUrl).mockReturnValue(VALID_IMAGE_URL);

    const screen = await render(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('/music/a.mp3')} size="sm" />
        </div>
      </I18nProvider>,
    );

    const img = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(img).toBeVisible();
    await expect.element(img).toHaveAttribute('loading', 'lazy');
    await expect.element(img).toHaveAttribute('decoding', 'async');
    await expect.element(img).toHaveAttribute('aria-hidden', 'false');
    expect(coverModule.getCoverUrl).toHaveBeenCalledWith(
      '/music/a.mp3',
      'sm',
      0,
    );
  });

  test('falls back cleanly to placeholder when image fails to load and recovers on track switch', async () => {
    vi.mocked(coverModule.getCoverUrl).mockImplementation((path) =>
      path === '/music/missing.mp3'
        ? '/non-existent-cover.jpg'
        : VALID_IMAGE_URL,
    );

    const screen = await render(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('/music/missing.mp3')} size="md" />
        </div>
      </I18nProvider>,
    );

    // Failed image should be removed so only the placeholder icon remains.
    await expect.poll(() => screen.container.querySelector('img')).toBeNull();

    // Switching to a track with a valid cover should mount and reveal the image.
    await screen.rerender(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('/music/valid.mp3')} size="md" />
        </div>
      </I18nProvider>,
    );

    const img = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(img).toBeVisible();
    await expect.element(img).toHaveAttribute('aria-hidden', 'false');
  });

  test('keeps the previous cover visible when switching tracks without flashing the note placeholder', async () => {
    vi.mocked(coverModule.getCoverUrl).mockImplementation((path) => {
      if (path === '/music/track-1.mp3') {
        return VALID_IMAGE_URL;
      }
      if (path === '/music/track-2.mp3') {
        return VALID_IMAGE_URL_2;
      }
      return '/non-existent-cover.jpg';
    });

    const screen = await render(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('/music/track-1.mp3')} size="sm" />
        </div>
      </I18nProvider>,
    );

    const firstImg = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(firstImg).toBeVisible();

    // Switch to another track with a cover: a visible cover stays rendered
    // (no fade-in reset back to the note placeholder).
    await screen.rerender(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('/music/track-2.mp3')} size="sm" />
        </div>
      </I18nProvider>,
    );

    const secondImg = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(secondImg).toHaveAttribute('src', VALID_IMAGE_URL_2);
    await expect.element(secondImg).toBeVisible();
    await expect.element(secondImg).toHaveStyle({ transition: 'none' });

    // Switching to a track with no cover drops back cleanly to the note placeholder.
    await screen.rerender(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('/music/track-no-art.mp3')} size="sm" />
        </div>
      </I18nProvider>,
    );

    await expect.poll(() => screen.container.querySelector('img')).toBeNull();
  });
});

import { i18n } from '@lingui/core';
import { I18nProvider } from '@lingui/react';
import { beforeEach, describe, expect, test, vi } from 'vite-plus/test';
import { render } from 'vitest-browser-react';

import type { Track } from '../../generated/typings';
import CoverBridge, { type CoverResolution } from '../../lib/bridge-cover';
import useLibraryStore from '../../lib/store';
import { messages } from '../../translations/en.po';
import Cover from '../Cover';

vi.mock('../../lib/bridge-cover', () => ({
  default: {
    getUrl:
      vi.fn<
        (
          trackID: string,
          resolution?: CoverResolution,
          version?: number,
        ) => string | null
      >(),
  },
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

function makeTrack(id: string): Track {
  return {
    id,
    path: `/music/${id}.mp3`,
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
    vi.mocked(CoverBridge.getUrl).mockReset();
  });

  test('renders image with lazy/async loading and reveals it on load', async () => {
    vi.mocked(CoverBridge.getUrl).mockReturnValue(VALID_IMAGE_URL);

    const screen = await render(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('track-a')} resolution="small" />
        </div>
      </I18nProvider>,
    );

    const img = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(img).toBeVisible();
    await expect.element(img).toHaveAttribute('loading', 'lazy');
    await expect.element(img).toHaveAttribute('decoding', 'async');
    await expect.element(img).toHaveAttribute('aria-hidden', 'false');
    expect(CoverBridge.getUrl).toHaveBeenCalledWith('track-a', 'small', 0);
  });

  test('falls back cleanly to placeholder when image fails to load and recovers on track switch', async () => {
    vi.mocked(CoverBridge.getUrl).mockImplementation((id) =>
      id === 'track-missing' ? '/non-existent-cover.jpg' : VALID_IMAGE_URL,
    );

    const screen = await render(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('track-missing')} />
        </div>
      </I18nProvider>,
    );

    // Failed image should be removed so only the placeholder icon remains.
    await expect.poll(() => screen.container.querySelector('img')).toBeNull();

    // Switching to a track with a valid cover should mount and reveal the image.
    await screen.rerender(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('track-valid')} />
        </div>
      </I18nProvider>,
    );

    const img = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(img).toBeVisible();
    await expect.element(img).toHaveAttribute('aria-hidden', 'false');

    // Returning to the same previously failed URL after another track loaded must
    // mount a fresh <img> to retry rather than staying stuck on the old failedSrc.
    let sawRetryImg = false;
    const observer = new MutationObserver(() => {
      if (
        screen.container.querySelector('img[src="/non-existent-cover.jpg"]') !==
        null
      ) {
        sawRetryImg = true;
      }
    });
    observer.observe(screen.container, { childList: true, subtree: true });

    await screen.rerender(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('track-missing')} />
        </div>
      </I18nProvider>,
    );

    await expect.poll(() => sawRetryImg).toBe(true);
    observer.disconnect();
    await expect.poll(() => screen.container.querySelector('img')).toBeNull();
  });

  test('keeps the previous cover visible when switching tracks without flashing the note placeholder', async () => {
    vi.mocked(CoverBridge.getUrl).mockImplementation((id) => {
      if (id === 'track-1') {
        return VALID_IMAGE_URL;
      }
      if (id === 'track-2') {
        return VALID_IMAGE_URL_2;
      }
      return '/non-existent-cover.jpg';
    });

    const screen = await render(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('track-1')} resolution="small" />
        </div>
      </I18nProvider>,
    );

    const firstImg = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(firstImg).toBeVisible();
    const firstImgElement = screen.container.querySelector('img');
    expect(firstImgElement).not.toBeNull();

    // Observe the DOM at the exact moment the incoming image is inserted:
    // the outgoing <img> must remain the same connected, opaque DOM node (no
    // remount and no flash back to the placeholder note while track 2 loads).
    let keptOriginalNodeOpaqueDuringLoad = false;
    const observer = new MutationObserver(() => {
      const incoming = screen.container.querySelector(
        `img[src="${VALID_IMAGE_URL_2}"]`,
      );
      if (
        incoming !== null &&
        firstImgElement?.isConnected &&
        getComputedStyle(firstImgElement).opacity === '1'
      ) {
        keptOriginalNodeOpaqueDuringLoad = true;
      }
    });
    observer.observe(screen.container, { childList: true, subtree: true });

    await screen.rerender(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('track-2')} resolution="small" />
        </div>
      </I18nProvider>,
    );

    const secondImg = screen.getByRole('img', { name: 'Album cover' });
    await expect.element(secondImg).toHaveAttribute('src', VALID_IMAGE_URL_2);
    await expect.element(secondImg).toBeVisible();
    observer.disconnect();
    expect(keptOriginalNodeOpaqueDuringLoad).toBe(true);
    expect(firstImgElement?.isConnected).toBe(false);

    // Switching to a track with no cover drops back cleanly to the note placeholder.
    await screen.rerender(
      <I18nProvider i18n={i18n}>
        <div style={{ width: 128, height: 128 }}>
          <Cover track={makeTrack('track-no-art')} resolution="small" />
        </div>
      </I18nProvider>,
    );

    await expect.poll(() => screen.container.querySelector('img')).toBeNull();
  });
});

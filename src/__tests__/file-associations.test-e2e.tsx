import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser';

import type { Track } from '../generated/typings';
import { beforeEachSetup } from './e2e-helpers';

const INITIAL_QUEUE: Track[] = [
  {
    id: 'ext-1',
    title: 'Opened From OS',
    artists: ['External Artist'],
    album: 'Single',
    duration: 210,
    album_artist: 'External Artist',
    album_artist_sort: 'External Artist',
    year: 2025,
    disk_no: 1,
    disk_of: 1,
    track_no: 1,
    track_of: 1,
    genres: ['blues'],
    path: '/whiskey-blues.mp3',
    is_compilation: false,
  },
];

beforeEachSetup({ initialQueue: INITIAL_QUEUE });

test('Startup initial queue from file associations loads the queue with file_associations origin', async () => {
  await expect
    .element(page.getByRole('banner').getByText('Opened From OS'))
    .toBeVisible();
  await expect
    .element(page.getByRole('banner').getByText('External Artist'))
    .toBeVisible();

  const { default: player } = await import('../lib/player');
  expect(player.getQueueOrigin()).toEqual({ type: 'file_associations' });
  expect(player.getQueue().map((t) => t.id)).toEqual(['ext-1']);
});

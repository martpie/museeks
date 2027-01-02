import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser';

import type { Track } from '../generated/typings';
import { beforeEachSetup, getMainNavigation } from './e2e-helpers';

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
  // The initial queue track is loaded and visible in the player banner
  await expect
    .element(page.getByRole('banner').getByText('Opened From OS'))
    .toBeVisible();
  await expect
    .element(page.getByRole('banner').getByText('External Artist'))
    .toBeVisible();

  // Navigate to Settings so we can detect unwanted navigation later
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeInTheDocument();

  // "Jump to playing track" (Ctrl+T) should do nothing for file_associations
  // origin. If the origin were incorrectly 'library', this would navigate away.
  await userEvent.keyboard('{Control>}t{/Control}');
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeInTheDocument();
});

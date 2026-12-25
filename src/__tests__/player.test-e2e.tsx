import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser';

import {
  beforeEachSetup,
  getMainNavigation,
  getTrackByName,
  setupScannedLibrary,
} from './e2e-helpers';

beforeEachSetup();

test('Double click on a track should play it and display its metadata', async () => {
  // By default, the player is paused
  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .toBeInTheDocument();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .not.toBeInTheDocument();

  await setupScannedLibrary();

  // Double-clicking on a track should start the player
  await getTrackByName(/Whiskey Blues/).dblClick();

  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .not.toBeInTheDocument();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  // Check the track info is there
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .toBeVisible();
  await expect
    .element(page.getByRole('banner'))
    .toMatchTextContent('Captain_Sleepy — Another Album');

  // Click on another one
  await getTrackByName(/Romantic Blues/).dblClick();
  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .not.toBeInTheDocument();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  // Check the new track info is there
  await expect
    .element(page.getByRole('banner').getByText('Romantic Blues'))
    .toBeVisible();
  await expect
    .element(page.getByRole('banner'))
    .toMatchTextContent('Jean-Paul-V — Pixabay');

  // Pause
  await page.getByRole('button', { name: 'Pause' }).click();
  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .toBeInTheDocument();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .not.toBeInTheDocument();
});

test('Playback controls: next, previous, repeat modes, and shuffle', async () => {
  await setupScannedLibrary();

  const banner = page.getByRole('banner');
  const nextButton = page.getByRole('button', { name: 'Next' });
  const prevButton = page.getByRole('button', { name: 'Previous' });

  // Start at the first track
  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  // Next advances through the queue, Previous steps back
  await nextButton.click();
  await expect.element(banner.getByText('Majestic Blues')).toBeVisible();

  await prevButton.click();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  // Advance to the end of the queue; with Repeat None, Next stops playback
  await nextButton.click();
  await nextButton.click();
  await expect.element(banner.getByText('Romantic Blues')).toBeVisible();

  await nextButton.click();
  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .toBeInTheDocument();
  await expect
    .element(banner.getByText('Romantic Blues'))
    .not.toBeInTheDocument();

  // Repeat cycling: None -> All -> One -> None
  await getTrackByName(/Romantic Blues/).dblClick();
  const repeatButton = page.getByRole('button', { name: 'Repeat' });
  await expect.element(repeatButton).toHaveAttribute('aria-pressed', 'false');

  // Repeat All wraps around to the first track on Next
  await repeatButton.click();
  await expect.element(repeatButton).toHaveAttribute('aria-pressed', 'true');
  await nextButton.click();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  // Repeat One & back to None
  await repeatButton.click();
  await expect.element(repeatButton).toHaveAttribute('aria-pressed', 'mixed');
  await repeatButton.click();
  await expect.element(repeatButton).toHaveAttribute('aria-pressed', 'false');

  // Toggling shuffle keeps the current track playing without resetting it
  const shuffleButton = page.getByRole('button', { name: 'Shuffle' });
  await expect.element(shuffleButton).toHaveAttribute('aria-pressed', 'false');
  await shuffleButton.click();
  await expect.element(shuffleButton).toHaveAttribute('aria-pressed', 'true');
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  await shuffleButton.click();
  await expect.element(shuffleButton).toHaveAttribute('aria-pressed', 'false');
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();
});

test('Space toggles playback globally, but not while typing in text inputs', async () => {
  await setupScannedLibrary();

  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  // Space outside inputs toggles pause and resume
  await userEvent.keyboard(' ');
  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .toBeInTheDocument();

  await userEvent.keyboard(' ');
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  // Typing spaces in the search box should NOT pause playback
  const search = page.getByRole('textbox', { name: 'Search library' });
  await search.click();
  await userEvent.keyboard('Whiskey Blues');
  await expect.element(search).toHaveValue('Whiskey Blues');
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  // Typing spaces in a playlist rename input should NOT pause playback
  await getMainNavigation().getByRole('link', { name: 'Playlists' }).click();
  await page.getByRole('button', { name: 'create one now' }).click();
  await page
    .getByRole('navigation', { name: 'Playlists' })
    .getByRole('link', { name: 'New playlist' })
    .dblClick();

  const renameInput = page.getByRole('textbox', { name: 'Rename' });
  await renameInput.clear();
  await userEvent.keyboard('My Mix[Enter]');

  await expect
    .element(
      page
        .getByRole('navigation', { name: 'Playlists' })
        .getByRole('link', { name: 'My Mix' }),
    )
    .toBeInTheDocument();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();
});

test('Queue popover: remove track, jump to upcoming track, and clear queue', async () => {
  await setupScannedLibrary();

  const banner = page.getByRole('banner');
  await getTrackByName(/Whiskey Blues/).dblClick();

  // Open queue popover — should show the 2 upcoming tracks
  await page.getByRole('button', { name: 'Queue' }).click();
  const queueDialog = page.getByRole('dialog');
  const majesticItem = queueDialog.getByRole('button', {
    name: /Majestic Blues/,
  });
  const romanticItem = queueDialog.getByRole('button', {
    name: /Romantic Blues/,
  });

  await expect.element(majesticItem).toBeVisible();
  await expect.element(romanticItem).toBeVisible();

  // Hover and remove Majestic Blues from the queue
  await majesticItem.hover();
  await majesticItem.getByRole('button', { name: '×' }).click();
  await expect.element(majesticItem).not.toBeInTheDocument();
  await expect.element(romanticItem).toBeVisible();

  // Double-click Romantic Blues to jump straight to it (leaving queue empty)
  await romanticItem.dblClick();
  await expect.element(banner.getByText('Romantic Blues')).toBeVisible();
  await expect.element(queueDialog.getByText('Queue is empty')).toBeVisible();

  // Restart from the first track and clear the queue
  await page.getByRole('button', { name: 'Queue' }).click();
  await getTrackByName(/Whiskey Blues/).dblClick();
  await page.getByRole('button', { name: 'Queue' }).click();
  await expect.element(majesticItem).toBeVisible();
  await queueDialog.getByRole('button', { name: 'clear queue' }).click();
  await expect.element(queueDialog.getByText('Queue is empty')).toBeVisible();
  // Currently playing track keeps playing after clearing upcoming queue
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();
});

test('Jump to playing track navigates back to the queue origin (library, playlist, artist)', async () => {
  // Enable the non-macOS Ctrl+T keyboard shortcut handled by IPCNavigationEvents
  window.__MUSEEKS_PLATFORM = 'linux';
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  await DatabaseBridge.createPlaylist('Road Trip', ['1']);

  // 1. Origin: Library
  await getTrackByName(/Whiskey Blues/).dblClick();
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await userEvent.keyboard('{Control>}t{/Control}');
  await expect
    .element(getTrackByName(/Whiskey Blues/))
    .toHaveAttribute('aria-selected', 'true');

  // 2. Origin: Playlist
  await getMainNavigation().getByRole('link', { name: 'Playlists' }).click();
  await getTrackByName(/Majestic Blues/).dblClick();
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await userEvent.keyboard('{Control>}t{/Control}');
  await expect
    .element(getTrackByName(/Majestic Blues/))
    .toHaveAttribute('aria-selected', 'true');
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();

  // 3. Origin: Artist (and clicking artist link in playing bar banner)
  await page
    .getByRole('banner')
    .getByRole('link', { name: 'Desicomix07' })
    .click();
  await getTrackByName(/Majestic Blues/).dblClick();
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await userEvent.keyboard('{Control>}t{/Control}');
  await expect
    .element(
      page
        .getByRole('navigation', { name: 'Artists' })
        .getByRole('link', { name: 'Desicomix07' }),
    )
    .toHaveAttribute('data-status', 'active');
  await expect.element(getTrackByName(/Majestic Blues/)).toBeInTheDocument();
});

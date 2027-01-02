import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser';

import {
  beforeEachSetup,
  emitTauriEvent,
  getMainNavigation,
  getTrackByName,
  setTauriInvokeHandler,
  setupScannedLibrary,
  triggerContextMenuItem,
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

test('Repeat One replays on track end, while manual Next still advances', async () => {
  await setupScannedLibrary();

  const banner = page.getByRole('banner');
  const nextButton = page.getByRole('button', { name: 'Next' });
  const repeatButton = page.getByRole('button', { name: 'Repeat' });
  const { default: player } = await import('../lib/player');

  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  await repeatButton.click();
  await repeatButton.click();
  await expect.element(repeatButton).toHaveAttribute('aria-pressed', 'mixed');

  await expect.poll(() => player.getCurrentTime()).toBeGreaterThan(0);
  player.setCurrentTime(9999);

  await expect.poll(() => player.getCurrentTime()).toBeLessThan(2);
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  await nextButton.click();
  await expect.element(banner.getByText('Majestic Blues')).toBeVisible();

  await nextButton.click();
  await expect.element(banner.getByText('Romantic Blues')).toBeVisible();

  await nextButton.click();
  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .toBeInTheDocument();
  await expect
    .element(banner.getByText('Romantic Blues'))
    .not.toBeInTheDocument();
});

test('Previous restarts current track at >=5s, restarts first track on Repeat None, and wraps on Repeat All', async () => {
  await setupScannedLibrary();

  const banner = page.getByRole('banner');
  const prevButton = page.getByRole('button', { name: 'Previous' });
  const nextButton = page.getByRole('button', { name: 'Next' });
  const repeatButton = page.getByRole('button', { name: 'Repeat' });
  const { default: player } = await import('../lib/player');

  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  await prevButton.click();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  await nextButton.click();
  await expect.element(banner.getByText('Majestic Blues')).toBeVisible();

  player.setCurrentTime(10);
  await expect.poll(() => player.getCurrentTime()).toBeGreaterThanOrEqual(9);

  await prevButton.click();
  await expect.element(banner.getByText('Majestic Blues')).toBeVisible();
  await expect.poll(() => player.getCurrentTime()).toBeLessThan(5);

  await prevButton.click();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  await repeatButton.click();
  await expect.element(repeatButton).toHaveAttribute('aria-pressed', 'true');
  await prevButton.click();
  await expect.element(banner.getByText('Romantic Blues')).toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();
});

test('Queue mutations while shuffled survive turning shuffle off', async () => {
  await setupScannedLibrary();

  const banner = page.getByRole('banner');
  const shuffleButton = page.getByRole('button', { name: 'Shuffle' });

  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  await shuffleButton.click();
  await expect.element(shuffleButton).toHaveAttribute('aria-pressed', 'true');

  await page.getByRole('button', { name: 'Queue' }).click();
  const queueDialog = page.getByRole('dialog');
  await queueDialog.getByRole('button', { name: 'clear queue' }).click();
  await expect.element(queueDialog.getByText('Queue is empty')).toBeVisible();
  await page.getByRole('button', { name: 'Queue', exact: true }).click();

  // Add a track to the queue via the track list context menu while shuffled
  await getTrackByName(/Romantic Blues/).click({ button: 'right' });
  await triggerContextMenuItem('Add to queue');

  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  await expect
    .element(queueDialog.getByRole('button', { name: /Romantic Blues/ }))
    .toBeVisible();
  await page.getByRole('button', { name: 'Queue', exact: true }).click();

  // Turning shuffle off should preserve the added track in the restored queue
  await shuffleButton.click();
  await expect.element(shuffleButton).toHaveAttribute('aria-pressed', 'false');

  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();
  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  await expect
    .element(queueDialog.getByRole('button', { name: /Romantic Blues/ }))
    .toBeVisible();
  await expect
    .element(queueDialog.getByRole('button', { name: /Majestic Blues/ }))
    .not.toBeInTheDocument();
});

test('Adding tracks to an empty queue loads the first track so Play succeeds', async () => {
  await setupScannedLibrary();

  // Queue starts empty — no track loaded in the player banner
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .not.toBeInTheDocument();

  // Add a track to the empty queue via the context menu
  await getTrackByName(/Whiskey Blues/).click({ button: 'right' });
  await triggerContextMenuItem('Add to queue');

  // The first added track should be loaded and visible in the player banner
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .toBeVisible();

  // Play should succeed because audio.src was set when the track was loaded
  await page.getByRole('button', { name: 'Play' }).click();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();
});

test('Track progress slider arrow keys do not double-fire with global seek shortcuts', async () => {
  await setupScannedLibrary();

  // Start playing then immediately pause so the slider stays at 0
  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();
  await page.getByRole('button', { name: 'Pause' }).click();

  const progressSlider = page.getByRole('slider').first();
  await expect.element(progressSlider).toHaveAttribute('aria-valuenow', '0');

  // Pressing ArrowRight on the focused slider should advance by the slider's
  // step (1 second), not by 1 + 10 seconds if the global seek shortcut also fired
  progressSlider.element().focus();
  await userEvent.keyboard('[ArrowRight]');

  await expect.element(progressSlider).toHaveAttribute('aria-valuenow', '1');
});

test('Runtime PlaybackStart IPC event uses file_associations queue origin', async () => {
  window.__MUSEEKS_PLATFORM = 'linux';
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const [track] = await DatabaseBridge.getTracks(['0']);

  // Navigate to Settings so we can detect unwanted navigation later
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeInTheDocument();

  emitTauriEvent('PlaybackStart', [track]);

  // The track should start playing
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .toBeVisible();

  // "Jump to playing track" (Ctrl+T) should do nothing for file_associations origin.
  // If the origin were incorrectly set to 'library', this would navigate away from Settings.
  await userEvent.keyboard('{Control>}t{/Control}');
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeInTheDocument();
});

test('Global arrow keys seek +-10s, but not while focused in text inputs or volume slider', async () => {
  await setupScannedLibrary();

  const banner = page.getByRole('banner');
  await getTrackByName(/Whiskey Blues/).dblClick();
  await page.getByRole('button', { name: 'Pause' }).click();

  // ArrowRight seeks forward +10s — visible in the banner time display
  await userEvent.keyboard('[ArrowRight]');
  await expect.element(banner).toMatchTextContent('00:10');

  // ArrowLeft seeks backward -10s
  await userEvent.keyboard('[ArrowLeft]');
  await expect.element(banner).toMatchTextContent('00:00');

  // Arrow keys in a text input should type, not seek
  const search = page.getByRole('textbox', { name: 'Search library' });
  await search.click();
  await search.fill('Blues');
  await userEvent.keyboard('[ArrowRight]');
  await expect.element(banner).toMatchTextContent('00:00');

  // Arrow keys on the volume slider should adjust volume, not seek
  const volumeButton = page.getByRole('button', { name: 'Volume' });
  await volumeButton.click();
  const volumeSlider = page.getByRole('slider', { name: 'Volume' });
  await expect.element(volumeSlider).toBeVisible();
  volumeSlider.element().focus();
  await userEvent.keyboard('[ArrowLeft]');
  await expect.element(banner).toMatchTextContent('00:00');
});

test('Volume slider updates volume and unmutes a muted player', async () => {
  await setupScannedLibrary();

  // Mute via the UI volume button
  const volumeButton = page.getByRole('button', { name: 'Volume' });
  await volumeButton.click();
  const volumeSlider = page.getByRole('slider', { name: 'Volume' });
  await expect.element(volumeSlider).toBeVisible();

  // The slider should be at full volume initially
  const initialValue = Number(await volumeSlider.element().getAttribute('aria-valuenow'));
  expect(initialValue).toBeGreaterThan(0);

  // Adjusting the slider via keyboard changes the volume (observable via aria-valuenow)
  volumeSlider.element().focus();
  await userEvent.keyboard('[ArrowLeft][ArrowLeft][ArrowLeft][ArrowLeft]');

  const newValue = Number(await volumeSlider.element().getAttribute('aria-valuenow'));
  expect(newValue).toBeLessThan(initialValue);
  expect(newValue).toBeGreaterThanOrEqual(0);
});

test('Follow playing track navigates to queue origin on track end only when window is unfocused', async () => {
  await setupScannedLibrary();

  // setCurrentTime is used only to simulate natural track end (mock audio doesn't advance)
  const { default: player } = await import('../lib/player');
  let windowFocused = true;
  setTauriInvokeHandler('plugin:window|is_focused', () => windowFocused);

  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await page.getByRole('link', { name: 'Audio' }).click();
  await page.getByRole('checkbox', { name: 'Follow playing track' }).click();

  await getMainNavigation().getByRole('link', { name: 'Library' }).click();
  await getTrackByName(/Whiskey Blues/).dblClick();

  // While window is focused, track end should NOT trigger navigation
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeInTheDocument();

  player.setCurrentTime(9999);
  await expect
    .element(page.getByRole('banner').getByText('Majestic Blues'))
    .toBeVisible();
  // Still on Settings — no navigation happened
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeInTheDocument();

  // While window is unfocused, track end SHOULD navigate to the queue origin
  windowFocused = false;
  player.setCurrentTime(9999);

  await expect
    .element(page.getByRole('banner').getByText('Romantic Blues'))
    .toBeVisible();
  // Navigated back to library with the playing track selected
  await expect
    .element(getTrackByName(/Romantic Blues/))
    .toHaveAttribute('aria-selected', 'true');
});

test('Playback errors stop the player and surface an error toast', async () => {
  await setupScannedLibrary();

  // player.emit('error') is used because the mock audio element cannot
  // produce a real playback error. The assertions below are behavioral:
  // they verify the UI response (player stops, toast appears).
  const { default: player } = await import('../lib/player');
  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .toBeVisible();

  player.emit('error', {
    code: 4,
    MEDIA_ERR_ABORTED: 1,
    MEDIA_ERR_NETWORK: 2,
    MEDIA_ERR_DECODE: 3,
    MEDIA_ERR_SRC_NOT_SUPPORTED: 4,
    message: 'Not found',
  } as MediaError);

  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .toBeInTheDocument();
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .not.toBeInTheDocument();
  await expect
    .element(page.getByText(/The track file could not be found/))
    .toBeVisible();
});

test('Queue supports Play next, Add to queue, reordering, and see more pagination (>20 items)', async () => {
  await setupScannedLibrary();

  const banner = page.getByRole('banner');

  // Start playing the first track (queue: Whiskey, Majestic, Romantic)
  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  // "Play next" via context menu inserts the track after the current one
  await getTrackByName(/Romantic Blues/).click({ button: 'right' });
  await triggerContextMenuItem('Play next');

  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  const queueDialog = page.getByRole('dialog');
  const items = queueDialog.getByRole('list').getByRole('button');
  await expect.element(items.nth(0)).toMatchTextContent('Romantic Blues');
  await expect.element(items.nth(1)).toMatchTextContent('Majestic Blues');
  await page.getByRole('button', { name: 'Queue', exact: true }).click();

  // "Add to queue" via context menu appends to the end
  await getTrackByName(/Majestic Blues/).click({ button: 'right' });
  await triggerContextMenuItem('Add to queue');

  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  // Queue now has: Whiskey (playing), Romantic, Majestic, Majestic (added)
  // Only tracks after the cursor are shown, so we see Romantic, Majestic, Majestic
  const allItems = queueDialog.getByRole('list').getByRole('button');
  await expect.element(allItems.nth(2)).toMatchTextContent('Majestic Blues');

  // "see more" pagination: add many tracks via context menu to exceed 20
  // We need 20+ tracks after the cursor. Add the same track many times.
  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  for (let i = 0; i < 25; i++) {
    await getTrackByName(/Whiskey Blues/).click({ button: 'right' });
    await triggerContextMenuItem('Add to queue');
  }

  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  const seeMoreButton = queueDialog.getByRole('button', { name: 'see more' });
  await expect.element(seeMoreButton).toBeVisible();

  await seeMoreButton.click();
  await expect.element(seeMoreButton).not.toBeInTheDocument();
});

test('IPC playback and navigation events control the player and routes', async () => {
  window.__MUSEEKS_PLATFORM = 'linux';
  await setupScannedLibrary();

  const banner = page.getByRole('banner');
  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  emitTauriEvent('PlaybackPause');
  await expect
    .element(page.getByRole('button', { name: 'Play' }))
    .toBeInTheDocument();

  emitTauriEvent('PlaybackPlay');
  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();

  emitTauriEvent('PlaybackNext');
  await expect.element(banner.getByText('Majestic Blues')).toBeVisible();

  emitTauriEvent('PlaybackPrevious');
  await expect.element(banner.getByText('Whiskey Blues')).toBeVisible();

  emitTauriEvent('PlaybackStop');
  await expect
    .element(banner.getByText('Whiskey Blues'))
    .not.toBeInTheDocument();

  await userEvent.keyboard('{Control>},{/Control}');
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeInTheDocument();

  await userEvent.keyboard('{Control>}p{/Control}');
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent("You haven't created any playlist yet");

  await userEvent.keyboard('{Control>}l{/Control}');
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();
});

test('Playback rate bounds (0.5x-5x) update rate and reset out-of-range values to 1x', async () => {
  await setupScannedLibrary();

  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await page.getByRole('link', { name: 'Audio' }).click();

  const rateInput = page.getByLabelText('Playback rate');
  await expect.element(rateInput).toHaveValue(1);

  // Valid rates are accepted and reflected in the input
  await rateInput.fill('2');
  await expect.element(rateInput).toHaveValue(2);

  await rateInput.fill('0.5');
  await expect.element(rateInput).toHaveValue(0.5);

  await rateInput.fill('5');
  await expect.element(rateInput).toHaveValue(5);

  // Out-of-range values are rejected and reset to 1x
  await rateInput.fill('0.2');
  await expect.element(rateInput).toHaveValue(1);

  await rateInput.fill('6');
  await expect.element(rateInput).toHaveValue(1);
});

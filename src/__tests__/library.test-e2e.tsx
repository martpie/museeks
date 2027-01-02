import { expect, test, vi } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser';

import {
  beforeEachSetup,
  getLastContextMenuItems,
  getMainNavigation,
  getSortButton,
  getTrackAt,
  getTrackByName,
  setTauriInvokeHandler,
  setupScannedLibrary,
  triggerContextMenuItem,
} from './e2e-helpers';

beforeEachSetup();

test('The library tab should display all tracks', async () => {
  await setupScannedLibrary();

  // Ensure we have the 3 test-tracks, but no more
  await expect.element(getTrackAt(0)).toBeInTheDocument();
  await expect.element(getTrackAt(1)).toBeInTheDocument();
  await expect.element(getTrackAt(2)).toBeInTheDocument();
  await expect.element(getTrackAt(3)).not.toBeInTheDocument();

  await expect.element(getTrackAt(0)).toHaveAttribute('aria-selected', 'false');
  await expect.element(getTrackAt(1)).toHaveAttribute('aria-selected', 'false');
  await expect.element(getTrackAt(2)).toHaveAttribute('aria-selected', 'false');
});

test('Tracks should selectable via click + modifiers', async () => {
  await setupScannedLibrary();

  const firstTrack = getTrackAt(0);
  const secondTrack = getTrackAt(1);
  const thirdTrack = getTrackAt(2);

  // Click on a track should select it
  await secondTrack.click();
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'false');

  await thirdTrack.click();
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');

  // Cmd/Ctrl + click on a selected track should deselect it
  await userEvent.click(firstTrack, {
    modifiers: ['ControlOrMeta'],
    button: 'left',
  });
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');

  // Clicking a single track should select this one and deselect all others
  await firstTrack.click();
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'false');

  // Clicking on a track with Shift should select all tracks in between
  await thirdTrack.click({ modifiers: ['Shift'] });
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');
});

test('Tracks should be selectable via keyboard only (after a single selection)', async () => {
  await setupScannedLibrary();

  const firstTrack = getTrackAt(0);
  const secondTrack = getTrackAt(1);
  const thirdTrack = getTrackAt(2);

  await expect.element(firstTrack).toMatchTextContent('Whiskey Blues');
  await expect.element(secondTrack).toMatchTextContent('Majestic Blues');
  await expect.element(thirdTrack).toMatchTextContent('Romantic Blues');

  await firstTrack.click();
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'false');

  // Cmd+A should select all tracks
  // await userEvent.keyboard('{ControlOrMeta>}A{/ControlOrMeta}'); // not working, select the text instead :(
  // await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  // await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  // await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');

  // Use single arrow-up/down to select the previous/next track
  await userEvent.keyboard('[ArrowDown]');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');

  await userEvent.keyboard('[ArrowUp]');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'false');

  await userEvent.keyboard('[ArrowDown],[ArrowDown]');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');

  // Use Shift+ArrowUp/Down to select multiple tracks
  await userEvent.keyboard('{Shift>}{ArrowUp}{/Shift}');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');

  await userEvent.keyboard('{Shift>}{ArrowUp}{/Shift}');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');

  // Shift+Arrow should go both ways
  await secondTrack.click();
  await userEvent.keyboard('{Shift>}{ArrowUp}{/Shift}');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'false');

  await userEvent.keyboard('{Shift>}{ArrowDown}{/Shift}');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');
});

test('Search should filter tracks in the library', async () => {
  await setupScannedLibrary();

  const search = page.getByRole('textbox', { name: 'Search library' });
  const searchClear = page.getByRole('button', { name: 'Clear search' });

  // Searching by a common word should display all tracks
  await search.fill('Blues');
  await expect.element(getTrackAt(0)).toBeInTheDocument();
  await expect.element(getTrackAt(1)).toBeInTheDocument();
  await expect.element(getTrackAt(2)).toBeInTheDocument();

  // Searching by a specific word should display only the matching tracks,
  // regardless of accents and cases
  await search.fill('pixAbày');
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();
  await expect.element(getTrackByName(/Majestic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();

  await search.fill('hisk');
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();
  await expect
    .element(getTrackByName(/Majestic Blues/))
    .not.toBeInTheDocument();
  await expect
    .element(getTrackByName(/Romantic Blues/))
    .not.toBeInTheDocument();

  // Searching by an unknown word should display no tracks and a warning
  await search.fill('Something that does not exist');
  await expect.element(getTrackAt(0)).not.toBeInTheDocument();
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent('Your search returned no results');

  // Clicking the search clear button should clear the search
  await searchClear.click();
  await expect.element(getTrackAt(0)).toBeInTheDocument();
  await expect.element(getTrackAt(1)).toBeInTheDocument();
  await expect.element(getTrackAt(2)).toBeInTheDocument();
});

test('Column headers should sort tracks in the library', async () => {
  await setupScannedLibrary();

  const firstTrack = getTrackAt(0);
  const secondTrack = getTrackAt(1);
  const thirdTrack = getTrackAt(2);

  const track0content =
    'Whiskey Blues05:00Captain_SleepyAnother Albumrock, blues';
  const track1content = 'Majestic Blues05:00Desicomix07Pixabayblues';
  const track2content = 'Romantic Blues05:00Jean-Paul-VPixabayblues';

  // By default, we sort by artist, album year, album name, track number, disk number
  await expect.element(firstTrack).toHaveTextContent(track0content);
  await expect.element(secondTrack).toHaveTextContent(track1content);
  await expect.element(thirdTrack).toHaveTextContent(track2content);

  // Clicking on the title header should change the sorting to Descending by Artist name
  await getSortButton('Artist').click();
  await expect.element(firstTrack).toHaveTextContent(track2content);
  await expect.element(secondTrack).toHaveTextContent(track1content);
  await expect.element(thirdTrack).toHaveTextContent(track0content);

  // Clicking again should change the sorting back to Ascending by Artist name
  await getSortButton('Artist').click();
  await expect.element(firstTrack).toHaveTextContent(track0content);
  await expect.element(secondTrack).toHaveTextContent(track1content);
  await expect.element(thirdTrack).toHaveTextContent(track2content);

  // Let's sort by title as well
  await getSortButton('Title').click();
  await expect.element(firstTrack).toHaveTextContent(track1content);
  await expect.element(secondTrack).toHaveTextContent(track2content);
  await expect.element(thirdTrack).toHaveTextContent(track0content);
});

test('Fresh install does not show outdated metadata notice in Library settings', async () => {
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();

  await expect
    .element(page.getByText(/Library refresh recommended/))
    .not.toBeInTheDocument();
});

test('Outdated scan version shows reasons in Library settings and supports dismissing startup reminders', async () => {
  const { default: LibraryAPI } = await import('../api/LibraryAPI');
  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const { default: ConfigBridge } = await import('../lib/bridge-config');
  const { default: queryClient } = await import('../lib/query-client');

  const statusSpy = vi
    .spyOn(DatabaseBridge, 'getScanStatus')
    .mockResolvedValue({
      version: 0,
      current_version: 1,
      pending_changes: ['04_add_album_artist_sort_column'],
    });
  await ConfigBridge.set('library_folders', ['/music']);
  const configSetSpy = vi.spyOn(ConfigBridge, 'set');
  const confirmRefreshSpy = vi
    .spyOn(LibraryAPI, 'confirmAndRefresh')
    .mockImplementation(async () => {
      statusSpy.mockResolvedValue({
        version: 1,
        current_version: 1,
        pending_changes: [],
      });
      return true;
    });

  try {
    await queryClient.invalidateQueries({ queryKey: ['config'] });
    await queryClient.invalidateQueries({ queryKey: ['scan_status'] });
    await getMainNavigation().getByRole('link', { name: 'Settings' }).click();

    await expect
      .element(
        page.getByText(
          /Library refresh recommended to pick up newer metadata \(better artist sorting\)/,
        ),
      )
      .toBeInTheDocument();

    const dismissButton = page.getByRole('button', {
      name: "Don't remind me on startup",
    });
    await expect.element(dismissButton).toBeInTheDocument();
    await dismissButton.click();

    expect(configSetSpy).toHaveBeenCalledWith('dismissed_scan_version', 1);

    // Button flips to allow re-enabling startup reminders
    const remindButton = page.getByRole('button', {
      name: 'Remind me on startup',
    });
    await expect.element(remindButton).toBeInTheDocument();
    await remindButton.click();

    expect(configSetSpy).toHaveBeenCalledWith('dismissed_scan_version', 0);
    await expect.element(dismissButton).toBeInTheDocument();
    // Status notice itself remains visible in Settings -> Library until refreshed
    await expect
      .element(page.getByText(/Library refresh recommended/))
      .toBeInTheDocument();

    // Clicking Refresh invalidates scanStatusQuery via useInvalidate and clears the notice
    await page.getByRole('button', { name: 'Refresh', exact: true }).click();
    expect(confirmRefreshSpy).toHaveBeenCalledTimes(1);
    await expect
      .element(page.getByText(/Library refresh recommended/))
      .not.toBeInTheDocument();
  } finally {
    await ConfigBridge.set('library_folders', []);
    vi.restoreAllMocks();
  }
});

test('Column headers sort by Duration, Album, Genre, and Artist with compilation grouping', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const { default: queryClient } = await import('../lib/query-client');
  const baseTracks = await DatabaseBridge.getAllTracks();
  const customTracks = [
    {
      ...baseTracks[0],
      id: 'c1',
      title: 'Zeta Song',
      album: 'Bravo Album',
      album_artist: 'The Beatles',
      album_artist_sort: 'Beatles',
      artists: ['The Beatles'],
      genres: ['rock'],
      duration: 240,
      track_no: 1,
      is_compilation: false,
    },
    {
      ...baseTracks[1],
      id: 'c2',
      title: 'Alpha Song',
      album: 'Soundtrack',
      album_artist: 'Various Artists',
      album_artist_sort: 'Various Artists',
      artists: ['Smash Mouth'],
      genres: ['ambient'],
      duration: 120,
      track_no: 2,
      is_compilation: true,
    },
    {
      ...baseTracks[2],
      id: 'c3',
      title: 'Middle Song',
      album: 'Soundtrack',
      album_artist: 'Various Artists',
      album_artist_sort: 'Various Artists',
      artists: ['Air'],
      genres: ['jazz'],
      duration: 360,
      track_no: 1,
      is_compilation: true,
    },
  ];

  const allTracksSpy = vi
    .spyOn(DatabaseBridge, 'getAllTracks')
    .mockResolvedValue(customTracks);

  try {
    await queryClient.invalidateQueries({ queryKey: ['all_tracks'] });

    await expect.element(getTrackAt(0)).toMatchTextContent('Zeta Song');
    await expect.element(getTrackAt(1)).toMatchTextContent('Middle Song');
    await expect.element(getTrackAt(2)).toMatchTextContent('Alpha Song');

    await getSortButton('Duration').click();
    await expect.element(getTrackAt(0)).toMatchTextContent('Alpha Song');
    await expect.element(getTrackAt(1)).toMatchTextContent('Zeta Song');
    await expect.element(getTrackAt(2)).toMatchTextContent('Middle Song');

    await getSortButton('Duration').click();
    await expect.element(getTrackAt(0)).toMatchTextContent('Middle Song');
    await expect.element(getTrackAt(2)).toMatchTextContent('Alpha Song');

    await getSortButton('Album').click();
    await expect.element(getTrackAt(0)).toMatchTextContent('Zeta Song');
    await expect.element(getTrackAt(1)).toMatchTextContent('Middle Song');
    await expect.element(getTrackAt(2)).toMatchTextContent('Alpha Song');

    await getSortButton('Genre').click();
    await expect.element(getTrackAt(0)).toMatchTextContent('Alpha Song');
    await expect.element(getTrackAt(1)).toMatchTextContent('Middle Song');
    await expect.element(getTrackAt(2)).toMatchTextContent('Zeta Song');
  } finally {
    allTracksSpy.mockRestore();
  }
});

test('Search persists across Library, Artists, and Playlists views and Ctrl+F focuses search', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  await DatabaseBridge.createPlaylist('All Blues', ['0', '1', '2']);

  await userEvent.keyboard('{ControlOrMeta>}f{/ControlOrMeta}');
  const search = page.getByRole('textbox', { name: 'Search library' });
  expect(document.activeElement).toBe(search.element());

  await search.fill('Romantic');
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();

  await getMainNavigation().getByRole('link', { name: 'Playlists' }).click();
  await expect.element(search).toHaveValue('Romantic');
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();

  await getMainNavigation().getByRole('link', { name: 'Artists' }).click();
  await expect.element(search).toHaveValue('Romantic');
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent('Your search returned no results');

  await page.getByRole('button', { name: 'Clear search' }).click();
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();
});

test('Multi-select context menu supports queue, playlist, search, edit, and remove actions', async () => {
  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  await DatabaseBridge.createPlaylist('Road Trip', []);
  await setupScannedLibrary();

  // Select two tracks and open context menu — header shows selection count
  await getTrackAt(0).click();
  await getTrackAt(1).click({ modifiers: ['Shift'] });
  await getTrackAt(1).click({ button: 'right' });

  await expect.poll(() => getLastContextMenuItems().length).toBeGreaterThan(0);
  expect(
    getLastContextMenuItems().some((item) => item.text === '2 tracks selected'),
  ).toBe(true);

  // "Add to queue" — verify via the queue dialog UI
  await triggerContextMenuItem('Add to queue');
  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  const queueDialog = page.getByRole('dialog');
  await expect
    .element(queueDialog.getByText('Whiskey Blues'))
    .toBeVisible();
  await expect
    .element(queueDialog.getByText('Majestic Blues'))
    .toBeVisible();
  await page.getByRole('button', { name: 'Queue', exact: true }).click();

  // "Play next" — verify via the queue dialog UI
  await getTrackAt(2).click();
  await getTrackAt(2).click({ button: 'right' });
  await triggerContextMenuItem('Play next');
  await page.getByRole('button', { name: 'Queue', exact: true }).click();
  const queueItems = queueDialog.getByRole('list').getByRole('button');
  await expect.element(queueItems.nth(0)).toMatchTextContent('Romantic Blues');
  await page.getByRole('button', { name: 'Queue', exact: true }).click();

  // Add to existing playlist — verify by navigating to the playlist
  await getTrackAt(2).click();
  await getTrackAt(2).click({ button: 'right' });
  await triggerContextMenuItem('Road Trip');
  await getMainNavigation().getByRole('link', { name: 'Playlists' }).click();
  await page.getByRole('link', { name: 'Road Trip' }).click();
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  await getMainNavigation().getByRole('link', { name: 'Library' }).click();

  // "Create new playlist..." — verify a new playlist appears in the sidebar
  await getTrackAt(0).click();
  await getTrackAt(0).click({ button: 'right' });
  await triggerContextMenuItem('Create new playlist...');
  await getMainNavigation().getByRole('link', { name: 'Playlists' }).click();
  await expect
    .element(page.getByRole('link', { name: 'New playlist' }))
    .toBeVisible();
  await getMainNavigation().getByRole('link', { name: 'Library' }).click();

  // Search action — verify the search input is populated
  await getTrackAt(0).click();
  await getTrackAt(0).click({ button: 'right' });
  await triggerContextMenuItem('Search for "Jean-Paul-V"');
  await expect
    .element(page.getByRole('textbox', { name: 'Search library' }))
    .toHaveValue('Jean-Paul-V');
  await page.getByRole('button', { name: 'Clear search' }).click();

  // Remove from library — Cancel keeps the track, Remove deletes it
  await getTrackByName(/Romantic Blues/).click();
  await getTrackByName(/Romantic Blues/).click({ button: 'right' });

  setTauriInvokeHandler('plugin:dialog|message', () => 'Cancel');
  await triggerContextMenuItem('Remove from library');
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();

  await getTrackByName(/Romantic Blues/).click({ button: 'right' });
  setTauriInvokeHandler('plugin:dialog|message', () => 'Remove');
  await triggerContextMenuItem('Remove from library');
  await expect
    .element(getTrackByName(/Romantic Blues/))
    .not.toBeInTheDocument();

  // Edit track — verify navigation to the edit form
  await getTrackByName(/Whiskey Blues/).click();
  await getTrackByName(/Whiskey Blues/).click({ button: 'right' });
  await triggerContextMenuItem('Edit track');
  await expect.element(page.getByText('Edit "Whiskey Blues"')).toBeVisible();
});

test('Track detail form edits all metadata fields and Cancel discards changes', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const tracks = await DatabaseBridge.getAllTracks();

  // Cancel discards changes: edit a field, cancel, re-navigate — value unchanged
  window.location.hash = `#/tracks/${tracks[0].id}`;
  await expect.element(page.getByLabelText('Duration')).toBeDisabled();
  await expect.element(page.getByLabelText('Path')).toBeDisabled();

  const originalTitle = await page.getByLabelText('Title').inputValue();
  await page.getByLabelText('Title').fill('Unsaved Title');
  await page.getByRole('button', { name: 'Cancel' }).click();

  window.location.hash = '#/library';
  window.location.hash = `#/tracks/${tracks[0].id}`;
  await expect.element(page.getByLabelText('Title')).toHaveValue(originalTitle);

  // Save persists all fields: edit, save, re-navigate — values reflected
  window.location.hash = `#/tracks/${tracks[1].id}`;
  await page.getByLabelText('Title').fill('Edited Song');
  await page.getByLabelText('Album', { exact: true }).fill('Edited Album');
  await page.getByLabelText('Track Artists').fill('Artist One,Artist Two');
  await page.getByLabelText('Genre').fill('Jazz,Soul');
  await page.getByLabelText('Year').fill('2021');
  await page.getByLabelText('Track Nº').fill('3');
  await page.getByLabelText('Disk Nº').fill('2');
  await page.getByRole('checkbox', { name: 'Compilation' }).click();

  await page.getByRole('button', { name: 'Save' }).click();

  // Re-navigate to verify persistence (mock bridge is stateful)
  window.location.hash = '#/library';
  window.location.hash = `#/tracks/${tracks[1].id}`;
  await expect.element(page.getByLabelText('Title')).toHaveValue('Edited Song');
  await expect
    .element(page.getByLabelText('Album', { exact: true }))
    .toHaveValue('Edited Album');
  await expect
    .element(page.getByLabelText('Track Artists'))
    .toHaveValue('Artist One,Artist Two');
  await expect
    .element(page.getByLabelText('Genre'))
    .toHaveValue('Jazz,Soul');
  await expect.element(page.getByLabelText('Year')).toHaveValue(2021);
  await expect.element(page.getByLabelText('Track Nº')).toHaveValue(3);
  await expect.element(page.getByLabelText('Disk Nº')).toHaveValue(2);
  await expect
    .element(page.getByRole('checkbox', { name: 'Compilation' }))
    .toBeChecked();
});

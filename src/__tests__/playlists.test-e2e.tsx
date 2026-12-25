import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser';

import {
  beforeEachSetup,
  getMainNavigation,
  getTrackAt,
  getTrackByName,
  setupScannedLibrary,
} from './e2e-helpers';

beforeEachSetup();

function getPlaylistsNav() {
  return page.getByRole('navigation', { name: 'Playlists' });
}

async function goToPlaylists() {
  await getMainNavigation().getByRole('link', { name: 'Playlists' }).click();
}

async function renamePlaylist(
  currentName: string,
  newName: string,
  commit: 'enter' | 'escape' | 'blur' = 'enter',
) {
  await getPlaylistsNav()
    .getByRole('link', { name: currentName })
    .first()
    .dblClick();
  const input = page.getByRole('textbox', { name: 'Rename' });
  await input.clear();
  await input.fill(newName);

  if (commit === 'enter') {
    await userEvent.keyboard('[Enter]');
  } else if (commit === 'escape') {
    await userEvent.keyboard('[Escape]');
  } else {
    await userEvent.keyboard('[Tab]');
  }
}

test('Playlists can be created, renamed, and grouped by first letter', async () => {
  await goToPlaylists();

  // Empty state when no playlists exist
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent("You haven't created any playlist yet");

  // Clicking "create one now" creates a playlist and shows the empty playlist view
  await page.getByRole('button', { name: 'create one now' }).click();
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent('Empty playlist');

  // Creating more playlists via the + button shows them all in the sidebar
  const newPlaylistButton = page.getByRole('button', { name: 'New Playlist' });
  await newPlaylistButton.click();
  await newPlaylistButton.click();

  const newPlaylistLinks = getPlaylistsNav().getByRole('link', {
    name: 'New playlist',
  });
  await expect.element(newPlaylistLinks.nth(0)).toBeInTheDocument();
  await expect.element(newPlaylistLinks.nth(1)).toBeInTheDocument();
  await expect.element(newPlaylistLinks.nth(2)).toBeInTheDocument();
  await expect.element(newPlaylistLinks.nth(3)).not.toBeInTheDocument();

  // Rename via Escape cancels the rename
  await renamePlaylist('New playlist', 'Cancelled Name', 'escape');
  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Cancelled Name' }))
    .not.toBeInTheDocument();

  // Rename via Enter commits the new name
  await renamePlaylist('New playlist', 'Alpha', 'enter');
  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Alpha' }))
    .toBeInTheDocument();

  // Rename via blur commits the new name
  await renamePlaylist('New playlist', 'Another Blues', 'blur');
  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Another Blues' }))
    .toBeInTheDocument();

  await renamePlaylist('New playlist', 'Best Of', 'enter');

  // Playlists are grouped by first letter
  const letterGroups = getPlaylistsNav().getByRole('heading', { level: 5 });
  await expect.element(letterGroups.nth(0)).toHaveTextContent('A');
  await expect.element(letterGroups.nth(1)).toHaveTextContent('B');
  await expect.element(letterGroups.nth(2)).not.toBeInTheDocument();

  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Alpha' }))
    .toBeInTheDocument();
  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Another Blues' }))
    .toBeInTheDocument();
  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Best Of' }))
    .toBeInTheDocument();
});

test('Populated playlists render their tracks, switch cleanly, and support search', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  await DatabaseBridge.createPlaylist('Favorites', ['0', '2']);
  await DatabaseBridge.createPlaylist('Chill', ['1']);

  // Opening Playlists redirects to the first playlist
  await goToPlaylists();
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  await expect
    .element(getTrackByName(/Majestic Blues/))
    .not.toBeInTheDocument();

  // Switching playlists updates the displayed tracks
  await getPlaylistsNav().getByRole('link', { name: 'Chill' }).click();
  await expect.element(getTrackByName(/Majestic Blues/)).toBeInTheDocument();
  await expect.element(getTrackAt(1)).not.toBeInTheDocument();

  // Searching filters tracks within the active playlist
  await getPlaylistsNav().getByRole('link', { name: 'Favorites' }).click();
  const search = page.getByRole('textbox', { name: 'Search library' });
  await search.fill('Romantic');
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();

  await search.fill('Does not exist');
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent('Your search returned no results');

  await page.getByRole('button', { name: 'Clear search' }).click();
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
});

test('Playing from a playlist redirects back to the playing playlist on revisit', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  await DatabaseBridge.createPlaylist('First', ['0']);
  await DatabaseBridge.createPlaylist('Second', ['1', '2']);

  await goToPlaylists();
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();

  // Start playing a track from the second playlist
  await getPlaylistsNav().getByRole('link', { name: 'Second' }).click();
  await getTrackByName(/Majestic Blues/).dblClick();

  await expect
    .element(page.getByRole('button', { name: 'Pause' }))
    .toBeInTheDocument();
  await expect
    .element(page.getByRole('banner').getByText('Majestic Blues'))
    .toBeVisible();

  // Navigating away and back to Playlists should redirect to the playing playlist
  await getMainNavigation().getByRole('link', { name: 'Library' }).click();
  await goToPlaylists();

  await expect.element(getTrackByName(/Majestic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();
});

test('Navigating to a non-existent playlist redirects cleanly to /playlists', async () => {
  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  await DatabaseBridge.createPlaylist('Existing', []);

  window.history.pushState(null, '', '#/playlists/does-not-exist');
  window.dispatchEvent(new PopStateEvent('popstate'));

  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Existing' }))
    .toHaveAttribute('data-status', 'active');
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent('Empty playlist');
});

test('SideNav groups accented playlist names by stripped letter and non-letters under #', async () => {
  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  await DatabaseBridge.createPlaylist('123 Hits', []);
  await DatabaseBridge.createPlaylist('!Favorites', []);
  await DatabaseBridge.createPlaylist('Alpha', []);
  await DatabaseBridge.createPlaylist('Édith Piaf', []);

  await goToPlaylists();

  const letterGroups = getPlaylistsNav().getByRole('heading', { level: 5 });
  await expect.element(letterGroups.nth(0)).toHaveTextContent('#');
  await expect.element(letterGroups.nth(1)).toHaveTextContent('A');
  await expect.element(letterGroups.nth(2)).toHaveTextContent('E');
  await expect.element(letterGroups.nth(3)).not.toBeInTheDocument();

  await expect
    .element(getPlaylistsNav().getByRole('link', { name: '123 Hits' }))
    .toBeInTheDocument();
  await expect
    .element(getPlaylistsNav().getByRole('link', { name: '!Favorites' }))
    .toBeInTheDocument();
  await expect
    .element(getPlaylistsNav().getByRole('link', { name: 'Édith Piaf' }))
    .toBeInTheDocument();
});

import { expect, test, vi } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser';

import {
  beforeEachSetup,
  getMainNavigation,
  getTrackByName,
  setupScannedLibrary,
} from './e2e-helpers';

beforeEachSetup();

function getArtistsNav() {
  return page.getByRole('navigation', { name: 'Artists' });
}

async function goToArtists() {
  await getMainNavigation().getByRole('link', { name: 'Artists' }).click();
}

test('Artists view groups artists alphabetically, switches artists, supports search, and redirects to playing artist', async () => {
  await setupScannedLibrary();
  await goToArtists();

  // Redirects to the first artist alphabetically
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();
  await expect
    .element(getTrackByName(/Majestic Blues/))
    .not.toBeInTheDocument();

  // Letter headings C, D, J — and no Compilations link when none exist
  const letterGroups = getArtistsNav().getByRole('heading', { level: 5 });
  await expect.element(letterGroups.nth(0)).toHaveTextContent('C');
  await expect.element(letterGroups.nth(1)).toHaveTextContent('D');
  await expect.element(letterGroups.nth(2)).toHaveTextContent('J');
  await expect.element(letterGroups.nth(3)).not.toBeInTheDocument();
  await expect
    .element(getArtistsNav().getByRole('link', { name: 'Compilations' }))
    .not.toBeInTheDocument();

  // Switching artist updates the displayed album and tracks
  await getArtistsNav().getByRole('link', { name: 'Desicomix07' }).click();
  await expect.element(getTrackByName(/Majestic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();

  // Search filters tracks within the selected artist view
  const search = page.getByRole('textbox', { name: 'Search library' });
  await search.fill('Nonexistent');
  await expect
    .element(page.getByRole('status'))
    .toMatchTextContent('Your search returned no results');

  await page.getByRole('button', { name: 'Clear search' }).click();
  await expect.element(getTrackByName(/Majestic Blues/)).toBeInTheDocument();

  // Playing from an artist redirects back to that artist when revisiting Artists
  await getArtistsNav().getByRole('link', { name: 'Jean-Paul-V' }).click();
  await getTrackByName(/Romantic Blues/).dblClick();
  await getMainNavigation().getByRole('link', { name: 'Library' }).click();
  await goToArtists();

  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  await expect.element(getTrackByName(/Whiskey Blues/)).not.toBeInTheDocument();
});

test('Compilations preset appears only when compilation tracks exist and shows them grouped', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const tracks = await DatabaseBridge.getAllTracks();
  const compilationTrack = {
    ...tracks[2],
    album: 'Blues Anthology',
    is_compilation: true,
  };

  vi.spyOn(DatabaseBridge, 'getAllArtists').mockResolvedValue([
    { label: 'Captain_Sleepy', sort_as: 'Captain_Sleepy', grouping_label: 'C' },
    { label: 'Desicomix07', sort_as: 'Desicomix07', grouping_label: 'D' },
  ]);
  vi.spyOn(DatabaseBridge, 'hasCompilations').mockResolvedValue(true);
  vi.spyOn(DatabaseBridge, 'getCompilationAlbums').mockResolvedValue([
    {
      label: 'Blues Anthology',
      year: 2025,
      genres: ['blues'],
      duration: 300,
      tracks: [compilationTrack],
    },
  ]);

  try {
    await goToArtists();

    // Compilations link is now present in the sidebar, and Jean-Paul-V is no longer a regular artist
    const compilationsLink = getArtistsNav().getByRole('link', {
      name: 'Compilations',
    });
    await expect.element(compilationsLink).toBeInTheDocument();
    await expect
      .element(getArtistsNav().getByRole('link', { name: 'Jean-Paul-V' }))
      .not.toBeInTheDocument();

    // Clicking Compilations renders the compilation album & track
    await compilationsLink.click();
    await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
    await expect.element(page.getByText('Blues Anthology')).toBeVisible();

    // Playing the compilation track and clicking its album link in the header routes to Compilations
    await getTrackByName(/Romantic Blues/).dblClick();
    await getMainNavigation().getByRole('link', { name: 'Library' }).click();
    await page
      .getByRole('banner')
      .getByRole('link', { name: 'Blues Anthology' })
      .click();
    await expect
      .element(compilationsLink)
      .toHaveAttribute('data-status', 'active');
    await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  } finally {
    vi.restoreAllMocks();
  }
});

test('Artists view groups by sort_as while displaying and routing by label', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const tracks = await DatabaseBridge.getAllTracks();
  const beatlesTrack = {
    ...tracks[0],
    title: 'Come Together',
    album: 'Abbey Road',
    album_artist: 'The Beatles',
    album_artist_sort: 'Beatles',
    artists: ['The Beatles'],
  };

  vi.spyOn(DatabaseBridge, 'getAllArtists').mockResolvedValue([
    { label: 'The Beatles', sort_as: 'Beatles', grouping_label: 'B' },
    { label: 'Captain_Sleepy', sort_as: 'Captain_Sleepy', grouping_label: 'C' },
  ]);
  vi.spyOn(DatabaseBridge, 'getArtistTracks').mockImplementation(
    async (artist) => {
      if (artist === 'The Beatles') {
        return [
          {
            label: 'Abbey Road',
            year: 1969,
            genres: ['rock'],
            duration: 259,
            tracks: [beatlesTrack],
          },
        ];
      }
      return [];
    },
  );

  try {
    await goToArtists();

    // Grouped under B (from sort_as "Beatles") before C, while displaying "The Beatles"
    const letterGroups = getArtistsNav().getByRole('heading', { level: 5 });
    await expect.element(letterGroups.nth(0)).toHaveTextContent('B');
    await expect.element(letterGroups.nth(1)).toHaveTextContent('C');

    const beatlesLink = getArtistsNav().getByRole('link', {
      name: 'The Beatles',
    });
    await expect.element(beatlesLink).toBeInTheDocument();
    await expect.element(beatlesLink).toHaveAttribute('data-status', 'active');
    await expect.element(getTrackByName(/Come Together/)).toBeInTheDocument();
  } finally {
    vi.restoreAllMocks();
  }
});

test('Track edit form updates album_artist_sort and resets it when album_artist changes', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const tracks = await DatabaseBridge.getAllTracks();
  const track = tracks[0];
  const updateSpy = vi.spyOn(DatabaseBridge, 'updateTrack');

  try {
    // 1. Editing Sort as directly persists the custom value
    window.location.hash = `#/tracks/${track.id}`;
    const sortInput = page.getByLabelText('Sort as');
    await expect.element(sortInput).toHaveValue(track.album_artist_sort);
    await sortInput.fill('Sleepy, Captain');
    await page.getByRole('button', { name: 'Save' }).click();

    await expect.poll(() => updateSpy.mock.calls.length).toBe(1);
    expect(updateSpy.mock.calls[0][0].album_artist_sort).toBe(
      'Sleepy, Captain',
    );

    // 2. Editing Album Artist without touching Sort as clears album_artist_sort,
    //    and reverting Album Artist restores the original sort value
    window.location.hash = `#/tracks/${track.id}`;
    const albumArtistInput = page.getByLabelText('Album Artist');
    await expect.element(albumArtistInput).toBeInTheDocument();
    await albumArtistInput.fill('The Strokes');
    await expect.element(page.getByLabelText('Sort as')).toHaveValue('');
    await albumArtistInput.fill(track.album_artist);
    await expect
      .element(page.getByLabelText('Sort as'))
      .toHaveValue(track.album_artist_sort);
    await albumArtistInput.fill('The Strokes');
    await expect.element(page.getByLabelText('Sort as')).toHaveValue('');
    await page.getByRole('button', { name: 'Save' }).click();

    await expect.poll(() => updateSpy.mock.calls.length).toBe(2);
    expect(updateSpy.mock.calls[1][0].album_artist).toBe('The Strokes');
    expect(updateSpy.mock.calls[1][0].album_artist_sort).toBe('');
  } finally {
    vi.restoreAllMocks();
  }
});

test('Track edit form preserves null Year as empty input and saves null when cleared', async () => {
  await setupScannedLibrary();

  const { default: DatabaseBridge } = await import('../lib/bridge-database');
  const tracks = await DatabaseBridge.getAllTracks();
  const trackWithNullYear = { ...tracks[1], year: null };
  const populatedTrack = tracks[2];
  const getTracksSpy = vi
    .spyOn(DatabaseBridge, 'getTracks')
    .mockImplementation(async (ids) => {
      if (ids[0] === trackWithNullYear.id) {
        return [trackWithNullYear];
      }
      return tracks.filter((t) => ids.includes(t.id));
    });
  const updateSpy = vi.spyOn(DatabaseBridge, 'updateTrack');

  try {
    window.location.hash = `#/tracks/${trackWithNullYear.id}`;
    const yearInput = page.getByLabelText('Year');
    await expect.element(yearInput).toHaveValue(null);

    await yearInput.fill('1999');
    await page.getByRole('button', { name: 'Save' }).click();
    await expect.poll(() => updateSpy.mock.calls.length).toBe(1);
    expect(updateSpy.mock.calls[0][0].year).toBe(1999);

    window.location.hash = `#/tracks/${populatedTrack.id}`;
    const populatedYearInput = page.getByLabelText('Year');
    await expect.element(populatedYearInput).toHaveValue(2025);
    await populatedYearInput.clear();
    await page.getByRole('button', { name: 'Save' }).click();

    await expect.poll(() => updateSpy.mock.calls.length).toBe(2);
    expect(updateSpy.mock.calls[1][0].year).toBeNull();
  } finally {
    getTracksSpy.mockRestore();
    vi.restoreAllMocks();
  }
});

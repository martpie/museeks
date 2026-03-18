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
    { label: 'Captain_Sleepy', sort_as: 'Captain_Sleepy' },
    { label: 'Desicomix07', sort_as: 'Desicomix07' },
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

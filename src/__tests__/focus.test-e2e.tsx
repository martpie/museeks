import { expect, test, vi } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser';

import {
  beforeEachSetup,
  getMainNavigation,
  getSortButton,
  getTrackAt,
  getTrackByName,
  getTrackList,
  setupScannedLibrary,
} from './e2e-helpers';

beforeEachSetup();

test('Focus styles only appear on keyboard navigation, not mouse clicks', async () => {
  await setupScannedLibrary();

  // 1. Track list sort header button: mouse click should not trigger focus-visible outline or focus background
  const titleSortButton = getSortButton('Title');
  await titleSortButton.click();
  const titleSortEl = titleSortButton.element();
  expect(titleSortEl.matches(':focus')).toBe(true);
  expect(titleSortEl.matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(titleSortEl).outlineStyle).toBe('none');
  expect(getComputedStyle(titleSortEl).backgroundColor).toBe(
    'rgba(0, 0, 0, 0)',
  );

  // Keyboard Tab to next sort button should show inset focus-visible outline and background
  await userEvent.tab();
  const durationSortEl = getSortButton('Duration').element();
  expect(durationSortEl.matches(':focus-visible')).toBe(true);
  expect(getComputedStyle(durationSortEl).outlineStyle).toBe('solid');
  expect(getComputedStyle(durationSortEl).outlineOffset).toBe('-2px');
  expect(getComputedStyle(durationSortEl).borderRadius).toBe('0px');
  expect(getComputedStyle(durationSortEl).backgroundColor).not.toBe(
    'rgba(0, 0, 0, 0)',
  );

  // 2. Track progress slider & Queue popover (requires a playing track)
  await getTrackByName(/Whiskey Blues/).dblClick();
  const queueButton = page.getByRole('button', { name: 'Queue' });
  await queueButton.click();
  const queuePopup = page.getByRole('dialog');
  await expect.element(queuePopup).toBeVisible();
  expect(document.activeElement?.matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(document.activeElement as Element).outlineStyle).toBe(
    'none',
  );
  // Close queue popover
  await userEvent.keyboard('[Escape]');
  await expect.element(queuePopup).not.toBeInTheDocument();

  // Click track progress slider
  const progressSlider = page.getByRole('slider').first();
  const progressControl =
    progressSlider.element().parentElement!.parentElement!;
  await page.elementLocator(progressControl).click();
  expect(progressSlider.element().matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(progressControl).outlineStyle).toBe('none');

  // 3. Volume popover & slider
  const volumeButton = page.getByRole('button', { name: 'Volume' });
  await volumeButton.click();
  const volumeSlider = page.getByRole('slider', { name: 'Volume' });
  await expect.element(volumeSlider).toBeVisible();
  const volumeThumb = volumeSlider.element().parentElement!;
  await page.elementLocator(volumeThumb).click();
  expect(volumeSlider.element().matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(volumeThumb).outlineStyle).toBe('none');

  // 4. Settings: checkbox, select, and inputs
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
  await page.getByRole('link', { name: 'Interface' }).click();

  const themeSelect = page.getByRole('combobox', { name: 'Theme' });
  await expect.element(themeSelect).toBeVisible();
  const defaultBorderColor = getComputedStyle(
    themeSelect.element(),
  ).borderColor;

  // Mouse click on checkbox should not show focus-visible outline
  const notificationsCheckbox = page.getByRole('checkbox', {
    name: 'Display Notifications',
  });
  await notificationsCheckbox.click();
  expect(notificationsCheckbox.element().matches(':focus')).toBe(true);
  expect(notificationsCheckbox.element().matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(notificationsCheckbox.element()).outlineStyle).toBe(
    'none',
  );

  // Keyboard Tab from Interface nav link -> About -> Theme select -> Accent color input
  // (avoids clicking <select>, which opens a native popup on Linux Chromium that consumes Tab)
  await page.getByRole('link', { name: 'Interface' }).click();
  await userEvent.tab(); // About link
  await userEvent.tab(); // Theme select
  const themeSelectEl = themeSelect.element();
  expect(themeSelectEl.matches(':focus-visible')).toBe(true);
  expect(getComputedStyle(themeSelectEl).outlineStyle).toBe('solid');
  expect(getComputedStyle(themeSelectEl).borderColor).not.toBe(
    defaultBorderColor,
  );

  await userEvent.tab(); // Accent color input
  const accentColorInput = page.getByLabelText('Accent color').element();
  expect(accentColorInput.matches(':focus-visible')).toBe(true);
  expect(getComputedStyle(accentColorInput).outlineStyle).toBe('solid');
  expect(getComputedStyle(accentColorInput).borderColor).not.toBe(
    defaultBorderColor,
  );

  // Mouse click on main navigation link should not show focus-visible outline
  const libraryLink = getMainNavigation().getByRole('link', {
    name: 'Library',
  });
  await libraryLink.click();
  expect(libraryLink.element().matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(libraryLink.element()).outlineStyle).toBe('none');

  // Keyboard Tab from Library link -> Artists link shows inset focus-visible outline
  await userEvent.tab();
  const artistsLinkEl = getMainNavigation()
    .getByRole('link', { name: 'Artists' })
    .element();
  expect(artistsLinkEl.matches(':focus-visible')).toBe(true);
  expect(getComputedStyle(artistsLinkEl).outlineStyle).toBe('solid');
  expect(getComputedStyle(artistsLinkEl).outlineOffset).toBe('-2px');
});

test('TrackList is a single tab stop with inset focus ring and ARIA active descendant', async () => {
  await setupScannedLibrary();

  // Start playback so PlayingIndicator is rendered inside a row too
  await getTrackByName(/Whiskey Blues/).dblClick();

  const listbox = getTrackList();
  const listboxEl = listbox.element();
  const focusRingEl = listboxEl.nextElementSibling as HTMLElement;
  const firstTrack = getTrackAt(0);
  const secondTrack = getTrackAt(1);
  const thirdTrack = getTrackAt(2);

  // Clicking a track row focuses the listbox without showing a focus-visible ring
  await firstTrack.click();
  expect(document.activeElement).toBe(listboxEl);
  expect(listboxEl.matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(listboxEl).outlineStyle).toBe('none');
  expect(getComputedStyle(focusRingEl).borderTopStyle).toBe('none');
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    firstTrack.element().id,
  );
  expect(firstTrack.element().getAttribute('aria-setsize')).toBe('3');
  expect(firstTrack.element().getAttribute('aria-posinset')).toBe('1');

  // Keyboard contextmenu event on the listbox opens the context menu for the active track
  const tauriInternals = (
    window as unknown as {
      __TAURI_INTERNALS__: { invoke: (...args: unknown[]) => unknown };
    }
  ).__TAURI_INTERNALS__;
  const invokeSpy = vi
    .spyOn(tauriInternals, 'invoke')
    .mockResolvedValue([1, 'mock']);
  const listboxContextEvent = new MouseEvent('contextmenu', {
    bubbles: true,
    cancelable: true,
    button: 0,
  });
  listboxEl.dispatchEvent(listboxContextEvent);
  expect(listboxContextEvent.defaultPrevented).toBe(true);
  await vi.waitFor(() => {
    expect(invokeSpy).toHaveBeenCalledWith(
      'plugin:menu|popup',
      expect.anything(),
      undefined,
    );
  });
  invokeSpy.mockRestore();

  // Keyboard navigation updates selection and aria-activedescendant (ArrowDown, End, Home)
  await userEvent.keyboard('[ArrowDown]');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    secondTrack.element().id,
  );

  await userEvent.keyboard('[End]');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    thirdTrack.element().id,
  );

  await userEvent.keyboard('[Home]');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'true');
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    firstTrack.element().id,
  );

  // Tabbing from the last sort header (Genre) enters the listbox as a single tab stop
  await getSortButton('Genre').click();
  await userEvent.tab();
  expect(document.activeElement).toBe(listboxEl);
  expect(listboxEl.matches(':focus-visible')).toBe(true);
  expect(getComputedStyle(listboxEl).outlineStyle).toBe('none');
  expect(getComputedStyle(focusRingEl).borderTopStyle).toBe('solid');
  expect(getComputedStyle(focusRingEl).borderTopWidth).toBe('2px');
  expect(Number(getComputedStyle(focusRingEl).zIndex)).toBeGreaterThan(5);

  // Pressing Tab once more leaves the entire track list (skips all rows and PlayingIndicator)
  await userEvent.tab();
  expect(listboxEl.contains(document.activeElement)).toBe(false);

  // Grouped TrackList (Artists view) also uses a single-tab-stop listbox with inset ring
  await getMainNavigation().getByRole('link', { name: 'Artists' }).click();
  await expect
    .element(page.getByRole('navigation', { name: 'Artists' }))
    .toBeVisible();
  const groupedListbox = getTrackList();
  await expect.element(groupedListbox).toBeVisible();
  const groupedListboxEl = groupedListbox.element();

  const groupedFirstTrack = getTrackAt(0);
  await groupedFirstTrack.click();
  expect(document.activeElement).toBe(groupedListboxEl);
  expect(groupedListboxEl.matches(':focus-visible')).toBe(false);
  expect(groupedListboxEl.getAttribute('aria-activedescendant')).toBe(
    groupedFirstTrack.element().id,
  );

  // Tabbing out of grouped listbox skips all track rows in one stop
  await userEvent.tab();
  expect(groupedListboxEl.contains(document.activeElement)).toBe(false);
});

test('Playing bar artist and album links have unclipped focus-visible outlines while preserving ellipsis overflow', async () => {
  await setupScannedLibrary();
  await getTrackByName(/Whiskey Blues/).dblClick();

  const banner = page.getByRole('banner');
  const artistLink = banner.getByRole('link', { name: 'Captain_Sleepy' });
  const albumLink = banner.getByRole('link', { name: 'Another Album' });
  await expect.element(artistLink).toBeVisible();
  await expect.element(albumLink).toBeVisible();

  // Focus Volume button (close its popover with Escape) then Tab into the artist link
  await page.getByRole('button', { name: 'Volume' }).click();
  await userEvent.keyboard('[Escape]');
  await userEvent.tab();

  const artistEl = artistLink.element();
  expect(document.activeElement).toBe(artistEl);
  expect(artistEl.matches(':focus-visible')).toBe(true);
  expect(getComputedStyle(artistEl).outlineStyle).toBe('solid');

  // Overflow container still truncates text with ellipsis, while leaving room for the 3px outline
  const containerEl = artistEl.parentElement!;
  const containerStyle = getComputedStyle(containerEl);
  expect(containerStyle.overflowX).toBe('hidden');
  expect(containerStyle.textOverflow).toBe('ellipsis');

  const linkRect = artistEl.getBoundingClientRect();
  const containerRect = containerEl.getBoundingClientRect();
  expect(linkRect.top - containerRect.top).toBeGreaterThanOrEqual(3);
  expect(containerRect.bottom - linkRect.bottom).toBeGreaterThanOrEqual(3);
  expect(linkRect.left - containerRect.left).toBeGreaterThanOrEqual(3);
  expect(containerRect.right - linkRect.right).toBeGreaterThanOrEqual(3);
});

test('SideNav is a single tab stop with inset focus ring and arrow-key navigation', async () => {
  await setupScannedLibrary();
  await getMainNavigation().getByRole('link', { name: 'Artists' }).click();

  const artistsNav = page.getByRole('navigation', { name: 'Artists' });
  await expect.element(artistsNav).toBeVisible();

  const sidebarScrollEl = artistsNav.element().parentElement!;
  const sidebarFocusRingEl = sidebarScrollEl.nextElementSibling as HTMLElement;
  const firstLink = artistsNav.getByRole('link', { name: 'Captain_Sleepy' });
  const secondLink = artistsNav.getByRole('link', { name: 'Desicomix07' });
  const thirdLink = artistsNav.getByRole('link', { name: 'Jean-Paul-V' });

  // Only the active link is in the Tab order (roving tabIndex)
  expect(firstLink.element().tabIndex).toBe(0);
  expect(secondLink.element().tabIndex).toBe(-1);
  expect(thirdLink.element().tabIndex).toBe(-1);

  // Clicking an artist focuses the link without showing the focus-visible pane ring
  await firstLink.click();
  expect(document.activeElement).toBe(firstLink.element());
  expect(firstLink.element().matches(':focus-visible')).toBe(false);
  expect(getComputedStyle(sidebarFocusRingEl).borderTopStyle).toBe('none');

  // ArrowDown moves DOM focus & route to the next artist and lights up the inset pane ring
  await userEvent.keyboard('[ArrowDown]');
  await expect.element(secondLink).toHaveAttribute('data-status', 'active');
  await expect.element(getTrackByName(/Majestic Blues/)).toBeInTheDocument();
  expect(document.activeElement).toBe(secondLink.element());
  expect(secondLink.element().tabIndex).toBe(0);
  expect(firstLink.element().tabIndex).toBe(-1);
  expect(secondLink.element().matches(':focus-visible')).toBe(true);
  expect(getComputedStyle(secondLink.element()).outlineStyle).toBe('none');
  expect(getComputedStyle(sidebarFocusRingEl).borderTopStyle).toBe('solid');
  expect(getComputedStyle(sidebarFocusRingEl).borderTopWidth).toBe('2px');

  // End and Home jump focus & active route to the last and first artists
  await userEvent.keyboard('[End]');
  await expect.element(thirdLink).toHaveAttribute('data-status', 'active');
  await expect.element(getTrackByName(/Romantic Blues/)).toBeInTheDocument();
  expect(document.activeElement).toBe(thirdLink.element());

  await userEvent.keyboard('[Home]');
  await expect.element(firstLink).toHaveAttribute('data-status', 'active');
  await expect.element(getTrackByName(/Whiskey Blues/)).toBeInTheDocument();
  expect(document.activeElement).toBe(firstLink.element());

  // Pressing Tab once moves straight from the active sidebar link to the TrackList
  await userEvent.tab();
  expect(document.activeElement).toBe(getTrackList().element());
});

test('TrackList avoids stale active descendant, selection-bound jumps, and hijacking PlayingIndicator Enter', async () => {
  await setupScannedLibrary();

  const listbox = getTrackList();
  const listboxEl = listbox.element();
  const firstTrack = getTrackAt(0);
  const secondTrack = getTrackAt(1);
  const thirdTrack = getTrackAt(2);

  // Without activeID-based arrow navigation, ArrowDown after an upward range
  // selection jumps to the bottom bound instead of following aria-activedescendant
  await firstTrack.click();
  await userEvent.keyboard('[End]');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'true');
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    thirdTrack.element().id,
  );

  await userEvent.keyboard('{Shift>}[Home]{/Shift}');
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    firstTrack.element().id,
  );

  await userEvent.keyboard('[ArrowDown]');
  await expect.element(secondTrack).toHaveAttribute('aria-selected', 'true');
  await expect.element(firstTrack).toHaveAttribute('aria-selected', 'false');
  await expect.element(thirdTrack).toHaveAttribute('aria-selected', 'false');
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    secondTrack.element().id,
  );

  // Selection survives search filtering; without membership validation,
  // filtering out the active track leaves aria-activedescendant dangling and
  // makes Enter a no-op because player.start rejects absent IDs
  await userEvent.keyboard('[End]');
  await userEvent.keyboard('{Shift>}[Home]{/Shift}');
  const filteredTrackTitle = secondTrack
    .element()
    .textContent?.includes('Majestic')
    ? 'Majestic'
    : 'Romantic';

  const searchInput = page.getByRole('textbox', { name: 'Search library' });
  await searchInput.fill(filteredTrackTitle);

  const visibleTrack = getTrackAt(0);
  await expect.element(visibleTrack).toBeVisible();
  expect(listboxEl.getAttribute('aria-activedescendant')).toBe(
    visibleTrack.element().id,
  );

  listboxEl.focus();
  await userEvent.keyboard('[Enter]');
  await expect
    .element(page.getByRole('banner'))
    .toMatchTextContent(filteredTrackTitle);

  // PlayingIndicator is mouse-focusable (tabIndex=-1) inside the listbox;
  // TrackList must not intercept Enter on it and restart playback
  const { default: player } = await import('../lib/player');
  const startSpy = vi.spyOn(player, 'start');
  const playPauseSpy = vi.spyOn(player, 'playPause');

  const playingIndicatorButton = listbox.getByRole('button');
  await expect.element(playingIndicatorButton).toBeVisible();
  await playingIndicatorButton.click();
  expect(document.activeElement).toBe(playingIndicatorButton.element());
  playPauseSpy.mockClear();
  startSpy.mockClear();

  await userEvent.keyboard('[Enter]');
  expect(playPauseSpy).toHaveBeenCalledTimes(1);
  expect(startSpy).not.toHaveBeenCalled();

  startSpy.mockRestore();
  playPauseSpy.mockRestore();
});

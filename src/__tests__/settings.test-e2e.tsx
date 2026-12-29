import { expect, test, vi } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser';

import {
  beforeEachSetup,
  getMainNavigation,
  getTrackAt,
  getTrackByName,
  setTauriInvokeHandler,
  setupScannedLibrary,
} from './e2e-helpers';

beforeEachSetup();

async function goToSettings() {
  await getMainNavigation().getByRole('link', { name: 'Settings' }).click();
}

test('Library settings: add/remove folders, autorefresh toggle, and reset library confirmation', async () => {
  await setupScannedLibrary();
  await getTrackByName(/Whiskey Blues/).dblClick();
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .toBeVisible();

  await goToSettings();

  await expect.element(page.getByText('/home/user/music')).toBeVisible();

  setTauriInvokeHandler('plugin:dialog|open', () => [
    '/mnt/music-b',
    '/home/user/music/sub',
    '/mnt/music-a',
  ]);
  await page.getByRole('button', { name: 'Add folder' }).click();

  await expect.element(page.getByText('/mnt/music-a')).toBeVisible();
  await expect.element(page.getByText('/mnt/music-b')).toBeVisible();
  await expect
    .element(page.getByText('/home/user/music/sub'))
    .not.toBeInTheDocument();

  const removeButtons = page.getByRole('button', { name: '×' });
  await removeButtons.first().click();
  await expect
    .element(page.getByText('/home/user/music'))
    .not.toBeInTheDocument();

  const autoRefresh = page.getByRole('checkbox', {
    name: 'Automatically refresh library on startup',
  });
  await expect.element(autoRefresh).not.toBeChecked();
  await autoRefresh.click();
  await expect.element(autoRefresh).toBeChecked();

  let confirmReset = false;
  setTauriInvokeHandler('plugin:dialog|message', () =>
    confirmReset ? 'Reset' : 'Cancel',
  );

  await page.getByRole('button', { name: 'Reset library' }).click();
  await expect.element(page.getByText('/mnt/music-a')).toBeVisible();
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .toBeVisible();

  confirmReset = true;
  await page.getByRole('button', { name: 'Reset library' }).click();

  await expect
    .element(page.getByText('There are no folders in your library.'))
    .toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Scan' }))
    .toBeDisabled();
  await expect
    .element(page.getByRole('button', { name: 'Refresh', exact: true }))
    .toBeDisabled();
  await expect
    .element(page.getByRole('banner').getByText('Whiskey Blues'))
    .not.toBeInTheDocument();
  await expect.element(page.getByText('Library was reset')).toBeVisible();
});

test('Interface settings: theme, accent color, track density, default view, checkboxes, and Linux Wayland option', async () => {
  window.__MUSEEKS_PLATFORM = 'linux';
  await setupScannedLibrary();

  let currentTheme = 'light';
  setTauriInvokeHandler('plugin:window|set_theme', (args) => {
    const theme = args?.value as string | null | undefined;
    currentTheme = theme ?? 'light';
  });
  setTauriInvokeHandler('plugin:window|theme', () => currentTheme);

  const defaultViewCalls: unknown[] = [];
  setTauriInvokeHandler('plugin:default-view|set', (args) => {
    defaultViewCalls.push(args);
  });

  const { default: ConfigBridge } = await import('../lib/bridge-config');
  const sleepBlockerCalls: string[] = [];
  setTauriInvokeHandler('plugin:sleepblocker|enable', async () => {
    sleepBlockerCalls.push('enable');
    await ConfigBridge.set('sleepblocker', true);
  });
  setTauriInvokeHandler('plugin:sleepblocker|disable', async () => {
    sleepBlockerCalls.push('disable');
    await ConfigBridge.set('sleepblocker', false);
  });

  await goToSettings();
  await page.getByRole('link', { name: 'Interface' }).click();

  const themeSelect = page.getByRole('combobox', { name: 'Theme' });
  await themeSelect.selectOptions('dark');
  await expect
    .poll(() =>
      document.documentElement.style.getPropertyValue('--color-scheme'),
    )
    .toBe('dark');

  await themeSelect.selectOptions('light');
  await expect
    .poll(() =>
      document.documentElement.style.getPropertyValue('--color-scheme'),
    )
    .toBe('light');

  const accentInput = page.getByLabelText('Accent color');
  await accentInput.fill('#ff0088');
  await expect
    .poll(() => document.documentElement.style.getPropertyValue('--main-color'))
    .toBe('#ff0088');

  await page.getByRole('button', { name: 'Reset', exact: true }).click();
  await expect
    .poll(() => document.documentElement.style.getPropertyValue('--main-color'))
    .toBe('#459ce7');

  const densitySelect = page.getByRole('combobox', { name: 'Tracks density' });
  await densitySelect.selectOptions('compact');

  await page
    .getByRole('combobox', { name: 'Default view' })
    .selectOptions('Artists');
  await expect.poll(() => defaultViewCalls.length).toBe(1);
  expect(defaultViewCalls[0]).toEqual({ defaultView: 'Artists' });

  const notifications = page.getByRole('checkbox', {
    name: 'Display Notifications',
  });
  await notifications.click();
  await expect.element(notifications).toBeChecked();

  const sleepBlocker = page.getByRole('checkbox', {
    name: 'Sleep mode blocker',
  });
  await sleepBlocker.click();
  await expect.poll(() => sleepBlockerCalls).toEqual(['enable']);
  await sleepBlocker.click();
  await expect.poll(() => sleepBlockerCalls).toEqual(['enable', 'disable']);

  await expect
    .element(
      page.getByRole('checkbox', {
        name: '[Beta] Wayland compatibility enhancements',
      }),
    )
    .toBeVisible();

  await getMainNavigation().getByRole('link', { name: 'Library' }).click();
  await expect.poll(() => getTrackAt(0).element().style.height).toBe('24px');

  window.__MUSEEKS_PLATFORM = 'macos';
  await goToSettings();
  await page.getByRole('link', { name: 'Interface' }).click();
  await expect
    .element(
      page.getByRole('checkbox', {
        name: '[Beta] Wayland compatibility enhancements',
      }),
    )
    .not.toBeInTheDocument();
});

test('About settings: version info, storage dir, and update checker feedback', async () => {
  setTauriInvokeHandler('plugin:app|version', () => '0.23.4');
  setTauriInvokeHandler('plugin:app|tauri_version', () => '2.13.1');
  setTauriInvokeHandler(
    'plugin:config|get_storage_dir',
    () => '/home/user/.config/museeks',
  );

  let mockReleases = [{ tag_name: '0.23.4' }];
  const fetchSpy = vi
    .spyOn(globalThis, 'fetch')
    .mockImplementation(
      async () => new Response(JSON.stringify(mockReleases), { status: 200 }),
    );

  try {
    await goToSettings();
    await page.getByRole('link', { name: 'About' }).click();

    await expect.element(page.getByText(/Museeks 0\.23\.4/)).toBeVisible();
    await expect.element(page.getByText(/Tauri 2\.13\.1/)).toBeVisible();
    await expect
      .element(page.getByRole('button', { name: 'Open storage directory' }))
      .toBeVisible();

    await page.getByRole('button', { name: 'Check for update' }).click();
    await expect
      .element(page.getByText(/Museeks 0\.23\.4 is the latest version/))
      .toBeVisible();

    mockReleases = [{ tag_name: '0.99.0' }];
    await page.getByRole('button', { name: 'Check for update' }).click();
    await expect
      .element(page.getByText(/Museeks 0\.99\.0 is available/))
      .toBeVisible();

    const autoCheck = page.getByRole('checkbox', {
      name: 'Automatically check for updates',
    });
    await expect.element(autoCheck).toBeChecked();
    await autoCheck.click();
    await expect.element(autoCheck).not.toBeChecked();
  } finally {
    fetchSpy.mockRestore();
  }
});

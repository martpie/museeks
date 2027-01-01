import {
  afterEach,
  beforeEach,
  describe,
  expect,
  test,
  vi,
} from 'vite-plus/test';

import darkTheme from '../../themes/dark.json' with { type: 'json' };
import lightTheme from '../../themes/light.json' with { type: 'json' };

// Stateful mocks that simulate the real Tauri window manager and config store.
// These survive vi.resetModules() so we can simulate app reloads while
// preserving "persisted" state, just like a real restart would.
const state = vi.hoisted(() => {
  const s = {
    // Window manager state: null = follow system, 'light'/'dark' = explicit
    windowTheme: null as 'light' | 'dark' | null,
    systemTheme: 'light' as 'light' | 'dark',
    // Simulated persistent config store (survives reloads)
    configStore: new Map<string, unknown>(),
    // CSS properties applied to the DOM
    appliedProperties: new Map<string, string>(),
  };
  return s;
});

vi.mock('@lingui/core/macro', () => ({
  t: (strings: TemplateStringsArray) => strings.join(''),
}));

vi.mock('@tauri-apps/api/app', () => ({
  getVersion: () => Promise.resolve('0.23.4'),
}));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    theme: () => Promise.resolve(state.windowTheme ?? state.systemTheme),
    setTheme: (theme: 'light' | 'dark' | null) => {
      state.windowTheme = theme;
      return Promise.resolve();
    },
  }),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  info: vi.fn<(message: string) => void>(),
  error: vi.fn<(message: string) => void>(),
  warn: vi.fn<(message: string) => void>(),
}));

vi.mock('../../lib/bridge-config', () => ({
  default: {
    get: (key: string) => Promise.resolve(state.configStore.get(key)),
    set: (key: string, value: unknown) => {
      state.configStore.set(key, value);
      return Promise.resolve();
    },
    getInitial: (key: string) => state.configStore.get(key),
  },
}));

vi.mock('../../lib/bridge-settings', () => ({
  default: {
    showWindow: () => Promise.resolve(),
  },
}));

vi.mock('../../lib/player', () => ({
  default: { start: vi.fn<(...args: unknown[]) => Promise<void>>() },
}));

vi.mock('../../lib/i18n', () => ({
  loadTranslation: () => Promise.resolve(),
}));

vi.mock('../../lib/toast-manager', () => ({
  default: {
    add: vi.fn<(toast: unknown) => void>(),
  },
}));

vi.mock('../LibraryAPI', () => ({
  default: {
    refresh: vi.fn<() => Promise<void>>(),
    getTrackCount: () => Promise.resolve(0),
  },
}));

// Helper: simulate an app reload — fresh module state, window recreated from
// persisted config (matching src-tauri/src/main.rs setup which builds the
// window with .theme(get_theme_from_name(&conf.theme)))
async function simulateReload() {
  vi.resetModules();
  state.appliedProperties.clear();
  // The native window is destroyed and recreated from persisted config.
  // Previous session's native window state does not survive a real restart.
  const persisted = state.configStore.get('theme');
  state.windowTheme =
    persisted === 'light' || persisted === 'dark' ? persisted : null;
  const module = await import('../SettingsAPI');
  return module.default;
}

// Helper: get a CSS variable value from the simulated DOM
function getCSSVar(name: string): string | undefined {
  return state.appliedProperties.get(name);
}

beforeEach(() => {
  state.windowTheme = null;
  state.systemTheme = 'light';
  state.configStore.clear();
  state.appliedProperties.clear();

  vi.stubGlobal('document', {
    documentElement: {
      style: {
        setProperty: (property: string, value: string) => {
          state.appliedProperties.set(property, value);
        },
      },
    },
  });

  vi.stubGlobal('window', {
    __MUSEEKS_INITIAL_QUEUE: null,
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('applyThemeToUI', () => {
  test('applies dark theme CSS variables to the DOM', async () => {
    const SettingsAPI = (await import('../SettingsAPI')).default;

    SettingsAPI.applyThemeToUI('dark');

    expect(getCSSVar('--color-scheme')).toBe('dark');
    expect(getCSSVar('--background')).toBe(darkTheme.variables['--background']);
    expect(getCSSVar('--text')).toBe(darkTheme.variables['--text']);
  });

  test('applies light theme CSS variables to the DOM', async () => {
    const SettingsAPI = (await import('../SettingsAPI')).default;

    SettingsAPI.applyThemeToUI('light');

    expect(getCSSVar('--color-scheme')).toBe('light');
    expect(getCSSVar('--background')).toBe(
      lightTheme.variables['--background'],
    );
    expect(getCSSVar('--text')).toBe(lightTheme.variables['--text']);
  });

  test('switching themes updates all CSS variables', async () => {
    const SettingsAPI = (await import('../SettingsAPI')).default;

    SettingsAPI.applyThemeToUI('dark');
    expect(getCSSVar('--color-scheme')).toBe('dark');

    SettingsAPI.applyThemeToUI('light');
    expect(getCSSVar('--color-scheme')).toBe('light');
    expect(getCSSVar('--background')).toBe(
      lightTheme.variables['--background'],
    );
  });

  test('unknown theme falls back to light', async () => {
    const SettingsAPI = (await import('../SettingsAPI')).default;

    SettingsAPI.applyThemeToUI('nonexistent');

    expect(getCSSVar('--color-scheme')).toBe('light');
  });
});

describe('theme persistence across reloads', () => {
  test('explicit dark theme survives an app reload', async () => {
    // Session 1: user sets dark theme
    let SettingsAPI = (await import('../SettingsAPI')).default;
    await SettingsAPI.setTheme('dark');
    expect(getCSSVar('--color-scheme')).toBe('dark');

    // Simulate app reload: DOM is cleared, module state is fresh,
    // but window manager and config store retain their state
    SettingsAPI = await simulateReload();

    // Session 2: app initializes — theme should be restored
    await SettingsAPI.init(() => {});
    expect(getCSSVar('--color-scheme')).toBe('dark');
    expect(getCSSVar('--background')).toBe(darkTheme.variables['--background']);
  });

  test('explicit light theme survives an app reload even when system is dark', async () => {
    // Session 1: system is dark, user explicitly picks light
    state.systemTheme = 'dark';
    let SettingsAPI = (await import('../SettingsAPI')).default;
    await SettingsAPI.setTheme('light');
    expect(getCSSVar('--color-scheme')).toBe('light');

    // Simulate reload — system is still dark
    SettingsAPI = await simulateReload();

    // Session 2: explicit light should win over system dark
    await SettingsAPI.init(() => {});
    expect(getCSSVar('--color-scheme')).toBe('light');
    expect(getCSSVar('--background')).toBe(
      lightTheme.variables['--background'],
    );
  });

  test('__system theme follows the current system theme after reload', async () => {
    // Session 1: system is dark, user picks __system
    state.systemTheme = 'dark';
    let SettingsAPI = (await import('../SettingsAPI')).default;
    await SettingsAPI.setTheme('__system');
    expect(getCSSVar('--color-scheme')).toBe('dark');

    // Simulate reload — system has changed to light while app was closed
    state.systemTheme = 'light';
    SettingsAPI = await simulateReload();

    // Session 2: should follow the NEW system theme, not the stale one
    await SettingsAPI.init(() => {});
    expect(getCSSVar('--color-scheme')).toBe('light');
    expect(getCSSVar('--background')).toBe(
      lightTheme.variables['--background'],
    );
  });

  test('config store persists the theme preference across reloads', async () => {
    let SettingsAPI = (await import('../SettingsAPI')).default;
    await SettingsAPI.setTheme('dark');

    // Config store should have the persisted value
    expect(state.configStore.get('theme')).toBe('dark');

    // After reload, config store still has the value
    SettingsAPI = await simulateReload();
    expect(state.configStore.get('theme')).toBe('dark');
  });
});

describe('system theme following', () => {
  test('__system applies the current system theme immediately', async () => {
    state.systemTheme = 'dark';
    const SettingsAPI = (await import('../SettingsAPI')).default;

    await SettingsAPI.setTheme('__system');

    expect(getCSSVar('--color-scheme')).toBe('dark');
    expect(getCSSVar('--background')).toBe(darkTheme.variables['--background']);
  });

  test('explicit theme is applied immediately without waiting for system', async () => {
    state.systemTheme = 'light';
    const SettingsAPI = (await import('../SettingsAPI')).default;

    await SettingsAPI.setTheme('dark');

    // Should be dark immediately, not light (the system theme)
    expect(getCSSVar('--color-scheme')).toBe('dark');
  });
});

describe('switching between theme modes', () => {
  test('switching from explicit to __system picks up the system theme', async () => {
    state.systemTheme = 'dark';
    const SettingsAPI = (await import('../SettingsAPI')).default;

    // Start with explicit light
    await SettingsAPI.setTheme('light');
    expect(getCSSVar('--color-scheme')).toBe('light');

    // Switch to __system — should become dark (the system theme)
    await SettingsAPI.setTheme('__system');
    expect(getCSSVar('--color-scheme')).toBe('dark');
  });

  test('switching from __system to explicit overrides the system theme', async () => {
    state.systemTheme = 'dark';
    const SettingsAPI = (await import('../SettingsAPI')).default;

    // Start with __system (follows dark)
    await SettingsAPI.setTheme('__system');
    expect(getCSSVar('--color-scheme')).toBe('dark');

    // Switch to explicit light — should override system dark
    await SettingsAPI.setTheme('light');
    expect(getCSSVar('--color-scheme')).toBe('light');
  });

  test('multiple rapid theme switches result in the correct final theme', async () => {
    const SettingsAPI = (await import('../SettingsAPI')).default;

    await SettingsAPI.setTheme('dark');
    await SettingsAPI.setTheme('light');
    await SettingsAPI.setTheme('dark');
    await SettingsAPI.setTheme('light');

    expect(getCSSVar('--color-scheme')).toBe('light');
    expect(getCSSVar('--background')).toBe(
      lightTheme.variables['--background'],
    );
    expect(state.configStore.get('theme')).toBe('light');
  });
});

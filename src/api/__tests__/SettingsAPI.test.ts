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

const { mockWindow, mockConfigBridge } = vi.hoisted(() => ({
  mockWindow: {
    theme: vi.fn<() => Promise<'light' | 'dark' | null>>(),
    setTheme: vi.fn<(theme: 'light' | 'dark' | null) => Promise<void>>(),
  },
  mockConfigBridge: {
    get: vi.fn<(key: string) => Promise<unknown>>(),
    set: vi.fn<(key: string, value: unknown) => Promise<void>>(),
    getInitial: vi.fn<(key: string) => unknown>(),
  },
}));

vi.mock('@lingui/core/macro', () => ({
  t: (strings: TemplateStringsArray) => strings.join(''),
}));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => mockWindow,
}));

vi.mock('../../lib/bridge-config', () => ({
  default: mockConfigBridge,
}));

vi.mock('../../lib/player', () => ({
  default: {},
}));

vi.mock('../LibraryAPI', () => ({
  default: {},
}));

import SettingsAPI from '../SettingsAPI';

describe('SettingsAPI setTheme', () => {
  let appliedProperties: Map<string, string>;

  beforeEach(() => {
    appliedProperties = new Map();
    vi.stubGlobal('document', {
      documentElement: {
        style: {
          setProperty: (property: string, value: string) => {
            appliedProperties.set(property, value);
          },
        },
      },
    });
    mockWindow.theme.mockReset();
    mockWindow.setTheme.mockReset();
    mockWindow.setTheme.mockResolvedValue(undefined);
    mockConfigBridge.get.mockReset();
    mockConfigBridge.set.mockReset();
    mockConfigBridge.set.mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  test('setTheme(__system) clears window theme and applies detected system theme', async () => {
    mockWindow.theme.mockResolvedValue('dark');

    await SettingsAPI.setTheme('__system');

    expect(mockConfigBridge.set).toHaveBeenCalledWith('theme', '__system');
    expect(mockWindow.setTheme).toHaveBeenCalledWith(null);
    expect(mockWindow.theme).toHaveBeenCalledTimes(1);
    expect(appliedProperties.get('--color-scheme')).toBe('dark');
    expect(appliedProperties.get('--background')).toBe(
      darkTheme.variables['--background'],
    );
  });

  test('setTheme with explicit theme persists, sets window theme, and applies UI variables without querying window.theme()', async () => {
    await SettingsAPI.setTheme('dark');

    expect(mockConfigBridge.set).toHaveBeenCalledWith('theme', 'dark');
    expect(mockWindow.setTheme).toHaveBeenCalledWith('dark');
    expect(mockWindow.theme).not.toHaveBeenCalled();
    expect(appliedProperties.get('--color-scheme')).toBe('dark');
    expect(appliedProperties.get('--background')).toBe(
      darkTheme.variables['--background'],
    );

    await SettingsAPI.setTheme('light');

    expect(mockConfigBridge.set).toHaveBeenCalledWith('theme', 'light');
    expect(mockWindow.setTheme).toHaveBeenCalledWith('light');
    expect(mockWindow.theme).not.toHaveBeenCalled();
    expect(appliedProperties.get('--color-scheme')).toBe('light');
    expect(appliedProperties.get('--background')).toBe(
      lightTheme.variables['--background'],
    );
  });
});

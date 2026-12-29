import {
  afterEach,
  beforeEach,
  describe,
  expect,
  test,
  vi,
} from 'vite-plus/test';

import {
  listKeyboardSelect,
  listMouseSelect,
  resolveActiveItemID,
} from '../utils-list';

const ITEMS = [{ id: 'a' }, { id: 'b' }, { id: 'c' }, { id: 'd' }];

function makeKeyEvent(
  key: string,
  options: { shiftKey?: boolean; metaKey?: boolean; ctrlKey?: boolean } = {},
): KeyboardEvent {
  return {
    key,
    shiftKey: options.shiftKey ?? false,
    metaKey: options.metaKey ?? false,
    ctrlKey: options.ctrlKey ?? false,
    preventDefault() {},
  } as KeyboardEvent;
}

describe('resolveActiveItemID', () => {
  test('preserves activeID while it remains selected and visible', () => {
    expect(resolveActiveItemID(ITEMS, new Set(['a', 'c']), 'c')).toBe('c');
  });

  test('avoids a dangling active ID when filtering removes it from the list', () => {
    const filtered = [{ id: 'b' }, { id: 'c' }];
    expect(resolveActiveItemID(filtered, new Set(['a', 'c']), 'a')).toBe('c');
  });

  test('ignores a stale activeID after it is deselected', () => {
    expect(resolveActiveItemID(ITEMS, new Set(['b', 'd']), 'a')).toBe('b');
  });

  test('clears active ID when no selected item is visible', () => {
    expect(
      resolveActiveItemID([{ id: 'd' }], new Set(['a', 'b']), 'a'),
    ).toBeNull();
    expect(resolveActiveItemID([], new Set(['a']), 'a')).toBeNull();
    expect(resolveActiveItemID(ITEMS, new Set(), 'a')).toBeNull();
  });
});

describe('listKeyboardSelect', () => {
  test('unmodified ArrowDown follows active item instead of jumping past an upward range selection', () => {
    const [afterEnd, endIdx] = listKeyboardSelect(
      ITEMS,
      new Set(),
      makeKeyEvent('End'),
    );
    expect(endIdx).toBe(3);

    const [afterShiftHome, homeIdx] = listKeyboardSelect(
      ITEMS,
      afterEnd,
      makeKeyEvent('Home', { shiftKey: true }),
      ITEMS[endIdx!].id,
    );
    expect(homeIdx).toBe(0);
    expect([...afterShiftHome]).toEqual(['a', 'b', 'c', 'd']);

    const [afterArrowDown, downIdx] = listKeyboardSelect(
      ITEMS,
      afterShiftHome,
      makeKeyEvent('ArrowDown'),
      ITEMS[homeIdx!].id,
    );
    expect(downIdx).toBe(1);
    expect([...afterArrowDown]).toEqual(['b']);
  });

  test('unmodified ArrowUp follows active item instead of jumping above a downward range selection', () => {
    const [afterHome, homeIdx] = listKeyboardSelect(
      ITEMS,
      new Set(),
      makeKeyEvent('Home'),
    );
    expect(homeIdx).toBe(0);

    const [afterShiftEnd, endIdx] = listKeyboardSelect(
      ITEMS,
      afterHome,
      makeKeyEvent('End', { shiftKey: true }),
      ITEMS[homeIdx!].id,
    );
    expect(endIdx).toBe(3);
    expect([...afterShiftEnd]).toEqual(['a', 'b', 'c', 'd']);

    const [afterArrowUp, upIdx] = listKeyboardSelect(
      ITEMS,
      afterShiftEnd,
      makeKeyEvent('ArrowUp'),
      ITEMS[endIdx!].id,
    );
    expect(upIdx).toBe(2);
    expect([...afterArrowUp]).toEqual(['c']);
  });

  test('Shift+Arrow keeps extending from selection bounds', () => {
    const [downSel, downIdx] = listKeyboardSelect(
      ITEMS,
      new Set(['b', 'c']),
      makeKeyEvent('ArrowDown', { shiftKey: true }),
      'b',
    );
    expect(downIdx).toBe(3);
    expect([...downSel]).toEqual(['b', 'c', 'd']);

    const [upSel, upIdx] = listKeyboardSelect(
      ITEMS,
      new Set(['b', 'c']),
      makeKeyEvent('ArrowUp', { shiftKey: true }),
      'c',
    );
    expect(upIdx).toBe(0);
    expect([...upSel]).toEqual(['a', 'b', 'c']);
  });

  test('does not crash on an empty list', () => {
    const selection = new Set(['a']);
    const [result, idx] = listKeyboardSelect(
      [],
      selection,
      makeKeyEvent('ArrowDown'),
      'a',
    );
    expect(result).toBe(selection);
    expect(idx).toBeNull();
  });
});

function makeMouseEvent(
  options: {
    button?: number;
    shiftKey?: boolean;
    metaKey?: boolean;
    ctrlKey?: boolean;
    altKey?: boolean;
  } = {},
): React.MouseEvent {
  return {
    button: options.button ?? 0,
    shiftKey: options.shiftKey ?? false,
    metaKey: options.metaKey ?? false,
    ctrlKey: options.ctrlKey ?? false,
    altKey: options.altKey ?? false,
  } as React.MouseEvent;
}

describe('listMouseSelect', () => {
  beforeEach(() => {
    vi.stubGlobal('window', { __MUSEEKS_PLATFORM: 'linux' });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  test('selects a single item on standard left click', () => {
    expect([
      ...listMouseSelect(ITEMS, new Set(['a', 'b']), 'c', makeMouseEvent()),
    ]).toStrictEqual(['c']);
  });

  test('toggles items on Ctrl/Cmd click across Linux and macOS', () => {
    const added = listMouseSelect(
      ITEMS,
      new Set(['a']),
      'c',
      makeMouseEvent({ ctrlKey: true }),
    );
    expect([...added]).toStrictEqual(['a', 'c']);

    const removed = listMouseSelect(
      ITEMS,
      added,
      'a',
      makeMouseEvent({ ctrlKey: true }),
    );
    expect([...removed]).toStrictEqual(['c']);

    vi.stubGlobal('window', { __MUSEEKS_PLATFORM: 'macos' });
    const macAdded = listMouseSelect(
      ITEMS,
      new Set(['a']),
      'd',
      makeMouseEvent({ metaKey: true }),
    );
    expect([...macAdded]).toStrictEqual(['a', 'd']);
  });

  test('selects forward and backward ranges on Shift click and single item when empty', () => {
    expect([
      ...listMouseSelect(
        ITEMS,
        new Set(),
        'b',
        makeMouseEvent({ shiftKey: true }),
      ),
    ]).toStrictEqual(['b']);

    expect([
      ...listMouseSelect(
        ITEMS,
        new Set(['b']),
        'd',
        makeMouseEvent({ shiftKey: true }),
      ),
    ]).toStrictEqual(['b', 'c', 'd']);

    expect(
      [
        ...listMouseSelect(
          ITEMS,
          new Set(['c']),
          'a',
          makeMouseEvent({ shiftKey: true }),
        ),
      ].sort(),
    ).toStrictEqual(['a', 'b', 'c']);
  });

  test('right click selects unselected item but preserves existing multi-selection, and non-primary modifier click is a no-op', () => {
    expect([
      ...listMouseSelect(
        ITEMS,
        new Set(['a', 'b']),
        'c',
        makeMouseEvent({ button: 2 }),
      ),
    ]).toStrictEqual(['c']);

    const existing = new Set(['a', 'b']);
    expect(
      listMouseSelect(ITEMS, existing, 'b', makeMouseEvent({ button: 2 })),
    ).toBe(existing);

    expect(
      listMouseSelect(ITEMS, existing, 'c', makeMouseEvent({ metaKey: true })),
    ).toBe(existing);

    vi.stubGlobal('window', { __MUSEEKS_PLATFORM: 'macos' });
    expect(
      listMouseSelect(ITEMS, existing, 'c', makeMouseEvent({ ctrlKey: true })),
    ).toBe(existing);
  });
});

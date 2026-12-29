import { describe, expect, test } from 'vite-plus/test';

import { listKeyboardSelect, resolveActiveItemID } from '../utils-list';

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
  test('returns activeID when it is selected and present in the list', () => {
    expect(resolveActiveItemID(ITEMS, new Set(['a', 'c']), 'c')).toBe('c');
  });

  test('falls back to another selected item still present when activeID is filtered out', () => {
    const filtered = [{ id: 'b' }, { id: 'c' }];
    expect(resolveActiveItemID(filtered, new Set(['a', 'c']), 'a')).toBe('c');
  });

  test('falls back to a visible selected item when activeID is not in selection', () => {
    expect(resolveActiveItemID(ITEMS, new Set(['b', 'd']), 'a')).toBe('b');
  });

  test('returns null when no selected item is present in the list or list is empty', () => {
    expect(
      resolveActiveItemID([{ id: 'd' }], new Set(['a', 'b']), 'a'),
    ).toBeNull();
    expect(resolveActiveItemID([], new Set(['a']), 'a')).toBeNull();
    expect(resolveActiveItemID(ITEMS, new Set(), 'a')).toBeNull();
  });
});

describe('listKeyboardSelect', () => {
  test('End -> Shift+Home -> ArrowDown moves from active item (first) to second item', () => {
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

  test('Home -> Shift+End -> ArrowUp moves from active item (last) to second-to-last item', () => {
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

  test('Shift+ArrowDown and Shift+ArrowUp still extend selection bounds', () => {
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

  test('handles empty list safely', () => {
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

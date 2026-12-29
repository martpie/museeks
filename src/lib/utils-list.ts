import { isAltKey, isCtrlKey, isLeftClick, isRightClick } from './utils-events';

type ListItem = {
  id: string;
};

// Lazy ID -> index cache keyed by array identity (assumes lists are treated as immutable)
const listIndexCache = new WeakMap<readonly ListItem[], Map<string, number>>();

function getIndexById(list: readonly ListItem[]): Map<string, number> {
  let indexById = listIndexCache.get(list);
  if (!indexById) {
    indexById = new Map();
    for (let i = 0; i < list.length; i++) {
      indexById.set(list[i].id, i);
    }
    listIndexCache.set(list, indexById);
  }

  return indexById;
}

function getSelectionBounds(
  list: readonly ListItem[],
  selection: Set<string>,
): [minIndex: number, maxIndex: number] {
  const indexById = getIndexById(list);
  let minIndex = -1;
  let maxIndex = -1;

  for (const id of selection) {
    const idx = indexById.get(id);
    if (idx === undefined) continue;
    if (minIndex === -1 || idx < minIndex) minIndex = idx;
    if (idx > maxIndex) maxIndex = idx;
  }

  return [minIndex, maxIndex];
}

/**
 * Data agnostic super-function able to retrieve the right user-selection based
 * on a list of item, and a *mouse* event. Immutable.
 *  - shift: will select all tracks between last selection and selected item
 *  - cmd/ctrl: will toggle on/off the selected item from the selection
 */
export function listMouseSelect(
  list: Array<ListItem>,
  // The already selected IDs within the list of items
  selection: Set<string>,
  // The ID that was selected for this operation
  selectedID: string,
  // The mouse event
  event: React.MouseEvent,
): Set<string> {
  const isSelectable = !selection.has(selectedID);

  // Shortcut in case nothing needs to be changed
  if (!isSelectable && !event.metaKey && !event.ctrlKey && !event.shiftKey) {
    return selection;
  }

  const ctrlKey = isCtrlKey(event);
  const altKey = isAltKey(event);
  const shiftKey = event.shiftKey;

  if (isLeftClick(event) || (isRightClick(event) && isSelectable)) {
    if (ctrlKey) {
      // Scenario 1. Add or remove single item via CMD/CTRL
      if (selection.has(selectedID)) {
        selection.delete(selectedID);
        return new Set(selection);
      }

      selection.add(selectedID);
      return new Set(selection);
    }

    // Scenario 2. Multi-select range
    if (shiftKey) {
      if (selection.size === 0) {
        return new Set([selectedID]);
      }

      const [selectedMinIndex, selectedMaxIndex] = getSelectionBounds(
        list,
        selection,
      );
      const clickedIndex = getIndexById(list).get(selectedID);

      // type check, should not happen but still
      if (
        selectedMinIndex === -1 ||
        selectedMaxIndex === -1 ||
        clickedIndex === undefined
      ) {
        return selection;
      }

      // now, return all the IDs of all the indices between "min/max" and "clicked"
      const newSelection = new Set(selection);
      const min = Math.min(clickedIndex, selectedMinIndex);
      const max = Math.max(clickedIndex, selectedMaxIndex);

      for (let i = min; i <= max; i++) {
        newSelection.add(list[i].id);
      }

      return newSelection;
    }

    if (!altKey) {
      // Scenario 3. Just standard click
      return new Set([selectedID]);
    }
  }

  // Otherwise, nothing to be done
  return selection;
}

/**
 * Selection persists across search filtering, so `activeID` (or earlier entries
 * in `selection`) can disappear from `list`. Validating membership prevents a
 * dangling `aria-activedescendant` and keeps `Enter` from passing an absent ID
 * to `player.start`.
 */
export function resolveActiveItemID(
  list: readonly ListItem[],
  selection: Set<string>,
  activeID: string | null,
): string | null {
  if (selection.size === 0 || list.length === 0) {
    return null;
  }

  const indexById = getIndexById(list);

  if (activeID != null && selection.has(activeID) && indexById.has(activeID)) {
    return activeID;
  }

  for (const id of selection) {
    if (indexById.has(id)) {
      return id;
    }
  }

  return null;
}

/**
 * Data agnostic super-function able to retrieve the right user-selection based
 * on a list of item, and a * keyboard * event. Immutable.
 *  - shift: will progressively add tracks to the selection as they key event is
 *           triggered.
 */
export function listKeyboardSelect(
  list: Array<ListItem>,
  // The already selected IDs within the list of items
  selection: Set<string>,
  // The keyboard event
  event: KeyboardEvent,
  // Unmodified arrows step from the announced active item rather than selection
  // bounds so upward range selection (e.g. End -> Shift+Home) + ArrowDown stays
  // near the top instead of jumping to the end of the selection
  activeID: string | null = null,
): [Set<string>, scrollIndex: number | null] {
  if (list.length === 0) {
    return [selection, null];
  }

  const activeIndex =
    activeID != null && selection.has(activeID)
      ? (getIndexById(list).get(activeID) ?? -1)
      : -1;

  switch (event.key) {
    case 'a':
      if (isCtrlKey(event)) {
        event.preventDefault();
        // Select all tracks
        return [new Set(list.map((track) => track.id)), null];
      }
      break;

    case 'ArrowUp': {
      event.preventDefault();
      const baseIndex =
        !event.shiftKey && activeIndex !== -1
          ? activeIndex
          : getSelectionBounds(list, selection)[0];

      const addedIndex = baseIndex === -1 ? 0 : Math.max(0, baseIndex - 1);

      // Add to the selection if shift key is pressed
      const newSelected = event.shiftKey
        ? new Set([list[addedIndex].id, ...selection])
        : new Set([list[addedIndex].id]);

      return [newSelected, addedIndex];
    }

    case 'ArrowDown': {
      event.preventDefault();
      const baseIndex =
        !event.shiftKey && activeIndex !== -1
          ? activeIndex
          : getSelectionBounds(list, selection)[1];

      const addedIndex = Math.min(list.length - 1, baseIndex + 1);

      // Add to the selection if shift key is pressed
      const newSelected = event.shiftKey
        ? new Set([...selection, list[addedIndex].id])
        : new Set([list[addedIndex].id]);

      return [newSelected, addedIndex];
    }

    case 'Home': {
      event.preventDefault();
      const addedIndex = 0;

      if (event.shiftKey) {
        const [firstSelectedTrackIndex] = getSelectionBounds(list, selection);
        if (firstSelectedTrackIndex !== -1) {
          const range = list
            .slice(0, firstSelectedTrackIndex + 1)
            .map((item) => item.id);
          return [new Set([...range, ...selection]), addedIndex];
        }
      }

      return [new Set([list[addedIndex].id]), addedIndex];
    }

    case 'End': {
      event.preventDefault();
      const addedIndex = list.length - 1;

      if (event.shiftKey) {
        const [, lastSelectedTrackIndex] = getSelectionBounds(list, selection);
        if (lastSelectedTrackIndex !== -1) {
          const range = list
            .slice(lastSelectedTrackIndex, list.length)
            .map((item) => item.id);
          return [new Set([...selection, ...range]), addedIndex];
        }
      }

      return [new Set([list[addedIndex].id]), addedIndex];
    }
  }

  return [selection, null];
}

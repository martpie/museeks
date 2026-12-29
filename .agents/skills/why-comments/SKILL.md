---
name: why-comments
description: Write comments, docstrings, and test names that capture invariants and failure modes. Load when adding or editing code comments, docstrings, or unit/E2E test descriptions.
---

# Why Comments

Comments and test descriptions exist so future readers — human or agent — understand **why** code must behave this way and **what breaks** if it changes. The code itself already says what it does; prose earns its place only by carrying context the code cannot.

## Code comments & docstrings

- Record the **cause**: the external constraint, OS/browser/WebView quirk, ARIA requirement, ordering dependency, or cross-file coupling forcing the implementation.
- Record the **failure mode**: what user-visible bug or subtle regression happens if someone simplifies or removes this block.
- Skip comments when names and types already state the full intent.

```ts
// Weak: narrates the code
// Check if target is inside a button or input and return early
if (target.closest('button, a, input, select, textarea') !== null) {
  return;
}

// Strong: explains the coupling and failure mode
// Keybinding listens on containerRef above the listbox, and PlayingIndicator is
// a mouse-focusable <button tabIndex={-1}> inside rows; without this guard,
// pressing Enter on it restarts playback instead of toggling play/pause.
if (target.closest('button, a, input, select, textarea') !== null) {
  return;
}
```

## Test names & inline test comments

- Name `describe` and `test` blocks after the **invariant or regression** being guarded, not the keystroke sequence or implementation steps.
- Keep inline test comments for non-obvious setup or the specific bug each section guards; drop numbered step narration.

```ts
// Weak: play-by-play of inputs
test('End -> Shift+Home -> ArrowDown moves from first to second item', ...);

// Strong: names the invariant / failure mode
test('unmodified ArrowDown follows active item instead of jumping past an upward range selection', ...);
```

## Check before finishing

Re-read every comment, docstring, and test name in the diff:

1. Delete any comment that merely restates the line below it.
2. Verify every remaining comment and test name answers _why this exists_ or _what breaks without it_.

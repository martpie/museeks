---
name: why-comments
description: Write and preserve comments, docstrings, and test names that capture invariants and failure modes. Load when adding, editing, removing, or refactoring code that has comments, docstrings, or unit/E2E test descriptions. For test assertion patterns (behavioral vs wiring), also load behavioral-testing.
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

## Preserving comments during refactoring

**First: check your scope.** Are you refactoring code that needed to be touched for the task at hand? If you're fixing a bug, don't also rewrite adjacent functions, remove comments, or restructure code "while you're here." See the **Scope Discipline** section in `AGENTS.md`. Most comment loss happens because agents expand scope beyond the original task.

**Never remove existing comments or docstrings as part of a refactoring unless you are replacing them with equivalent or better documentation.** This applies especially when:

- **Moving code between files** (e.g., from `plugins/` to `libs/`): move the comments too. They document the code, not the file.
- **Rewriting a function body**: preserve doc comments on the function signature and any inline comments explaining *why* the old approach was chosen.
- **Simplifying logic**: comments explaining platform quirks, historical decisions, links to upstream issues, and "this looks wrong but is intentional" notes are **load-bearing institutional knowledge**. Their removal silently loses context that took significant effort to acquire.

### Comments that must be preserved

- Platform-specific behavior notes (OS/browser/WebView quirks)
- Links to upstream issues, RFCs, or documentation explaining a workaround
- Comments starting with "NOTICE", "WARNING", "HACK", "TODO", "IMPROVE ME" — these flag known trade-offs
- Comments explaining why a simpler/obvious approach was *not* taken
- Doc comments on public API functions (they form the module's documentation)

### Comments that can be removed

- Comments that merely narrate what the next line does (the code already says this)
- Comments that are rendered false by the refactoring (update them instead of deleting)
- Redundant doc comments on trivial getters/setters where the name is self-explanatory

### When in doubt, keep it

Removing a useful comment is **irreversible information loss**. Adding a redundant comment is a minor style issue. Err on the side of preservation. If you believe a comment is wrong or outdated, update it — don't delete it.

## Test names & inline test comments

- Name `describe` and `test` blocks after the **invariant or regression** being guarded, not the keystroke sequence or implementation steps.
- Keep inline test comments for non-obvious setup or the specific bug each section guards; drop numbered step narration.
- For assertion patterns (behavioral vs wiring tests), see `.agents/skills/behavioral-testing/SKILL.md`.

```ts
// Weak: play-by-play of inputs
test('End -> Shift+Home -> ArrowDown moves from first to second item', ...);

// Strong: names the invariant / failure mode
test('unmodified ArrowDown follows active item instead of jumping past an upward range selection', ...);
```

## Check before finishing

Re-read every comment, docstring, and test name in the diff — including **removed** lines:

1. For each **removed** comment: verify it merely narrated the code, or that an equivalent replacement exists. If it carried context (platform quirks, issue links, "why not X" reasoning), restore it or replace it with updated documentation.
2. For each **remaining** comment: verify it answers _why this exists_ or _what breaks without it_.
3. Delete any comment that merely restates the line below it — but only if no context would be lost.

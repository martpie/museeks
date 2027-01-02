---
name: behavioral-testing
description: Write E2E and integration tests that assert observable behavior rather than internal implementation details. Load when writing or reviewing test files (*.test.ts, *.test-e2e.tsx, Rust #[test]/#[tokio::test]).
---

# Behavioral Testing

Tests should verify **what the user sees and experiences**, not **how the code achieves it**. A behavioral test survives refactoring; a wiring test breaks when internals change even if behavior is identical.

## The core principle

> Assert on observable outcomes (DOM state, persisted data, emitted events), not internal calls.

If a test reaches into a singleton, spies on a function, or checks `mock.calls`, it's probably testing wiring. If it queries the DOM, checks persisted state through the public API, or verifies emitted events, it's probably behavioral.

## Anti-patterns and alternatives

### ❌ Direct internal state access

```ts
// Anti-pattern: reaches into the player singleton
const { default: player } = await import('../lib/player');
expect(player.getQueueOrigin()).toEqual({ type: 'file_associations' });
expect(player.getQueue().map((t) => t.id)).toEqual(['ext-1']);
expect(player.getCurrentTime()).toBeLessThan(1);
expect(player.getPlaybackRate()).toBe(2);
expect(player.isMuted()).toBe(true);
```

```ts
// Behavioral: assert what the user sees
await expect.element(page.getByRole('banner').getByText('Opened From OS')).toBeVisible();
await expect.element(page.getByRole('banner')).toMatchTextContent('00:10');
await expect.element(page.getByLabelText('Playback rate')).toHaveValue(2);
await expect.element(volumeSlider).toHaveAttribute('aria-valuenow', '0.8');

// For queue origin: assert navigation behavior, not internal state
await userEvent.keyboard('{Control>}t{/Control}');
await expect.element(page.getByRole('button', { name: 'Scan' })).toBeInTheDocument();
// ^ If origin were wrong, Ctrl+T would navigate away from Settings
```

### ❌ Spy + mock.calls assertions

```ts
// Anti-pattern: verifies a function was called with specific args
const updateSpy = vi.spyOn(DatabaseBridge, 'updateTrack');
await page.getByRole('button', { name: 'Save' }).click();
await expect.poll(() => updateSpy.mock.calls.length).toBe(1);
expect(updateSpy.mock.calls[0][0].year).toBe(1999);
```

```ts
// Behavioral: use a stateful mock, re-navigate, check persisted values
await page.getByLabelText('Year').fill('1999');
await page.getByRole('button', { name: 'Save' }).click();
window.location.hash = '#/library';
window.location.hash = `#/tracks/${track.id}`;
await expect.element(page.getByLabelText('Year')).toHaveValue(1999);
// ^ The mock bridge persists updates; re-navigation proves the full round-trip
```

### ❌ Direct API calls instead of UI interactions

```ts
// Anti-pattern: bypasses the UI to manipulate state
player.addToQueue([track]);
player.setQueue([a, b, c]);
player.addNextInQueue([track]);
player.toggleMute();
```

```ts
// Behavioral: use the same UI interactions a user would
await getTrackByName(/Whiskey Blues/).click({ button: 'right' });
await triggerContextMenuItem('Add to queue');
// Then assert via the queue dialog:
await page.getByRole('button', { name: 'Queue', exact: true }).click();
await expect.element(queueDialog.getByText('Whiskey Blues')).toBeVisible();
```

### ❌ Captured call arrays

```ts
// Anti-pattern: records internal IPC calls for later assertion
const defaultViewCalls: unknown[] = [];
setTauriInvokeHandler('plugin:default-view|set', (args) => {
  defaultViewCalls.push(args);
});
// ... later:
expect(defaultViewCalls[0]).toEqual({ defaultView: 'Artists' });
```

```ts
// Behavioral: assert on UI state that reflects the setting
const defaultViewSelect = page.getByRole('combobox', { name: 'Default view' });
await defaultViewSelect.selectOptions('Artists');
await expect.element(defaultViewSelect).toHaveValue('Artists');
```

## Acceptable exceptions

Some internal access is unavoidable in a test environment. When used, **add a comment explaining why**:

| Exception | When acceptable |
|---|---|
| `player.setCurrentTime(9999)` | Simulating natural track end — mock audio doesn't advance time |
| `player.emit('error', ...)` | Simulating playback errors — mock audio can't produce real errors |
| `setTauriInvokeHandler` for native dialogs | OS dialogs can't be triggered via DOM events |
| `setTauriInvokeHandler` for window focus | OS window state can't be controlled via DOM |
| `vi.spyOn` for **setup** | Injecting test data (e.g., `mockResolvedValue`) — never for assertions |
| `getLastContextMenuItems()` | Verifying native context menu content — no DOM equivalent exists |
| `emitTauriEvent()` | Simulating IPC events from the Rust backend |

## Stateful mocks over bare spies

Prefer mocks that simulate real system behavior:

```ts
// Weak: bare mock that returns but doesn't persist
async updateTrack(track: Track): Promise<Track> {
  return track;  // Nothing is saved!
}

// Strong: stateful mock that persists (enables round-trip testing)
async updateTrack(track: Track): Promise<Track> {
  tracks = tracks.map((t) => (t.id === track.id ? { ...track } : t));
  return { ...track };
}
```

With a stateful mock, tests can verify the full cycle: **edit → save → re-navigate → assert persisted value**. This catches real bugs (e.g., form not saving, loader not refreshing) that spy-based tests miss.

## Rust tests

Rust tests against `DB` (in-memory SQLite) are inherently behavioral — they exercise real SQL queries and real data. The key principles:

- Test **observable outcomes** (rows inserted, playlists pruned, order preserved)
- Don't test **implementation details** (number of queries executed, internal cache state)
- Use descriptive test names that state the invariant: `test_remove_tracks_handles_empty_list_and_prunes_playlists` not `test_remove_tracks`

## Check before finishing

For every test in your diff, ask:

1. **Does every assertion query the DOM, check persisted state via public API, or verify an emitted event?** If any assertion reaches into a singleton or checks `mock.calls`, rewrite it.
2. **Would this test break if we swapped the UI library or renamed an internal method?** If yes, it's testing wiring.
3. **Does the test name describe the user-visible invariant?** Not the implementation steps.
4. **Are there comments explaining any necessary internal access?** (See acceptable exceptions above.)
5. **Could a stateful mock replace a bare spy?** If the mock doesn't persist state, round-trip testing is impossible.

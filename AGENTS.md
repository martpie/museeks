# AGENTS.md - Museeks

Museeks is a desktop music player built with Tauri v2, React 19, and Rust. It prioritizes clean UX and simplicity over customization or niche features.

## Tooling & Verification

This repo uses **Vite+** (`vp`) as its unified JS/TS toolchain (package manager, Vite, Vitest, Oxlint, Oxfmt).

```bash
vp install                    # Install dependencies
vp run tauri dev              # Run Vite + Tauri with hot reload
vp run tauri build            # Build platform binaries
vp build                      # Build frontend (also regenerates src/generated/route-tree.ts)
vp check                      # Format (Oxfmt), lint, and type-check (Oxlint --type-aware)
vp test --browser.headless    # Run unit (*.test.ts) + headless Playwright E2E (*.test-e2e.ts{,x})
vp test --project unit        # Run unit tests only
vp run gen:types              # Run Rust tests and regenerate ts-rs types in src/generated/
vp run gen:translations       # Extract Lingui i18n strings to src/translations/*.po
vp run clippy                 # Rust linting
```

**Vite+ pitfalls:**

- Use `vp` instead of `pnpm`, `npm`, `npx`, or `tsc` directly (`vp dlx` for one-off binaries).
- Use `vp test` and `vp lint` (not `vp vitest` or `vp oxlint`). Use `vp run <script>` for `package.json` scripts.
- Import build/test utilities from `vite-plus` and `vite-plus/test` rather than installing `vite` or `vitest` directly.

**Before finishing a task (matches CI):**

- Frontend changes: `vp check` and `vp test --browser.headless` pass; run `vp build` if routes changed, and `vp run gen:translations` if user-facing strings changed.
- Backend changes: `vp run gen:types` (which runs `cargo test`) passes, and any updated `src/generated/` output is kept in sync; `vp run clippy` is clean.

## Testing

- **Test behavior, not wiring.** Assert on observable outcomes (DOM state, persisted data, emitted events), not internal calls. A good test survives swapping modules or UI libraries — if it breaks on refactor, it was testing implementation.
- **Prefer stateful mocks** that simulate real system behavior (e.g., a config store that persists across calls) over bare `vi.fn()` + `toHaveBeenCalledWith`.
- See `.agents/skills/behavioral-testing/SKILL.md` for detailed guidance with anti-pattern examples.

### Anti-patterns to avoid in E2E tests

These patterns test implementation details instead of user-visible behavior. They break on refactoring and don't catch real regressions:

| ❌ Anti-pattern | ✅ Behavioral alternative |
|---|---|
| `player.getQueueOrigin()` | Navigate and assert the UI doesn't redirect unexpectedly |
| `player.getQueue()` / `player.getQueueCursor()` | Open the queue dialog and assert visible tracks |
| `player.getCurrentTime()` | Assert the banner time display (e.g. `00:10`) |
| `player.getPlaybackRate()` | Assert the settings input value |
| `player.isMuted()` / `player.getVolume()` | Assert the slider's `aria-valuenow` attribute |
| `vi.spyOn(bridge, 'method')` + `mock.calls[0][0]` | Use a stateful mock, re-navigate, assert persisted values in the UI |
| `player.addToQueue()` / `player.setQueue()` direct calls | Use UI context menu ("Add to queue", "Play next") |
| Captured call arrays (`calls.push(...)`) | Assert on UI state (checkbox checked, combobox value) |

**Acceptable exceptions** (with a comment explaining why):
- `player.setCurrentTime(9999)` to simulate natural track end (mock audio doesn't advance)
- `player.emit('error', ...)` when mock audio can't produce real errors
- `setTauriInvokeHandler` for native dialogs/OS integration that can't be triggered via DOM
- `vi.spyOn` for **setup** (injecting test data), never for **assertions** (checking `mock.calls`)

## Frontend Conventions

- **IPC boundary**: Route all Tauri `invoke` calls through `src/lib/bridge-*.ts` helpers rather than calling `invoke` directly in components.
- **Component layers**: Keep `src/elements/` business-agnostic UI primitives; put feature and domain logic in `src/components/`, `src/routes/`, and `src/api/`.
- **State**: Prefer URL state (TanStack Router) for navigation/view state, TanStack Query (`src/lib/queries.ts`) for backend/IPC data, and Zustand (`src/lib/store.ts`) only for transient global UI state.
- **Audio player**: `src/lib/player.ts` is a side-effect-heavy singleton `EventEmitter` — modify with care.
- **React Compiler**: Enabled in `vite.config.ts`; skip manual `useMemo`/`useCallback` unless profiling shows a need.
- **Styling & i18n**: Use StyleX for styles and Lingui macros for user-facing strings.
- **Co-location**: Keep logic for a business concern in one file rather than splitting it across many small files.
- **Generated files**: `src/generated/` (`route-tree.ts`, `typings.ts`) is committed and auto-generated — regenerate via `vp build` or `vp run gen:types` instead of editing by hand.

## Backend Conventions (Rust / Tauri)

- **Layout**: Put Tauri commands and desktop integrations (file associations, sleep blocker, menus, etc.) in `src-tauri/src/plugins/`; put core domain/database logic in `src-tauri/src/libs/`.
- **Adding Tauri commands**: Register every new command in `src-tauri/build.rs` and allow it in `src-tauri/capabilities/main.json`.
- **SQLite migrations**: Existing files in `src-tauri/src/migrations/` are frozen — add a new migration file instead of editing past ones. Prefer `DEFAULT` column values over backfills (users rescan their library).

## Scope Discipline

**Make the smallest change that solves the problem.** Agents tend to over-refactor — touching code adjacent to the fix "while we're here." This causes review fatigue, introduces regressions, and destroys context.

- **Fix the bug, nothing else.** If a PR fixes a playback bug, it should not also rewrite `get_tracks`, restructure queue management, or remove doc comments. Those are separate concerns.
- **Don't clean up while fixing.** Comment removal, renaming, reformatting, and restructuring are independent changes. They deserve their own PRs, not to be bundled with bug fixes.
- **If you notice something improvable, note it — don't change it.** Mention it in the PR description or create an issue. Let the maintainer decide if it's worth addressing.
- **One PR = one concern.** Bug fixes, refactoring, and cleanup should be separate PRs. This makes review faster, reverts cleaner, and history more useful.
- **Resist the urge to "improve" code you're touching.** If the code works and isn't part of the bug, leave it alone — even if you would have written it differently.

## Preserving Documentation During Refactoring

- **Never remove existing doc comments or explanatory comments during refactoring** unless replacing them with equivalent or better documentation. When moving code between files, move the comments too.
- **Platform-specific notes, upstream issue links, and "why not the obvious approach" comments are load-bearing institutional knowledge.** Their removal silently loses context that took significant effort to acquire. If a comment is outdated, update it — don't delete it.
- See `.agents/skills/why-comments/SKILL.md` for detailed guidance on writing and preserving comments.

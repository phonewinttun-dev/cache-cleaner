# Research & Design Decisions: Antigravity-Focused Dual-Target Cache Cleaner

## Decision 1: Target Switching UI Control
- **Decision**: Use a WinUI 3 `SelectorBar` at the top of the dashboard (above the `InfoBar`) with two `SelectorBarItem` entries: **Antigravity** (first, `IsSelected="True"` by default) and **Codex** (second).
- **Rationale**: `SelectorBar` is a native WinUI 3 control included in Windows App SDK `2.1.3` that provides clear, accessible segmented switching without third-party dependencies. Placing Antigravity first and selected by default makes Antigravity the primary focus while keeping Codex one click away.
- **Alternatives considered**:
  - *Single combined list of 6 categories*: Rejected because process guards and protected-data notices differ per application, and mixing targets risks confusing the user about which app must be closed before cleanup.
  - *ComboBox*: Rejected because it hides the secondary target and feels less immediate than a two-option `SelectorBar`.

## Decision 2: Antigravity Cache Categories & Protected Data Boundaries
- **Decision**: Group Antigravity caches into three selectable categories:
  1. `AntigravityDesktop` (**Desktop cache**): `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache` (plus any `.old-YYYYMMDD-HHmmss-fff` timestamped backups) under `%APPDATA%\Antigravity`.
  2. `AntigravityApp` (**App & extension cache**): `CachedData`, `CachedExtensionVSIXs`, `logs` under `%APPDATA%\Antigravity`.
  3. `AntigravityAgent` (**Agent runtime cache**): `cache`, `crashes`, `browser_recordings` under `%USERPROFILE%\.gemini\antigravity`.
- **Rationale**: Grouping into three clear categories mirrors the 3-row structure of the existing Codex dashboard, keeps the UI uncluttered, and gives users granular control (e.g., clearing ~400 MB of Electron caches without necessarily clearing `CachedExtensionVSIXs`). Protected directories (`conversations`, `brain`, `knowledge`, `User`, `Local Storage`, `Session Storage`, `Preferences`, `mcp_config.json`, etc.) are never enumerated.
- **Alternatives considered**:
  - *Exposing every folder as its own checkbox*: Rejected as noisy and unnecessary.

## Decision 3: Target-Scoped Running Process Guard
- **Decision**: Replace `CodexIsRunning()` with `IsTargetRunning(CacheTarget target)`:
  - For `CacheTarget.Antigravity`: checks for process names `Antigravity` or `language_server` (case-insensitive).
  - For `CacheTarget.Codex`: checks for process names `codex`, `codex-app-server`, or `codex-cli` (case-insensitive).
- **Rationale**: Observed running processes on Windows for Antigravity are `Antigravity` and `language_server`. Checking only the active target's processes avoids blocking Codex cleanup when Antigravity is open, and vice versa.
- **Alternatives considered**:
  - *Blocking on both apps regardless of active target*: Rejected because users running Antigravity should still be able to clean Codex caches without closing Antigravity.

## Decision 4: Target Switch State Management
- **Decision**: Switching `SelectorBar` selection resets the current `scan` (`hasScan = false`), updates the header subtitle, protected-data notice, and status `InfoBar` to reflect the newly selected target, and re-renders the category list. Switching is disabled while a scan or cleanup operation is in progress (`SetBusy(true)`).
- **Rationale**: Prevents stale scan results from one target being displayed or deleted under another target's context.

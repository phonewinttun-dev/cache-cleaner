# Data Model: Antigravity-Focused Dual-Target Cache Cleaner

## Enums

### `CacheTarget`
Identifies the application ecosystem being inspected or cleaned:
- `Antigravity` — Primary/default target.
- `Codex` — Secondary target.

### `CacheKind`
Identifies the rebuildable cache category of a scanned file:
- **Antigravity kinds**:
  - `AntigravityDesktop` — `%APPDATA%\Antigravity` subfolders: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, and matching `.old-YYYYMMDD-HHmmss-fff` backups.
  - `AntigravityApp` — `%APPDATA%\Antigravity` subfolders: `CachedData`, `CachedExtensionVSIXs`, `logs`.
  - `AntigravityAgent` — `%USERPROFILE%\.gemini\antigravity` subfolders: `cache`, `crashes`, `browser_recordings`.
- **Codex kinds** (preserved):
  - `Desktop` — Codex roaming profile subfolders: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`.
  - `Backups` — Codex roaming profile `.old-YYYYMMDD-HHmmss-fff` backup folders.
  - `Models` — `models_cache.json` inside `CODEX_HOME` or `%USERPROFILE%\.codex`.

## Records

### `CacheFile`
Represents a single scanned file eligible for deletion:
- `Kind` (`CacheKind`): Category membership.
- `Path` (`string`): Full physical file path.
- `Bytes` (`long`): Logical file size in bytes at scan time.
- `Created` (`DateTime`): `CreationTimeUtc` at scan time.
- `Modified` (`DateTime`): `LastWriteTimeUtc` at scan time.

### `ScanResult`
Represents the output of a scan pass:
- `Files` (`List<CacheFile>`): Discovered cache files.
- `Skipped` (`List<string>`): Paths skipped due to reparse points (`IOException`) or access restrictions (`UnauthorizedAccessException`).

## UI Metadata

### `CategoryDescriptor` (internal tuple/record in `MainWindow`)
Maps each `CacheTarget` to its display categories:
- `Target` (`CacheTarget`)
- `Kind` (`CacheKind`)
- `Title` (`string`)
- `Description` (`string`)

### State Transitions (`MainWindow`)
1. **Initial / Target Switched**: `hasScan = false`, `scan = empty`, `Total = "—"`, `ReviewButton.IsEnabled = false`.
2. **Scanning**: `SetBusy(true)` disables scan button, target selector, and category checkboxes while `Task.Run` executes `CacheScanner.ScanAntigravity(...)` or `CacheScanner.ScanCodex(...)`.
3. **Scanned**: `hasScan = true`, metrics populated, checkboxes enabled for categories with `files.Length > 0`.
4. **Clearing**: `SetBusy(true)`, `IsTargetRunning(activeTarget)` checked first; if running, abort with warning; otherwise delete matching `CacheFile` entries and reset to `hasScan = false` with summary `InfoBar`.

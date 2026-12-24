# Data Model: Expanded Cache Cleaner

**Feature**: `002-expanded-cache-cleaner` | **Date**: 2026-12-25

## Enums

### `CacheTarget`
Top-level cleanup domain selectable in the dashboard `SelectorBar`:
- `Antigravity` (default/primary) — requires process check (`IsTargetRunning`)
- `Codex` (secondary) — requires process check (`IsTargetRunning`)
- `System` (**System & Temp**) — no global process block; skips locked/in-use files gracefully
- `Developer` (**Dev Caches**) — no global process block; skips locked/in-use files gracefully

### `CacheKind`
Selectable category identifier within a target:

| Target | `CacheKind` | Display Title | Caution? | Sources |
|---|---|---|---|---|
| `Antigravity` | `AntigravityDesktop` | Desktop & webview cache | No | `%APPDATA%\Antigravity`: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `.old-*` backups, `GrShaderCache`, `ShaderCache`; `%APPDATA%\Antigravity\Partitions\*`: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `Shared Dictionary` |
| `Antigravity` | `AntigravityApp` | App, extension & crash cache | No | `%APPDATA%\Antigravity`: `CachedData`, `CachedExtensionVSIXs`, `logs`, `Crashpad` |
| `Antigravity` | `AntigravityAgent` | Agent runtime cache | No | `%USERPROFILE%\.gemini\antigravity`: `cache`, `crashes`, `browser_recordings`, `log` |
| `Antigravity` | `AntigravityWorktrees` | Agent worktrees | **Yes** | `%USERPROFILE%\.gemini\antigravity\worktrees` |
| `Antigravity` | `AntigravityIndexedDb` | Webview IndexedDB | **Yes** | `%APPDATA%\Antigravity\Partitions\*\IndexedDB` |
| `Codex` | `Desktop` | Desktop cache | No | `%APPDATA%\Codex` (+ Store profile): `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache` |
| `Codex` | `Backups` | Previous cache copies | No | Timestamped `.old-YYYYMMDD-HHmmss-fff` folders |
| `Codex` | `Models` | Model catalog | No | `CODEX_HOME/models_cache.json` or `.codex/models_cache.json` |
| `System` | `SystemUserTemp` | User temp files | No | `%TEMP%` |
| `System` | `SystemWindowsTemp` | Windows temp files | No | `C:\Windows\Temp` (best-effort without elevation) |
| `System` | `SystemWindowsUpdate` | Windows Update download cache | No | `C:\Windows\SoftwareDistribution\Download` (best-effort) |
| `System` | `SystemCrashAndWer` | Crash dumps & error reports | No | `%LOCALAPPDATA%\CrashDumps`, `C:\Windows\Minidump`, `C:\ProgramData\Microsoft\Windows\WER` |
| `System` | `SystemRecycleBin` | Recycle Bin (`C:` & `D:`) | **Yes** | Windows Shell Recycle Bin across `C:\` and `D:\` (when present) via `SHQueryRecycleBinW` / `SHEmptyRecycleBinW` |
| `Developer` | `DevNuGet` | NuGet package caches | No | `%USERPROFILE%\.nuget\packages`, `%LOCALAPPDATA%\NuGet\v3-cache`, `%TEMP%\NuGetScratch` |
| `Developer` | `DevNpm` | npm cache | No | `%LOCALAPPDATA%\npm-cache`, `%APPDATA%\npm-cache` |
| `Developer` | `DevGradle` | Gradle caches | No | `%USERPROFILE%\.gradle\caches` |
| `Developer` | `DevMaven` | Maven repository | No | `%USERPROFILE%\.m2\repository` |
| `Developer` | `DevPip` | pip cache | No | `%LOCALAPPDATA%\pip\Cache` |

## Records & Value Objects

### `CacheFile`
Represents a single scanned physical file (unchanged core fields + `RootPath` for safe empty-directory pruning):
- `Kind` (`CacheKind`)
- `Path` (`string`) — full physical path
- `RootPath` (`string`) — the scan root boundary that empty-directory pruning must never delete
- `Bytes` (`long`) — logical file size (`FileInfo.Length`)
- `Created` (`DateTime`) — UTC creation timestamp (TOCTOU verification)
- `Modified` (`DateTime`) — UTC last-write timestamp (TOCTOU verification & file review display)

### `RecycleBinStats`
Represents queried Recycle Bin state (separate from file-based entries because Recycle Bin uses Shell APIs):
- `ItemCount` (`long`)
- `Bytes` (`long`)

### `ScanResult`
- `Files` (`List<CacheFile>`)
- `Skipped` (`List<string>`) — linked or inaccessible paths skipped during scan
- `RecycleBin` (`RecycleBinStats?`) — populated only for `CacheTarget.System`

### `OperationProgress`
Throttled progress snapshot reported during scan or delete:
- `Phase` (`string`) — e.g. `"Scanning"`, `"Deleting"`, `"Pruning empty folders"`
- `ProcessedItems` (`int`)
- `TotalItems` (`int`) — `0` when indeterminate (during scan)
- `BytesProcessed` (`long`)

### `CleanupOutcome`
Returned by cleanup execution:
- `TargetRunning` (`bool`) — true if blocked by `IsTargetRunning` (Antigravity/Codex only)
- `Cancelled` (`bool`)
- `RemovedFiles` (`int`)
- `RemovedBytes` (`long`)
- `SkippedFiles` (`int`)
- `SkippedBytes` (`long`)
- `PrunedDirectories` (`int`)
- `RecycleBinEmptied` (`bool`)

### `DriveSpaceInfo`
Snapshot of `C:` drive storage:
- `DriveName` (`string`, e.g. `"C:\\"`)
- `TotalBytes` (`long`)
- `FreeBytes` (`long`)
- `UsedBytes` (`long`, computed `TotalBytes - FreeBytes`)
- `UsedPercent` (`double`, `0..100`)

### `CategoryDescriptor` (UI metadata in `MainWindow`)
- `Target` (`CacheTarget`)
- `Kind` (`CacheKind`)
- `Title` (`string`)
- `Description` (`string`)
- `Warning` (`string`) — tailored pre-deletion safety warning shown in the review confirmation dialog
- `IsCaution` (`bool`) — displays an explicit caution badge on the category row (`Agent worktrees`, `Webview IndexedDB`, `Recycle Bin`)

## State Transitions

```mermaid
stateDiagram-v2
    [*] --> Idle: App Launch (Load C: Drive Space)
    Idle --> Scanning: Scan Clicked
    Scanning --> Scanned: Complete
    Scanning --> Idle: Cancelled / Error
    Scanned --> InspectingCategory: Inspect Files Clicked (Read-Only Dialog)
    InspectingCategory --> Scanned: Close Dialog
    Scanned --> ConfirmingCleanup: Review Cleanup Clicked
    ConfirmingCleanup --> Scanned: Cancel Dialog
    ConfirmingCleanup --> Cleaning: Confirm Clear
    Cleaning --> PostCleanup: Complete / Cancelled (Refresh C: Drive Space + Freed Delta)
    PostCleanup --> Scanning: Scan Again
    Scanned --> Idle: Switch Target Tab (Reset State)
```

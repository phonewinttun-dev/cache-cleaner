# Phase 0 Research: Reorder Cleanup Tabs, Full-Path Link Safety & Cross-Device Windows Discovery

**Feature**: `004-reorder-tabs-symlink-fix`
**Date**: 2026-12-28

## Research Decisions

### 1. Full-Path TOCTOU Symlink/Junction Protection in Batch Deletion
- **Decision**: Verify the full path ancestry (`EnsurePhysicalPath(entry.Path)`) immediately before modifying attributes or deleting each file inside `DeleteVerifiedFile`, and remove the root-only `verifiedRoots`/`failedRoots` cache in `DeleteBatch`. Also verify `EnsurePhysicalPath(dir)` inside `PruneEmptyDirectories` before removing any empty subdirectory.
- **Rationale**: Previously, `DeleteBatch` checked `EnsurePhysicalPath` only on `entry.RootPath` (once per root) and relied on `DeleteVerifiedFile` checking `ReparsePoint` on the leaf file alone. Swapping an intermediate subdirectory between `RootPath` and `entry.Path` into a junction or symlink after scanning bypassed both checks and could delete files in an external target. Checking full ancestry per file (and not caching verified directories across files) closes both scan-to-delete and intra-batch TOCTOU gaps with minimal code and negligible overhead compared to `DeleteFileW` I/O.
- **Alternatives considered**:
  - *Cache verified intermediate directories per batch*: Rejected because it leaves an intra-batch TOCTOU window during multi-second cleanups and adds complex cache-invalidation state.
  - *Native `NtCreateFile` / `FILE_OPEN_REPARSE_POINT` handle-by-handle traversal*: Rejected as unnecessary Win32 P/Invoke complexity when .NET `File.GetAttributes` across full ancestry + size/timestamp verification already meets the app's security model cleanly.

### 2. Read-Only Attribute Handling & Long-Path (>260 chars) Support Across All Windows Devices
- **Decision**:
  1. Inside `DeleteVerifiedFile`, **only after** `EnsurePhysicalPath(entry.Path)` and size/timestamp snapshot checks pass, clear `FileAttributes.ReadOnly` if present before calling `file.Delete()`. Likewise clear `ReadOnly` on verified physical empty directories inside `PruneEmptyDirectories` before `Directory.Delete(dir, false)`.
  2. Add `<longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>` to `CodexCacheCare/app.manifest`, and verify >260-character nested path scanning, deletion, and pruning on stock Windows (where `LongPathsEnabled` may be `0`) via `CacheScanner.Check`, normalizing paths cleanly so .NET 10's extended-length path handling works identically on all Windows 10/11 machines.
- **Rationale**: Git worktree object files (`.git/objects/*`), temp files, and some dev package caches frequently have `FileAttributes.ReadOnly` set, causing `FileInfo.Delete()` to throw `UnauthorizedAccessException` on Windows even when owned by the current user. Ordering read-only clearing *after* full-path link verification ensures CacheCare never alters attributes on files behind a symlink/junction.
- **Alternatives considered**:
  - *Leave read-only files as skipped*: Rejected because it causes inconsistent cleanup failures on user-owned worktrees and dev caches across machines.
  - *Require admin elevation*: Rejected per user clarification (Q2: A) to keep behavior uniform and UAC-free across standard and corporate Windows accounts.

### 3. Startup Auto-Discovery of Windows OS Folders, System Drive & Local Fixed Drives
- **Decision**: Introduce a pure `net10.0` `CacheEnvironment.cs` module (linked into `CacheScanner.Check`) with an immutable `DeviceEnvironment` record discovered once on startup via `CacheEnvironment.Discover()`:
  - OS folders resolved via `Environment.GetFolderPath` (`Windows`, `CommonApplicationData`, `UserProfile`, `ApplicationData`, `LocalApplicationData`) and `Path.GetTempPath()`.
  - System drive derived from `Path.GetPathRoot(windowsDir)` (fallback `%SystemDrive%\`, fallback `C:\`), driving `GetDriveSpace(device.SystemDriveRoot)` and the UI heading (`"{SystemDriveLabel} Drive space"`).
  - Recycle Bin drives discovered dynamically from `DriveInfo.GetDrives()` filtered to `DriveType == DriveType.Fixed && IsReady`, ordered with the system drive first and remaining fixed drives sorted case-insensitively (excluding removable, network, CD-ROM, and not-ready drives).
- **Rationale**: Eliminates all hardcoded `C:\`, `D:\`, `C:\Windows\...`, and `C:\ProgramData\...` literals so single-drive, multi-drive (`C:`/`D:`/`E:`), and non-`C:` Windows installations behave identically.
- **Alternatives considered**:
  - *Hardcode `C:\` and `D:\` fallback list*: Rejected because devices with `E:`/`F:` fixed drives miss Recycle Bin cleanup and non-`C:` OS installs break system folder resolution.

### 4. Standard Environment-Variable Cache Overrides & Safe Root Deduplication
- **Decision**: Resolve standard overrides via injectable `Func<string, string?> getEnv` in `CacheEnvironment.cs`:
  - `CODEX_HOME` → candidate Codex home alongside `%USERPROFILE%\.codex` (each checked for `models_cache.json`).
  - `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH` → alongside default NuGet locations.
  - `NPM_CONFIG_CACHE` → alongside `%LOCALAPPDATA%\npm-cache` and `%APPDATA%\npm-cache`.
  - `GRADLE_USER_HOME` → specifically `Path.Combine(gradleHome, "caches")` (never the root `GRADLE_USER_HOME` itself, preserving `gradle.properties`/keys/init scripts) alongside `%USERPROFILE%\.gradle\caches`.
  - `PIP_CACHE_DIR` → alongside `%LOCALAPPDATA%\pip\Cache`.
  - Also include `%LOCALAPPDATA%\Temp` alongside `Path.GetTempPath()` (deduplicated) for `SystemUserTemp`.
  - Validation guard: ignore null/whitespace, non-fully-qualified (relative) paths, malformed paths throwing path exceptions, and bare drive roots (e.g., `C:\`) so a misconfigured variable can never target an entire drive. Deduplicate normalized full paths case-insensitively (`StringComparer.OrdinalIgnoreCase`).
- **Rationale**: Matches how developers customize Windows workstations while preventing double-counting and unsafe root scans.
- **Alternatives considered**:
  - *Replace default paths instead of combining*: Rejected because users who previously changed an env var may still have stale caches in default locations; deduplicating combined roots cleans both safely with zero duplicates when equal.

### 5. Deterministic Non-Admin Junction Testing on Windows
- **Decision**: In `CacheScanner.Check/Program.cs`, create real NTFS directory junctions using `cmd.exe /c mklink /J "<link>" "<target>"` (falling back to `Directory.CreateSymbolicLink` if needed) so both scan-time and post-scan TOCTOU intermediate-directory junction tests actually execute on standard non-elevated Windows accounts without Developer Mode.
- **Rationale**: `Directory.CreateSymbolicLink` requires elevation or Developer Mode on Windows, causing existing junction assertions to silently skip (`junctionCreated == false`) on standard PCs. NTFS junctions (`mklink /J`) require no special privileges and accurately test the exact Windows reparse-point mechanism.
- **Alternatives considered**:
  - *Keep `Directory.CreateSymbolicLink` only*: Rejected because it silently skips security verification on standard Windows machines.

### 6. Top Tab Reordering & Startup Default Alignment
- **Decision**: Reorder `SelectorBar` in `MainWindow.xaml` to `System & Temp` (`IsSelected="True"`), `Antigravity`, `Codex`, `Dev Caches`; align `activeTarget = CacheTarget.System`, initial XAML fallback copy, `TargetChanged` mapping, and `README.md`. Keep category order within each tab unchanged and keep existing `CacheTarget` enum numeric values stable.
- **Rationale**: Minimal surgical change with zero flicker on startup and full alignment across UI, logic, and docs.

# Data Model: Reorder Cleanup Tabs, Full-Path Link Safety & Cross-Device Windows Discovery

**Feature**: `004-reorder-tabs-symlink-fix`
**Date**: 2026-12-28

## Entities

### 1. `DeviceEnvironment` (immutable record, discovered on startup)
Represents the runtime Windows filesystem and drive topology discovered on initial launch.

| Field | Type | Validation / Rules |
|-------|------|--------------------|
| `SystemDriveRoot` | `string` | Normalized drive root with trailing backslash (e.g., `C:\`). Derived from `WindowsDir` root, fallback `%SystemDrive%\`, fallback `C:\`. |
| `SystemDriveLabel` | `string` | Display label without trailing backslash (e.g., `C:`). |
| `WindowsDir` | `string` | Resolved Windows OS directory (`SpecialFolder.Windows`). |
| `ProgramDataDir` | `string` | Resolved common application data directory (`SpecialFolder.CommonApplicationData`). |
| `UserProfileDir` | `string` | Resolved current user profile directory (`SpecialFolder.UserProfile`). |
| `RoamingAppDataDir` | `string` | Resolved roaming app data directory (`SpecialFolder.ApplicationData`). |
| `LocalAppDataDir` | `string` | Resolved local app data directory (`SpecialFolder.LocalApplicationData`). |
| `TempDir` | `string` | Resolved user temp directory (`Path.GetTempPath()`). |
| `RecycleBinDrives` | `IReadOnlyList<string>` | Deduplicated, ready local fixed drive roots (`DriveType.Fixed && IsReady`), ordered with `SystemDriveRoot` first then ordinal-ignore-case. Falls back to `[SystemDriveRoot]` if empty. |

### 2. `CodexLocations` (immutable record)
Resolved Codex scan roots produced from `DeviceEnvironment` + environment variables.

| Field | Type | Validation / Rules |
|-------|------|--------------------|
| `Homes` | `IReadOnlyList<string>` | Deduplicated normalized roots (`CODEX_HOME` if valid + `%USERPROFILE%\.codex`) checked for `models_cache.json`. |
| `Profiles` | `IReadOnlyList<string>` | Deduplicated Codex roaming profile paths (standard roaming + Store package roaming). |

### 3. `CacheFile` (existing immutable record — unchanged shape)
| Field | Type | Rules |
|-------|------|-------|
| `Kind` | `CacheKind` | Category enum value (`None = 0`, existing numeric values preserved). |
| `Path` | `string` | Full physical file path captured at scan time. |
| `RootPath` | `string` | Top-level scanned root folder (preserved during pruning). |
| `Bytes` | `long` | Exact file length captured at scan time (verified before delete). |
| `Created` | `DateTime` | UTC creation timestamp captured at scan time (verified before delete). |
| `Modified` | `DateTime` | UTC last-write timestamp captured at scan time (verified before delete). |

### 4. `CleanupOutcome` (existing immutable record — unchanged shape)
Tracks `TargetRunning`, `Cancelled`, `RemovedFiles`, `RemovedBytes`, `SkippedFiles`, `SkippedBytes`, `PrunedDirectories`, and `RecycleBinEmptied`. Any file blocked by full-path link/junction verification, metadata mismatch, lock, or access-denied error increments `SkippedFiles` and `SkippedBytes` without aborting the batch.

## Path Normalization & Safety Validation Rules

1. **Candidate Override Root Validation**:
   - Reject `null`, empty, or whitespace-only values.
   - Reject paths that are not fully qualified (`!Path.IsPathFullyQualified(value)`).
   - Normalize via `Path.GetFullPath(value)` and trim trailing directory separators (except drive root). Catch `ArgumentException`, `NotSupportedException`, `PathTooLongException`, `SecurityException` and ignore invalid values.
   - Reject bare filesystem/drive roots (`string.Equals(normalized, Path.GetPathRoot(normalized), StringComparison.OrdinalIgnoreCase)`) so an accidental override like `C:\` is never scanned.
2. **Deduplication**:
   - Deduplicate resolved candidate paths per `(CacheKind, NormalizedPath)` using `StringComparer.OrdinalIgnoreCase`.
3. **Pre-Delete Verification Sequence (per file)**:
   - Step 1: Verify every ancestor segment from root down to `entry.Path` has no `FileAttributes.ReparsePoint` (`EnsurePhysicalPath(entry.Path)`).
   - Step 2: Verify file still exists, is not a reparse point, and matches `Bytes`, `Created`, and `Modified` from the scan snapshot.
   - Step 3: Only if Steps 1 & 2 succeed and `(file.Attributes & FileAttributes.ReadOnly) != 0`, clear `ReadOnly`.
   - Step 4: Delete the file.
4. **Pre-Prune Verification Sequence (per empty candidate directory, deepest first)**:
   - Never prune `RootPath` or any ancestor outside `RootPath`.
   - Verify `EnsurePhysicalPath(dir)` succeeds (no reparse point anywhere in ancestry).
   - Clear `ReadOnly` attribute on the directory only if present and physical, then call `Directory.Delete(dir, recursive: false)` (which safely fails/skips if non-empty).

## UI Tab Ordering State

| Position | Tab Identifier | Label | Default on Launch |
|----------|----------------|-------|-------------------|
| 1 | `SystemTab` (`CacheTarget.System`) | `System & Temp` | **Yes** |
| 2 | `AntigravityTab` (`CacheTarget.Antigravity`) | `Antigravity` | No |
| 3 | `CodexTab` (`CacheTarget.Codex`) | `Codex` | No |
| 4 | `DeveloperTab` (`CacheTarget.Developer`) | `Dev Caches` | No |

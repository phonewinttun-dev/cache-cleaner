# Research & Technical Decisions: Expanded Cache Cleaner

**Feature**: `002-expanded-cache-cleaner` | **Date**: 2026-12-25

## 1. Recycle Bin Inspection and Safe Emptying

- **Decision**: Use Win32 `shell32.dll` P/Invoke (`SHQueryRecycleBinW` and `SHEmptyRecycleBinW`) across `"C:\\"` and `"D:\\"` (for each drive present on the machine) with flags `SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND` (`0x00000007`), declared via `[DllImport("shell32.dll", CharSet = CharSet.Unicode)]` inside `CacheScanner.cs`.
- **Rationale**:
  - Directly deleting files inside `$Recycle.Bin` violates Windows Shell metadata invariants (`$I*` / `$R*` pairs), triggers permission errors across user SIDs, and leaves stale Shell state.
  - `[DllImport]` works in pure `net10.0` without requiring `AllowUnsafeBlocks` or WinUI dependencies, preserving `CacheScanner.Check`'s fast non-WinUI build.
  - Iterating `"C:\\"` and `"D:\\"` (skipping any unmounted drive cleanly) covers both local data drives requested by the user while avoiding silently emptying Recycle Bins on removable external USB drives.
  - `SHEmptyRecycleBinW` returns `E_UNEXPECTED` (`unchecked((int)0x8000FFFF)`) when already empty; treating that HRESULT as a benign 0-item outcome prevents false errors.
- **Alternatives Considered**:
  - Raw `Directory.Delete` on `C:\$Recycle.Bin`: Rejected due to security/SID permissions and corrupting Shell Recycle Bin index.
  - Spawning PowerShell `Clear-RecycleBin`: Rejected due to slow startup overhead (~1–2s) and external process dependency.

## 2. Fast Reparse-Point Safety on Large Directory Trees (100k+ Files)

- **Decision**: Validate the scan root's ancestors once via `EnsurePhysicalPath(rootPath)`, then traverse using `DirectoryInfo.EnumerateFileSystemInfos()` and inspect `(entry.Attributes & FileAttributes.ReparsePoint) != 0` directly from the directory enumeration metadata without re-walking all parent directories per file. Keep a direct `ReparsePoint` + TOCTOU (`Length`, `CreationTimeUtc`, `LastWriteTimeUtc`) check on each file before deletion.
- **Rationale**:
  - The current `EnsurePhysicalPath` walks every ancestor directory (`Path.GetDirectoryName` loop + `File.GetAttributes`) for every single file. On `worktrees` (`134k` files) or `NuGet` (`50k+` files), that causes 1M+ redundant filesystem syscalls.
  - `EnumerateFileSystemInfos()` populates `Attributes`, `Length`, `CreationTimeUtc`, and `LastWriteTimeUtc` from `WIN32_FIND_DATA` in a single OS call per directory chunk, drastically speeding up scans while preserving 100% symlink/junction exclusion.
- **Alternatives Considered**:
  - Shelling out to `robocopy /L`: Rejected because `robocopy` only returns aggregate byte/file totals, not individual `CacheFile` entries needed for Category File Review and TOCTOU deletion.

## 3. Empty Subdirectory Pruning After Cleanup

- **Decision**: Track the scan root for each `CacheFile` (or pass root directories to cleanup) and, after deleting files, collect unique parent directories of deleted files and remove empty subdirectories bottom-up (sorted by path length descending), stopping strictly below the scan root.
- **Rationale**:
  - Clearing `%TEMP%`, `.nuget\packages`, or `worktrees` without removing empty directories leaves tens of thousands of empty folder shells behind.
  - Bottom-up pruning using `Directory.Delete(dir, recursive: false)` is atomic and safe: if a locked/skipped file remains inside a directory, `Directory.Delete(..., false)` throws `IOException` and is skipped cleanly without risking data loss.
- **Alternatives Considered**:
  - `Directory.Delete(root, recursive: true)`: Rejected because it bypasses per-file TOCTOU and symlink verification and aborts on the first locked file.

## 4. Responsive Category File Review UI for 20k–135k+ Files

- **Decision**: Present Category File Review in a WinUI 3 `ContentDialog` containing a search `TextBox` (path substring filter), category summary header, and a virtualized `ListView` bound to items sorted largest-first (`OrderByDescending(f => f.Bytes)`).
- **Rationale**:
  - WinUI 3's `ListView` uses `ItemsStackPanel` UI virtualization by default, instantiating visual containers only for visible rows (~15–20 rows) regardless of whether the backing list has 50 or 135,000 items.
  - Sorting 135,000 records in memory takes < 100ms in .NET 10, keeping dialog open latency well below the `< 2s` target (SC-002).
  - Keeping the view read-only (per Clarification Q2: Option A) avoids complex partial-selection state trees and prevents accidental mis-selections.
- **Alternatives Considered**:
  - Building `StackPanel` children manually in code-behind: Rejected because creating 20,000+ `TextBlock` elements freezes the UI thread.
  - Paginated custom table: Unnecessary complexity when WinUI `ListView` virtualizes natively.

## 5. Live Progress Reporting & Cancellation

- **Decision**: Pass `IProgress<OperationProgress>?` and `CancellationToken` into scan and delete routines in `CacheScanner.cs`. Throttle progress callbacks in the scanner (e.g., using `Environment.TickCount64` every ~100ms) so UI thread marshaling never becomes a bottleneck.
- **Rationale**:
  - Deleting 13 GB of NuGet caches or 134k worktree files can take minutes; without progress and cancellation, the UI appears hung.
  - Throttling at 100ms keeps UI updates smooth (~10 Hz) while adding negligible overhead to tight file loops.
- **Alternatives Considered**:
  - Reporting progress on every single file: Rejected because posting 100,000 dispatcher callbacks degrades performance and can stall UI cancellation responsiveness.

## 6. C: Drive Space Overview

- **Decision**: Use `System.IO.DriveInfo("C")` via `CacheScanner.GetDriveSpace("C")` to read `TotalSize`, `AvailableFreeSpace`, and computed `UsedBytes = TotalSize - AvailableFreeSpace`. Display in a dedicated Overview card with a `ProgressBar` and refresh automatically after every cleanup to show the freed delta.
- **Rationale**:
  - Native .NET BCL call, zero external dependencies, executes in < 1ms, and works identically in `CodexCacheCare` and `CacheScanner.Check`.
- **Alternatives Considered**:
  - WMI / `ManagementObjectSearcher`: Rejected due to slow startup and unnecessary extra NuGet package.

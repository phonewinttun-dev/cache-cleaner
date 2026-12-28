# Data Model: Lightweight Native Windows Rewrite of CacheCare

**Feature**: `005-rust-native-rewrite`  
**Date**: 2026-12-28

## Core Domain Entities

### 1. `DeviceEnvironment`
Startup-discovered snapshot of the host Windows machine. Immutable after startup discovery.

| Field | Type | Description |
|-------|------|-------------|
| `system_drive_root` | `String` | Normalized OS drive root (e.g., `C:\`) derived from Windows dir or `SystemDrive` env var, fallback `C:\` |
| `windows_dir` | `String` | OS Windows directory without trailing separator (e.g., `C:\Windows`) |
| `program_data_dir` | `String` | Common application data directory (e.g., `C:\ProgramData`) |
| `user_profile_dir` | `String` | Current user profile directory |
| `roaming_app_data_dir` | `String` | Roaming AppData directory |
| `local_app_data_dir` | `String` | Local AppData directory |
| `temp_dir` | `String` | Active user `%TEMP%` directory without trailing separator |
| `recycle_bin_drives` | `Vec<String>` | Ready local fixed drive roots ordered with `system_drive_root` first, then case-insensitive alphabetical; excludes removable/network drives |

**Derived helpers**:
- `system_drive_label()` → `system_drive_root` without trailing `\` (e.g., `C:`).
- `format_drive_list(drives)` → comma-separated drive labels (e.g., `C:, D:`) or `"Local drives"` if empty.

### 2. `CacheTarget` (Enum — Tab Display Order)
Exact left-to-right tab order matching v1.3.0:
1. `System` — **System & Temp** (default active tab on launch)
2. `Antigravity` — **Antigravity**
3. `Codex` — **Codex**
4. `Developer` — **Dev Caches**

### 3. `CacheKind` (Enum — 18 Categories)
| Target | Variant | Display Title | Caution? | Default Checked |
|--------|---------|---------------|----------|-----------------|
| `System` | `SystemUserTemp` | User temp files | No | Yes (when non-empty) |
| `System` | `SystemWindowsTemp` | Windows temp files | No | Yes (when non-empty) |
| `System` | `SystemWindowsUpdate` | Windows Update download cache | No | Yes (when non-empty) |
| `System` | `SystemCrashAndWer` | Crash dumps & error reports | No | Yes (when non-empty) |
| `System` | `SystemRecycleBin` | Recycle Bin (`<drives>`) | **Yes** | No |
| `Antigravity` | `AntigravityDesktop` | Desktop & webview cache | No | Yes (when non-empty) |
| `Antigravity` | `AntigravityApp` | App, extension & crash cache | No | Yes (when non-empty) |
| `Antigravity` | `AntigravityAgent` | Agent runtime cache | No | Yes (when non-empty) |
| `Antigravity` | `AntigravityWorktrees` | Agent worktrees | **Yes** | No |
| `Antigravity` | `AntigravityIndexedDb` | Webview IndexedDB | **Yes** | No |
| `Codex` | `Desktop` | Desktop cache | No | Yes (when non-empty) |
| `Codex` | `Backups` | Previous cache copies | No | Yes (when non-empty) |
| `Codex` | `Models` | Model catalog | No | Yes (when non-empty) |
| `Developer` | `DevNuGet` | NuGet package caches | No | Yes (when non-empty) |
| `Developer` | `DevNpm` | npm cache | No | Yes (when non-empty) |
| `Developer` | `DevGradle` | Gradle caches | No | Yes (when non-empty) |
| `Developer` | `DevMaven` | Maven repository | No | Yes (when non-empty) |
| `Developer` | `DevPip` | pip cache | No | Yes (when non-empty) |

### 4. `CacheFile` (Immutable Scan Snapshot)
| Field | Type | Description |
|-------|------|-------------|
| `kind` | `CacheKind` | Owning category |
| `path` | `PathBuf` | Full physical file path |
| `root_path` | `PathBuf` | Top-level scan root (protected from pruning) |
| `bytes` | `u64` | Logical file size at scan time |
| `created_filetime` | `u64` | Exact Windows UTC creation `FILETIME` (100ns ticks since 1601-01-01) |
| `modified_filetime` | `u64` | Exact Windows UTC last-write `FILETIME` (100ns ticks since 1601-01-01) |

**Validation rule**: Before clearing `ReadOnly` or deleting, re-verify full physical path (no ancestor/intermediate/file reparse point) AND exact match of `(bytes, created_filetime, modified_filetime)`.

### 5. `RecycleBinStats` & `ScanResult`
- `RecycleBinStats { item_count: u64, bytes: u64 }`
- `ScanResult { files: Vec<CacheFile>, skipped: Vec<String>, recycle_bin: Option<RecycleBinStats> }`

### 6. `OperationProgress` & `CleanupOutcome`
- `OperationProgress { phase: String, processed_items: usize, total_items: usize, bytes_processed: u64 }` (throttled to ~100 ms intervals, always emitted on final state).
- `CleanupOutcome`:
  - `target_running: bool`
  - `cancelled: bool`
  - `removed_files: usize`
  - `removed_bytes: u64`
  - `skipped_files: usize`
  - `skipped_bytes: u64`
  - `pruned_directories: usize`
  - `recycle_bin_emptied: bool`

### 7. `DriveSpaceInfo`
- `drive_name: String` (e.g., `C:\`)
- `total_bytes: u64`
- `free_bytes: u64`
- `used_bytes: u64` (`total_bytes.saturating_sub(free_bytes)`)
- `used_percent: f64` (`0.0..=100.0`)

### 8. Updater Models
- `AppVersion { major: u32, minor: u32, patch: u32, revision: u32 }` (ordered lexicographically; parses `v1.3.0`, `1.3.0`, `1.3.0.0`, strips `-prerelease` / `+build` suffixes).
- `ReleaseInfo { version: AppVersion, tag_name: String, release_notes_url: String, installer_url: String, checksum_url: Option<String> }`
- `UpdateCheckResult { is_update_available: bool, current_version: AppVersion, latest_release: Option<ReleaseInfo> }`
- `ChecksumVerificationResult { is_valid: bool, expected_hash: Option<String>, actual_hash: Option<String>, error_message: Option<String> }`
- `DownloadProgress { bytes_downloaded: u64, total_bytes: Option<u64>, percent: Option<f64> }`
- `InstallerDownloadResult { success: bool, installer_path: Option<PathBuf>, error_message: Option<String> }`

## UI State Machine

```text
Idle (System tab, no scan)
  ├── [Scan cache] ──► Scanning (worker thread + Cancel token)
  │                       ├── [Cancel] ──► Idle (discard partial snapshot)
  │                       └── [Done]   ──► Scanned (checkboxes populated; non-caution non-empty checked)
  ├── [Switch tab] ──► Idle (reset scan, selections, modals)
  ├── [View files] (from Scanned) ──► FileReviewModal (read-only, largest-first, live filter)
  └── [Review cleanup] (from Scanned, >=1 selected) ──► ConfirmCleanupModal (tailored warnings)
        ├── [Cancel]  ──► Scanned (0 deletions, state intact)
        └── [Confirm] ──► Cleaning (worker thread + Cancel token)
                            ├── [Blocked: target running] ──► Scanned (warning banner, 0 deletions)
                            └── [Done / Cancelled] ──► Scanned/Summary (refresh drive space + freed delta)
```

Background update check runs independently once at startup; **Update now** is disabled while `Scanning` or `Cleaning` is active.

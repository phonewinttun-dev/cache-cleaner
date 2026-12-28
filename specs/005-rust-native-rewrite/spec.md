# Feature Specification: Lightweight Native Windows Desktop Rewrite of CacheCare

**Feature Branch**: `005-rust-native-rewrite`

**Created**: 2026-12-28

**Status**: Draft

**Input**: User description: "Rewrite CacheCare as a lightweight native Windows x64 desktop app in Rust (<10 MB self-contained installer, zero .NET/WinAppSDK runtimes) with full feature parity to v1.3.0: System & Temp (default), Antigravity, Codex, and Dev Caches tabs; startup auto-discovery of OS drive/folders, ready fixed Recycle Bin drives, and 7 standard env-var overrides; View files inspection, Review cleanup caution warnings, live progress/cancel, and Antigravity/Codex running-process guards; non-elevated best-effort cleanup with full-path TOCTOU symlink/junction protection, snapshot verification, ReadOnly/>260-char path support, and bottom-up pruning; plus the background GitHub Releases SHA-256 auto-updater, automated offline tests, and Windows installer/release pipeline."

## Clarifications

### Session 2026-12-28

- Q: How should the Rust rewrite map onto the current repository folders (`CodexCacheCare/` and `CacheScanner.Check/`)? → A: Replace C# in-place inside `CodexCacheCare/` (main Rust app + existing `Assets/` & `app.manifest`) and `CacheScanner.Check/` (offline verification/test crate) via a root `Cargo.toml` workspace; retire `.csproj` and `global.json`.
- Q: Must the desktop UI run reliably on Windows machines without hardware GPU/OpenGL acceleration (such as basic VMs or Remote Desktop sessions)? → A: Yes — require reliable launch on all Windows 10/11 x64 devices including basic VMs and Remote Desktop without requiring hardware GPU acceleration.
- Q: What semantic version should the first native Rust release ship as (updating from v1.3.0)? → A: `2.0.0` (Major version bump signaling the native Rust rewrite while preserving seamless upgrade from `v1.3.0`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Lightweight Standalone Desktop Launch & System Overview (Priority: P1)

As a Windows user, I want to install and launch CacheCare as a small, self-contained native Windows x64 desktop application (installer under 10 MB with no separate runtime prerequisites) that opens directly on the **System & Temp** tab, displays the four target tabs in the exact v1.3.0 order (**System & Temp**, **Antigravity**, **Codex**, **Dev Caches**), and automatically detects my OS drive, system folders, and ready local fixed drives on startup so I can immediately see my system drive space and start cleaning without heavy downloads or setup friction.

**Why this priority**: Reducing the distribution footprint below 10 MB with zero external runtime dependencies while preserving instant startup and accurate cross-device discovery is the primary motivation for the native rewrite.

**Independent Test**: Can be tested independently by installing `CacheCare-Setup-x64.exe` (or running the portable build) on a clean Windows 10 22H2+ x64 machine without .NET or Windows App SDK installed, verifying the installer is under 10 MB, launching the app, and confirming the tab order, default **System & Temp** selection, live **System drive space** card, and dynamically detected drive/folder labels match the host machine.

**Acceptance Scenarios**:

1. **Given** a Windows 10 22H2+ or Windows 11 x64 PC without any preinstalled .NET or Windows App SDK runtimes, **When** the user runs `CacheCare-Setup-x64.exe` (or launches the portable executable), **Then** the application installs for the current user without administrator elevation and launches directly into the main desktop window.
2. **Given** the application launches, **When** the main window finishes initial rendering, **Then** the target selector displays four tabs from left to right in exact order: **System & Temp**, **Antigravity**, **Codex**, **Dev Caches**, with **System & Temp** active by default and the window title, subtitle, protected-data notice, and category list matching **System & Temp**.
3. **Given** the application launches on any Windows drive layout (single-drive `C:`, multi-drive `C:`/`D:`/`E:`, or non-`C:` OS drive), **When** startup discovery completes, **Then** the **System drive space** card displays current Used, Free, and Total capacity for the detected OS drive, and all Recycle Bin labels and system folder roots adapt to the detected ready local fixed drives and OS folders (excluding removable and network drives).
4. **Given** the user already has v1.3.0 installed under `%LOCALAPPDATA%\Programs\CacheCare`, **When** they install the new native installer over it, **Then** it performs a clean in-place upgrade, removes obsolete legacy runtime files from the install folder, and preserves Start menu and optional Desktop shortcut behavior.

---

### User Story 2 - Full-Parity Scanning, File Inspection & Caution-Gated Review (Priority: P1)

As a user deciding what to clean, I want to scan any of the four tabs (**System & Temp**, **Antigravity**, **Codex**, **Dev Caches**), see accurate item counts and logical sizes per category (honoring all 7 standard environment-variable overrides with deduplication), inspect any non-empty category's files in a responsive read-only **View files** dialog (sorted largest-first with path search/filter), and review category-specific safety warnings in a **Review cleanup** confirmation dialog before anything is deleted.

**Why this priority**: Transparent inspection and explicit caution warnings prevent accidental loss of uncommitted worktrees, webview sign-in state, Recycle Bin contents, or developer packages.

**Independent Test**: Can be tested independently by scanning each of the four tabs against populated test directories (including environment-variable overrides and protected files), opening **View files** on a large category to verify largest-first sorting and instant path filtering, selecting categories (including caution categories), and verifying **Review cleanup** displays every category's tailored warning and cancels with zero deletions.

**Acceptance Scenarios**:

1. **Given** the user selects any of the four tabs and clicks **Scan cache**, **When** the scan runs, **Then** it discovers all v1.3.0-defined categories for that tab, displays live progress with a working **Cancel** action, and populates item counts and logical byte sizes per category while leaving empty/missing categories at `0 B` / `0 files` with checkboxes and **View files** disabled.
2. **Given** standard environment-variable overrides (`CODEX_HOME`, `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`) are configured, **When** scanning the corresponding tab, **Then** both valid override paths and default paths are resolved and deduplicated case-insensitively, while empty, relative, malformed, or bare drive-root values are safely ignored.
3. **Given** a category contains scanned files (including categories with 20,000+ items), **When** the user clicks **View files**, **Then** a read-only inspection view opens displaying relative/full paths, sizes, and last-modified timestamps sorted largest-first with responsive path search/filtering, while deletion selection remains strictly at the category checkbox level.
4. **Given** the user selects one or more categories and clicks **Review cleanup**, **When** the confirmation summary opens, **Then** it lists selected categories, file counts, total size, and tailored safety warnings (permanent deletion notice, app-close notice for Antigravity/Codex, worktree uncommitted-code warning, webview IndexedDB sign-in reset warning, package re-download warning for Dev Caches, locked/admin skip notice for System & Temp, and permanent emptying notice for Recycle Bin), and cancelling deletes 0 files while preserving scan/selection state.
5. **Given** the user switches tabs after a scan or while reviewing results, **When** the new tab activates, **Then** prior scan results, file lists, and selections reset cleanly so data from different tabs is never mixed.

---

### User Story 3 - Safe Non-Elevated Best-Effort Cleanup & TOCTOU Protection (Priority: P1)

As a user running cleanup on live Windows folders, I want cleanup to enforce running-process guards for Antigravity and Codex, verify the full physical path ancestry and scan snapshot of every file immediately before deleting it, handle read-only files and deeply nested (>260-character) paths without elevation, skip locked or admin-protected items safely, empty Recycle Bins across detected local fixed drives via system Recycle Bin operations, prune empty subdirectories bottom-up, and refresh the **System drive space** card with the space freed.

**Why this priority**: Deleting live system and developer files without full-path symlink/junction protection, snapshot validation, and graceful handling of locked files risks data loss or security exploits.

**Independent Test**: Can be tested independently by running automated offline cleanup tests covering: (a) running-process blocking for Antigravity/Codex, (b) post-scan intermediate-directory junction/symlink swap blocked from deleting outside files, (c) post-scan file modification/size/timestamp mismatch skipped, (d) ReadOnly and >260-character physical files deleted cleanly without elevation, (e) bottom-up empty folder pruning preserving scan roots and folders containing skipped items, and (f) Recycle Bin emptying across detected ready local fixed drives.

**Acceptance Scenarios**:

1. **Given** Antigravity or Codex is currently running, **When** the user confirms cleanup on that target tab, **Then** cleanup is blocked with a clear warning instructing the user to close the application first, and 0 files are deleted.
2. **Given** a file inside a nested directory was captured during scan, **When** any ancestor, intermediate directory, or the file itself is replaced with a symbolic link, junction, or reparse point before deletion, **Then** cleanup refuses to delete through the link, leaves the link target completely untouched, records the entry as skipped, and continues cleaning remaining safe files.
3. **Given** a scanned file's size or UTC creation/modified timestamps changed after scanning, **When** cleanup reaches that file, **Then** it skips the modified file safely without altering its attributes or deleting it.
4. **Given** verified physical cache files have the `ReadOnly` attribute set or reside in paths exceeding 260 characters, **When** cleanup runs under a standard non-elevated Windows account, **Then** `ReadOnly` attributes are cleared only after full-path and snapshot verification, the files are permanently deleted, empty subdirectories are pruned bottom-up (re-verifying each directory is not a link/reparse point and never removing the scan root or non-empty folders), and any locked or administrator-protected items are skipped and reported.
5. **Given** the user confirms cleanup for the Recycle Bin category on **System & Temp**, **When** cleanup runs, **Then** the Recycle Bin is emptied via native Windows Shell Recycle Bin operations across all detected ready local fixed drives (excluding removable/network drives), and upon completion the **System drive space** card refreshes to show updated Free/Used space and the space freed delta.
6. **Given** a long-running scan or cleanup is in progress, **When** the user clicks **Cancel**, **Then** the operation stops promptly without blocking the interface, discarding partial scan snapshots or reporting exact removed/skipped counts completed prior to cancellation.

---

### User Story 4 - Background GitHub Releases SHA-256 Auto-Updater (Priority: P2)

As a CacheCare user, I want the native app to quietly check GitHub Releases once per launch in the background, show a non-blocking update banner when a strictly newer official release exists, download the installer and `SHA256SUMS.txt` only from trusted HTTPS GitHub release hosts, verify the SHA-256 digest before launching the silent upgrade, and never interrupt offline usage or active scans/cleanups.

**Why this priority**: Keeps users on the latest security fixes and cache definitions with one-click verified upgrades while preserving zero startup overhead and strict supply-chain integrity.

**Independent Test**: Can be tested independently via offline unit tests for version normalization/comparison, trusted-host HTTPS URL validation, `SHA256SUMS.txt` parsing and hash verification (valid, missing, malformed, and tampered cases), plus UI verification that offline launch produces no error dialog and active scan/cleanup disables **Update now**.

**Acceptance Scenarios**:

1. **Given** the user launches CacheCare with internet access and a strictly newer non-draft, non-prerelease version exists on `phonewinttun-dev/cache-cleaner`, **When** the background check finishes, **Then** a dismissible update banner appears showing the new version, **Update now**, and **View release notes** without blocking startup.
2. **Given** the user is offline, rate-limited, or already on the latest (or newer) version, **When** the background check completes or fails, **Then** no banner and no error dialog are shown.
3. **Given** the user clicks **Update now** while no scan or cleanup is active, **When** `CacheCare-Setup-x64.exe` and `SHA256SUMS.txt` download from trusted HTTPS GitHub hosts, **Then** live download progress is shown, duplicate triggers are prevented, and upon exact SHA-256 match the installer launches in silent upgrade mode and the running app exits cleanly.
4. **Given** the checksum manifest is missing, malformed, or does not match the downloaded installer (or a URL is non-HTTPS or on an untrusted host), **When** verification runs, **Then** the downloaded file is immediately deleted, never executed, and a clear error message with a manual release-page link is displayed.
5. **Given** a cache scan or cleanup is currently running, **When** the update banner is visible, **Then** **Update now** is blocked/disabled until the active operation completes or is cancelled.

---

### User Story 5 - Automated Offline Test Suite & Windows Installer/Release Pipeline (Priority: P2)

As a project maintainer, I want a comprehensive automated offline test suite covering all scanning, safety, TOCTOU, env-var, and updater logic alongside an automated Windows x64 build, installer, portable archive, and `SHA256SUMS.txt` release pipeline so every release is verified, reproducible, and stays under the 10 MB installer budget.

**Why this priority**: Guarantees long-term regression safety for destructive filesystem operations and ensures every GitHub Release ships verified installer and portable artifacts automatically.

**Independent Test**: Can be tested independently by running the offline test suite locally (requiring zero network calls and zero admin rights) and running the release build/packaging pipeline to confirm `CacheCare-Setup-x64.exe` (<10 MB), `CacheCare-portable-x64.zip`, and matching `SHA256SUMS.txt` are produced cleanly.

**Acceptance Scenarios**:

1. **Given** a developer runs the automated test suite offline on Windows, **When** tests execute, **Then** all scanner, protected-data exclusion, env-var override/deduplication, TOCTOU symlink/junction, snapshot mismatch, ReadOnly/>260-char path, bottom-up pruning, and updater version/URL/SHA-256 tests pass without requiring internet access or administrator elevation.
2. **Given** a release build or tagged release workflow runs, **When** packaging finishes, **Then** it produces `CacheCare-Setup-x64.exe` (strictly under 10 MB), `CacheCare-portable-x64.zip`, and `SHA256SUMS.txt` containing valid SHA-256 digests for both artifacts, and fails the build if tests fail or the installer exceeds the 10 MB size budget.

---

### Edge Cases

- What happens when a cache root does not exist on the user's machine (e.g., Gradle, Maven, Antigravity, or Codex is not installed)? The category reports `0 B` and `0 files`, its selection checkbox and **View files** button stay disabled, and no error is shown.
- What happens when a user runs **System & Temp** cleanup without administrator privileges and encounters protected files in `%SystemRoot%\Temp` or `%SystemRoot%\SoftwareDistribution\Download`? Accessible files are deleted, protected or locked files are skipped gracefully, and the final summary reports exact deleted and skipped counts/sizes.
- What happens when multiple scanned files share an intermediate directory that is swapped into a junction between scan and cleanup? Every file beneath that directory is skipped safely without touching the junction target, while unrelated valid sibling directories are cleaned normally.
- What happens when an environment-variable override is empty, whitespace-only, relative (e.g., `.\cache`), malformed, points to a bare drive root (e.g., `C:\`), or duplicates a default path with different casing or trailing slashes? Invalid/bare-root values are ignored safely, and valid duplicates are merged case-insensitively so no file is double-counted.
- What happens when a directory becomes inaccessible or deleted between scan and cleanup or during bottom-up pruning? The affected entry is skipped safely and cleanup continues for remaining valid items without crashing.
- What happens when a user cancels a scan or cleanup mid-way on a 50,000-file developer cache? The background worker halts cooperatively within 2 seconds; cancelled scans discard incomplete snapshots so partial selection/deletion cannot occur, and cancelled cleanups report the exact items removed before cancellation.
- What happens when a user upgrades from the legacy v1.3.0 release (which installed ~100+ MB of runtime files) to the new native installer? The installer upgrades the same per-user install directory seamlessly and removes stale runtime files so the installed footprint drops to the lightweight native size.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The application MUST be built as a native Windows x64 desktop application targeting Windows 10 22H2 (build 19045) or later with zero external .NET or Windows App SDK runtime dependencies, launching reliably on all Windows 10/11 x64 devices including basic VMs and Remote Desktop sessions without requiring hardware GPU/OpenGL acceleration, and producing a self-contained installer (`CacheCare-Setup-x64.exe`) strictly smaller than 10 MB.
- **FR-002**: On launch, the application MUST display four target cleanup tabs from left to right in exact order: **System & Temp**, **Antigravity**, **Codex**, and **Dev Caches**, with **System & Temp** selected by default and all initial header copy, protected-data notices, and category rows aligned to **System & Temp**.
- **FR-003**: On initial startup, the application MUST automatically discover the host Windows machine's OS system drive, standard OS folders (Windows directory, ProgramData, user profile, roaming/local AppData, active `%TEMP%` and `%LOCALAPPDATA%\Temp` deduplicated), and all ready local fixed drives (excluding removable and network drives) with zero hardcoded drive letters, reflecting the detected OS drive in the **System drive space** card and detected fixed drives in Recycle Bin labels and summaries.
- **FR-004**: The **System & Temp** tab MUST support selectable categories matching v1.3.0:
  - **User temp files**: `%TEMP%` and `%LOCALAPPDATA%\Temp` (deduplicated)
  - **Windows temp files**: `%SystemRoot%\Temp` (best-effort without admin)
  - **Windows Update download cache**: `%SystemRoot%\SoftwareDistribution\Download` (best-effort without admin)
  - **Crash dumps & error reports**: `%LOCALAPPDATA%\CrashDumps`, `%SystemRoot%\Minidump`, `%ProgramData%\Microsoft\Windows\WER`
  - **Recycle Bin (Detected local fixed drives)** (Caution): queried and emptied via native Windows Shell Recycle Bin operations across all detected ready local fixed drives.
  `Docker / WSL` and `Downloads` MUST remain explicitly excluded from automated cleanup.
- **FR-005**: The **Antigravity** tab MUST support selectable categories matching v1.3.0:
  - **Desktop & webview cache**: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `GrShaderCache`, `ShaderCache`, `.old-YYYYMMDD-HHmmss-fff` backups under `%APPDATA%\Antigravity`, plus `Partitions\*\(Cache | Code Cache | GPUCache | DawnGraphiteCache | DawnWebGPUCache | Shared Dictionary)`
  - **App, extension & crash cache**: `CachedData`, `CachedExtensionVSIXs`, `logs`, and `Crashpad` under `%APPDATA%\Antigravity`
  - **Agent runtime cache**: `cache`, `crashes`, `browser_recordings`, and `log` under `%USERPROFILE%\.gemini\antigravity`
  - **Agent worktrees** (Caution, unchecked by default): `%USERPROFILE%\.gemini\antigravity\worktrees`
  - **Webview IndexedDB** (Caution, unchecked by default): `%APPDATA%\Antigravity\Partitions\*\IndexedDB`
  Protected Antigravity data (`conversations`, `brain`, `knowledge`, `plugin_data`, `plugin_bin`, `User`, `Local Storage`, `Session Storage`, `Network`, `Partitions\*\Cookies`, `Partitions\*\Service Worker`, and `mcp_config.json`) MUST be strictly excluded.
- **FR-006**: The **Codex** tab MUST support selectable categories matching v1.3.0:
  - **Desktop cache**: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, and `DawnWebGPUCache` under the Codex roaming profile, including the observed Microsoft Store profile
  - **Previous cache copies**: timestamped `.old-YYYYMMDD-HHmmss-fff` backups of those desktop cache folders
  - **Model catalog**: `models_cache.json` under `CODEX_HOME` (when configured) and `%USERPROFILE%\.codex` (deduplicated)
  Chats, credentials, settings, browser storage, plugins, and project files MUST be strictly excluded.
- **FR-007**: The **Dev Caches** tab MUST support selectable categories matching v1.3.0:
  - **NuGet package caches**: `NUGET_PACKAGES` / `%USERPROFILE%\.nuget\packages`, `NUGET_HTTP_CACHE_PATH` / `%LOCALAPPDATA%\NuGet\v3-cache`, `NUGET_SCRATCH` / `%TEMP%\NuGetScratch`
  - **npm cache**: `NPM_CONFIG_CACHE` / `%LOCALAPPDATA%\npm-cache`, `%APPDATA%\npm-cache`
  - **Gradle caches**: `%GRADLE_USER_HOME%\caches` / `%USERPROFILE%\.gradle\caches`
  - **Maven repository**: `%USERPROFILE%\.m2\repository`
  - **pip cache**: `PIP_CACHE_DIR` / `%LOCALAPPDATA%\pip\Cache`
- **FR-008**: The application MUST resolve, normalize, validate, and case-insensitively deduplicate all 7 standard environment-variable overrides (`CODEX_HOME`, `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`) against default locations, safely ignoring empty, relative, malformed, or bare drive-root values.
- **FR-009**: The application MUST provide a read-only **View files** inspection dialog for any non-empty category showing file path, size, and last-modified timestamp sorted largest-first with responsive path search/filtering for large file lists (20,000+ files), while keeping deletion selection strictly at the category checkbox level.
- **FR-010**: The application MUST provide a **Review cleanup** confirmation dialog displaying selected categories, file counts, total size, and category-specific caution/safety warnings before any permanent deletion occurs, with cancellation deleting 0 files and preserving current state.
- **FR-011**: The application MUST run scans and cleanups off the UI thread with live progress reporting (phase, active category, processed counts/bytes) and cooperative **Cancel** support.
- **FR-012**: The application MUST block cleanup with a clear user warning if the target application is running for **Antigravity** and **Codex**, while performing non-elevated best-effort cleanup (safely skipping and reporting locked or admin-protected items) for **System & Temp** and **Dev Caches**.
- **FR-013**: During scanning and batch cleanup, the application MUST enforce full-path TOCTOU symlink, junction, and reparse-point protection: skipping all reparse points during scanning, verifying every ancestor and intermediate directory from root down to the file immediately before deleting each file, verifying size and UTC creation/modified timestamps match the scan snapshot before clearing `ReadOnly` attributes or deleting, supporting deeply nested (>260-character) paths without elevation, and pruning empty physical subdirectories bottom-up (re-verifying each directory is not a link/reparse point and never removing scan roots or folders holding skipped items).
- **FR-014**: The application MUST display a live **System drive space** overview card showing Used, Free, and Total capacity for the detected OS drive on launch, and automatically refresh it after cleanup to display updated space and the reclaimed delta.
- **FR-015**: The application MUST check GitHub Releases (`phonewinttun-dev/cache-cleaner`) once per launch in the background without blocking startup, silently ignoring network/timeout/rate-limit errors, showing a dismissible notification banner when a strictly newer non-draft, non-prerelease version is found, validating that download URLs use HTTPS on trusted GitHub release hosts, verifying `CacheCare-Setup-x64.exe` against `SHA256SUMS.txt` (deleting the file and aborting on any mismatch/error), blocking **Update now** during active scan/cleanup, and launching the verified installer in quiet upgrade mode before exiting cleanly.
- **FR-016**: The project MUST include an automated offline test suite verifying scanner scope, protected-data exclusions, all 7 env-var overrides and validation rules, full-path TOCTOU intermediate-directory symlink/junction blocking, snapshot mismatch skipping, `ReadOnly` and >260-character path handling, bottom-up empty folder pruning, and updater version comparison, URL validation, and SHA-256 verification.
- **FR-017**: The project MUST include a Windows x64 packaging and release pipeline targeting version `2.0.0` that produces `CacheCare-Setup-x64.exe` (under 10 MB, per-user non-elevated install, preserving upgrade continuity with v1.3.0's `AppId` and install directory while cleaning stale legacy files), `CacheCare-portable-x64.zip`, and `SHA256SUMS.txt` covering both artifacts.

### Key Entities

- **Device Environment**: Startup-discovered snapshot of the host Windows machine's OS drive, standard OS directories, ready local fixed drives, and validated environment-variable overrides.
- **Cleanup Target**: One of the four ordered tabs (`System & Temp`, `Antigravity`, `Codex`, `Dev Caches`) defining its display metadata, protected-data boundaries, running-process guard policy, and ordered categories.
- **Cleanup Category**: A selectable grouping of rebuildable cache items (or the Recycle Bin) holding its title, description, caution flag, default checked state, tailored safety warning, scanned item count, logical total size, and inspectable file list.
- **Scanned File Snapshot**: An immutable record of a discovered physical file containing its full path, top-level scan root, display path, logical size, UTC creation time, and UTC last-modified time used for pre-deletion verification.
- **Cleanup Outcome**: Final summary of a cleanup batch including removed count/bytes, skipped count/bytes (locked, permission-denied, snapshot-changed, or link-blocked), pruned empty directories, cancellation state, and running-process block status.
- **Drive Space Snapshot**: Point-in-time Total, Used, and Free byte readings for the detected OS drive, plus optional pre/post cleanup reclaimed delta.
- **Release Update Info & Checksum Verification**: Metadata for the latest official GitHub release (normalized version, tag, release notes URL, installer URL, checksum manifest URL) and the result of trusted-host and SHA-256 integrity validation.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The self-contained Windows x64 installer (`CacheCare-Setup-x64.exe`) is strictly under 10 MB and installs and launches reliably on clean Windows 10 22H2+ / Windows 11 x64 machines—including basic VMs and Remote Desktop sessions without hardware GPU acceleration—with zero preinstalled .NET or Windows App SDK runtimes.
- **SC-002**: 100% of v1.3.0 functional behaviors across all 4 tabs, 18+ cleanup categories, 7 env-var overrides, caution defaults, and protected-data exclusions match v1.3.0 parity with 0 regressions.
- **SC-003**: 100% of simulated post-scan intermediate-directory symlink/junction swap attacks and post-scan file modification checks block unauthorized deletions (0 protected files deleted) while valid sibling files, `ReadOnly` files, and >260-character paths clean reliably without elevation.
- **SC-004**: Opening and filtering **View files** on a category with 20,000+ scanned files responds in under 2 seconds without freezing the window, and cancelling an active scan or cleanup halts cooperatively within 2 seconds.
- **SC-005**: Cold application launch renders the interactive dashboard and **System drive space** overview in under 1 second with 0 ms UI blocking from the background update check and 0 error dialogs when offline.
- **SC-006**: 100% of tampered installers, missing/malformed checksum manifests, and non-HTTPS or untrusted-host update URLs are rejected and deleted without execution.
- **SC-007**: 100% of automated offline tests pass without network access or administrator privileges, and the automated release pipeline produces `CacheCare-Setup-x64.exe` (<10 MB), `CacheCare-portable-x64.zip`, and valid `SHA256SUMS.txt` on every release build.

## Assumptions

- Target operating system remains Windows 10 22H2 (build 19045) or later on x64 architecture; 32-bit x86, ARM64, macOS, and Linux desktop builds are out of scope for this rewrite.
- Upgrading from v1.3.0 uses the same GitHub repository (`phonewinttun-dev/cache-cleaner`), asset filenames (`CacheCare-Setup-x64.exe`, `CacheCare-portable-x64.zip`, `SHA256SUMS.txt`), per-user install location (`%LOCALAPPDATA%\Programs\CacheCare`), and installer application ID so existing v1.3.0 users receive and install the native rewrite seamlessly via the built-in auto-updater.
- All file deletions remain permanent (not moved to the Recycle Bin), and developer package caches cleared by the user are rebuilt by their respective toolchains on next build or restore.
- The Rust rewrite replaces the legacy C#/.NET code in-place within the existing repository structure (`CodexCacheCare/` for the main application crate preserving `Assets/` and `app.manifest`, and `CacheScanner.Check/` for the offline verification/test crate, coordinated by a root `Cargo.toml` workspace), retiring the legacy `.csproj` files and `global.json`.
- Specific UI toolkit, crate dependencies, and internal module structure are implementation decisions deferred to `/speckit-plan`.

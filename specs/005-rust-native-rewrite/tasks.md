# Tasks: Lightweight Native Windows Rewrite of CacheCare (v2.0.0)

**Input**: Design documents from `/specs/005-rust-native-rewrite/`  
**Prerequisites**: [plan.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/plan.md), [spec.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/spec.md), [research.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/research.md), [data-model.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/data-model.md), [parity-and-interfaces.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/contracts/parity-and-interfaces.md), [quickstart.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/quickstart.md)

**Tests**: Automated offline tests are explicitly required (`FR-016`, `US5`) and included across each story phase and `CacheScanner.Check/`.

**Organization**: Tasks are grouped by user story (P1 → P2) to enable independent implementation, testing, and incremental validation while preserving the existing `CodexCacheCare/` + `CacheScanner.Check/` repository layout.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: User story mapping (`[US1]`, `[US2]`, `[US3]`, `[US4]`, `[US5]`)
- Every task includes exact repository file paths

## Path Conventions

- Root Cargo workspace: `Cargo.toml` (`version = "2.0.0"`, members `CodexCacheCare`, `CacheScanner.Check`)
- Main app crate: `CodexCacheCare/Cargo.toml`, `CodexCacheCare/build.rs`, `CodexCacheCare/app.manifest`, `CodexCacheCare/Assets/CacheCare.ico`, `CodexCacheCare/src/`
- Offline verification/test crate: `CacheScanner.Check/Cargo.toml`, `CacheScanner.Check/src/main.rs`, `CacheScanner.Check/tests/`
- Packaging & CI: `scripts/installer.iss`, `.github/workflows/release.yml`, `README.md`

---

## Phase 1: Setup (Workspace & Build Scaffolding)

**Purpose**: Initialize the Cargo workspace (`v2.0.0`) in-place within the existing repository layout and embed Windows manifest, icon, and version resources.

- [X] T001 Create root Cargo workspace manifest with `members = ["CodexCacheCare", "CacheScanner.Check"]`, workspace version `2.0.0`, and size-optimized `[profile.release]` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`) in `Cargo.toml`
- [X] T002 [P] Create main application crate manifest (`codex_cache_care` lib + `[[bin]] name = "CacheCare"`) with minimal `windows-sys`, `ureq` (`native-tls`), `sha2`, `serde`, `serde_json`, and `winresource` build-dependency in `CodexCacheCare/Cargo.toml`
- [X] T003 [P] Create offline verification crate manifest (`cache_scanner_check` depending on `codex_cache_care`) in `CacheScanner.Check/Cargo.toml`
- [X] T004 [P] Update Windows application manifest to declare `Microsoft.Windows.Common-Controls` v6 dependency alongside `PerMonitorV2` DPI awareness, `longPathAware=true`, and Windows 10/11 compatibility in `CodexCacheCare/app.manifest`
- [X] T005 Implement build script using `winresource` to embed `CodexCacheCare/Assets/CacheCare.ico`, `CodexCacheCare/app.manifest`, and `ProductVersion` / `FileVersion` (`2.0.0.0`) in `CodexCacheCare/build.rs`
- [X] T006 [P] Update `.gitignore` to ignore Rust `target/` alongside `portable/` and release archives in `.gitignore`

---

## Phase 2: Foundational (Core Models & Native Win32 Interop)

**Purpose**: Core domain types and safe Win32 FFI wrappers that ALL user stories depend on.

**CRITICAL**: No user story implementation begins until this phase compiles cleanly.

- [X] T007 Implement core domain models (`CacheTarget` ordered `System`, `Antigravity`, `Codex`, `Developer`; all 18 `CacheKind` variants; `CategoryDescriptor` with caution flags and v1.3.0 copy/warnings; `CacheFile` with `bytes`, `created_filetime`, `modified_filetime`; `RecycleBinStats`; `ScanResult`; `OperationProgress`; `CleanupOutcome`; `DriveSpaceInfo`) and human-readable size formatting in `CodexCacheCare/src/models.rs`
- [X] T008 Implement safe Win32 OS & filesystem interop wrappers (`SHGetKnownFolderPath`, `GetLogicalDriveStringsW`, `GetDriveTypeW` filtering `DRIVE_FIXED`, `GetDiskFreeSpaceExW`, `SHQueryRecycleBinW`, `SHEmptyRecycleBinW` handling `S_OK` and `0x8000FFFF`, `CreateToolhelp32Snapshot` process listing, `GetFileAttributesW`/`SetFileAttributesW`, `\\?\` extended-length path helper for >260-char paths, `DeleteFileW`/`RemoveDirectoryW`, `ShellExecuteW`) in `CodexCacheCare/src/win_api.rs`
- [X] T009 Wire public library exports (`models`, `win_api`) and create minimal module stubs for `env`, `scanner`, `cleaner`, `updater` so `cargo check --workspace` passes cleanly at the Phase 2 checkpoint in `CodexCacheCare/src/lib.rs`

**Checkpoint**: `cargo check --workspace` passes with foundational models and Win32 wrappers ready.

---

## Phase 3: User Story 1 - Lightweight Standalone Desktop Launch & System Overview (Priority: P1) 🎯 MVP

**Goal**: Deliver startup auto-discovery of OS drive/folders/ready local fixed drives, the pure Win32 main desktop window (non-GPU/VM/RDP safe), live **System drive space** card, and exact 4-tab bar defaulting to **System & Temp**.

**Independent Test**: Launch `CacheCare.exe` (and run `env_and_discovery` offline tests) to verify OS drive/folder/fixed-drive discovery, tab order (**System & Temp**, **Antigravity**, **Codex**, **Dev Caches**), default **System & Temp** view, live **System drive space** card, and zero GPU/runtime dependencies.

### Tests for User Story 1

- [X] T010 [P] [US1] Write offline tests for `DeviceEnvironment` discovery, `order_fixed_drives` (system drive first, case-insensitive sort, fallback), `format_drive_list`, and `resolve_system_drive_root` in `CacheScanner.Check/tests/env_and_discovery.rs`

### Implementation for User Story 1

- [X] T011 [US1] Implement `DeviceEnvironment::discover()`, `discover_fixed_drives()`, `order_fixed_drives()`, `format_drive_list()`, and `resolve_system_drive_root()` with zero hardcoded drive letters in `CodexCacheCare/src/env.rs`
- [X] T012 [US1] Implement Win32 main window host (`#![windows_subsystem = "windows"]`), `InitCommonControlsEx`, `PerMonitorV2` DPI scaling helper, Segoe UI font setup, window state container, and `WM_APP` worker message dispatch in `CodexCacheCare/src/ui/mod.rs` and `CodexCacheCare/src/main.rs`
- [X] T013 [US1] Implement dashboard UI layout (header, **System drive space** card with native progress bar and Used/Free/Total/freed-delta labels, 4-tab selector ordered **System & Temp**, **Antigravity**, **Codex**, **Dev Caches** defaulting to **System & Temp**, protected-data notice, and category row list with caution badges) in `CodexCacheCare/src/ui/dashboard.rs`

**Checkpoint**: User Story 1 launches natively on Windows x64 (including basic VM/RDP) with accurate drive space and all 4 tabs; `env_and_discovery` tests pass offline.

---

## Phase 4: User Story 2 - Full-Parity Scanning, File Inspection & Caution-Gated Review (Priority: P1)

**Goal**: Implement full v1.3.0 scanning across all 4 tabs (18 categories, 7 validated & deduplicated env-var overrides, protected-data exclusions), responsive read-only **View files** modal (virtual `SysListView32` `LVS_OWNERDATA`, largest-first, instant filter), and **Review cleanup** caution confirmation modal.

**Independent Test**: Run `scanner_parity` offline tests (covering all 4 targets, 7 env-var overrides, invalid/bare-root override rejection, and 100% protected-data exclusions) and verify **Scan cache**, **View files** (20,000+ items), **Review cleanup** warnings, tab-switch reset, and **Cancel** in the UI.

### Tests for User Story 2

- [X] T014 [P] [US2] Add offline tests for all 7 env-var overrides (`CODEX_HOME`, `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`), case-insensitive deduplication, and rejection of empty/relative/malformed/bare-drive-root values in `CacheScanner.Check/tests/env_and_discovery.rs`
- [X] T015 [P] [US2] Write offline scanner parity tests for **System & Temp** (deduplicated user temp, Windows temp, Windows Update, CrashDumps/Minidump/WER), **Antigravity** (Partitions caches, Crashpad, GrShaderCache, ShaderCache, agent logs, caution worktrees & IndexedDB, protected exclusions), **Codex** (desktop, `.old-YYYYMMDD-HHmmss-fff` backups, Microsoft Store profile, `models_cache.json`), **Dev Caches** (NuGet, npm, Gradle, Maven, pip), and largest-first sort + substring path filter latency (<2 s on 25,000 synthetic `CacheFile` entries) in `CacheScanner.Check/tests/scanner_parity.rs`

### Implementation for User Story 2

- [X] T016 [US2] Implement `normalize_override_path`, `resolve_system_roots`, `resolve_antigravity_paths`, `resolve_codex_paths`, and `resolve_developer_roots` supporting all 7 standard env-var overrides with case-insensitive deduplication in `CodexCacheCare/src/env.rs`
- [X] T017 [US2] Implement background-friendly `scan_system`, `scan_antigravity`, `scan_codex`, and `scan_developer` with reparse-point skipping, timestamped `.old-YYYYMMDD-HHmmss-fff` matching, `SHQueryRecycleBinW` aggregation, 100 ms throttled `OperationProgress`, and `AtomicBool` cancellation in `CodexCacheCare/src/scanner.rs`
- [X] T018 [US2] Wire background scan `std::thread` worker, live progress bar + **Cancel** button, category checkbox selection state (non-caution non-empty checked by default; caution categories unchecked by default; empty categories disabled), and clean state reset on tab switch in `CodexCacheCare/src/ui/dashboard.rs` and `CodexCacheCare/src/ui/mod.rs`
- [X] T019 [US2] Implement read-only **View files** modal using virtual `SysListView32` (`LVS_OWNERDATA` + `LVN_GETDISPINFOW`) sorted largest-first with live substring path search/filter and **Review cleanup** modal displaying selected category counts, total size, and category-specific caution warnings (Cancel deletes 0 files) in `CodexCacheCare/src/ui/modals.rs`

**Checkpoint**: User Story 2 scans all 4 tabs accurately, opens 20,000+ files in **View files** without lag, and enforces caution review; `scanner_parity` and `env_and_discovery` pass offline.

---

## Phase 5: User Story 3 - Safe Non-Elevated Best-Effort Cleanup & TOCTOU Protection (Priority: P1)

**Goal**: Implement non-elevated best-effort batch cleanup with Antigravity/Codex running-process guards, full-path TOCTOU symlink/junction/reparse-point verification, scan-snapshot `(bytes, created_filetime, modified_filetime)` validation, `ReadOnly` and >260-char path deletion, Recycle Bin emptying via `SHEmptyRecycleBinW`, bottom-up empty folder pruning, and post-cleanup drive space refresh.

**Independent Test**: Run `safety_and_toctou` offline tests proving post-scan intermediate-directory junction/symlink swaps leave target files untouched (0 unauthorized deletions), snapshot mismatches are skipped, ReadOnly and >260-char physical files delete cleanly, bottom-up pruning preserves scan roots and folders with skipped items, and process guards match exact target process names.

### Tests for User Story 3

- [X] T020 [P] [US3] Write offline safety & TOCTOU integration tests covering intermediate-directory junction/symlink swap between scan and delete, file reparse-point skip, post-scan size/timestamp snapshot mismatch skip, `ReadOnly` physical file deletion, >260-character deeply nested path scan/delete/prune, bottom-up empty directory pruning (preserving scan root and non-empty folders), cooperative cancellation, and Antigravity/Codex process-name matching in `CacheScanner.Check/tests/safety_and_toctou.rs`

### Implementation for User Story 3

- [X] T021 [US3] Implement `ensure_physical_path` (ancestor-to-leaf `FILE_ATTRIBUTE_REPARSE_POINT` check), `delete_verified_file` (full-path check + exact `bytes`/`created_filetime`/`modified_filetime` snapshot verification + post-verification `ReadOnly` clearing + `\\?\` long-path delete), `prune_empty_directories` (deepest-first bottom-up re-verification, never pruning scan roots), `is_target_running` (`Antigravity`, `language_server`, `codex`, `codex-app-server`, `codex-cli`), and `delete_batch` with `SHEmptyRecycleBinW`, throttled progress, and `AtomicBool` cancellation in `CodexCacheCare/src/cleaner.rs`
- [X] T022 [US3] Wire confirmed cleanup background `std::thread` worker, running-process block warning dialog, live progress/cancel UI, final removed/skipped/pruned summary status, and automatic **System drive space** card refresh with freed-bytes delta in `CodexCacheCare/src/ui/mod.rs` and `CodexCacheCare/src/ui/dashboard.rs`

**Checkpoint**: User Story 3 performs safe non-elevated cleanup with full TOCTOU protection and passes all `safety_and_toctou` offline tests.

---

## Phase 6: User Story 4 - Background GitHub Releases SHA-256 Auto-Updater (Priority: P2)

**Goal**: Implement one-shot background update check on launch against `phonewinttun-dev/cache-cleaner`, dismissible update notification banner, trusted HTTPS host allowlist, `SHA256SUMS.txt` download + constant-time SHA-256 verification, active-operation guard, and silent Inno Setup upgrade launch.

**Independent Test**: Run `updater_verification` offline tests (version parsing/normalization, draft/prerelease filtering, trusted-host HTTPS allowlist, `SHA256SUMS.txt` parsing, valid vs tampered SHA-256 verification and temp file deletion) and verify offline launch shows 0 error dialogs and **Update now** is disabled during active scans/cleanups.

### Tests for User Story 4

- [X] T023 [P] [US4] Write offline updater tests covering `AppVersion::parse` (`v2.0.0`, `1.3.0`, `1.3.0.0`, `-beta`, invalid), `is_trusted_release_url` (HTTPS + allowlist vs HTTP/untrusted hosts), `parse_latest_release_json` (draft/prerelease rejection, missing assets), `parse_checksum_manifest`, and `verify_file_sha256` (valid match, tampered file mismatch, missing entry) in `CacheScanner.Check/tests/updater_verification.rs`

### Implementation for User Story 4

- [X] T024 [US4] Implement `AppVersion`, `ReleaseInfo`, `is_trusted_release_url` (`github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com` over `https://` only), `parse_latest_release_json`, `parse_checksum_manifest`, `verify_file_sha256` (constant-time 32-byte comparison), `check_for_update` (10s timeout, silent error handling), `download_and_verify_installer` (post-redirect host check, 1 MiB manifest cap, throttled progress, immediate temp deletion on failure), and `launch_installer` (`/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS`) in `CodexCacheCare/src/updater.rs`
- [X] T025 [US4] Wire one-shot startup background update check, dismissible update banner (**Update now**, **View release notes** via `ShellExecuteW`, live download progress bar, error state with manual download link), and disable **Update now** while scan or cleanup is running in `CodexCacheCare/src/ui/dashboard.rs` and `CodexCacheCare/src/ui/mod.rs`

**Checkpoint**: User Story 4 notifies, downloads, verifies SHA-256, and launches upgrades safely; `updater_verification` passes offline.

---

## Phase 7: User Story 5 - Automated Offline Test Suite & Windows Installer/Release Pipeline (Priority: P2)

**Goal**: Provide a runnable offline check CLI in `CacheScanner.Check/`, retire legacy `.NET` project files cleanly, update Inno Setup (`scripts/installer.iss`) for `v2.0.0` with legacy v1.3.0 runtime cleanup on upgrade, and update GitHub Actions (`.github/workflows/release.yml`) with a hard `<10 MB` installer size gate and `SHA256SUMS.txt` generation.

**Independent Test**: Run `cargo test --workspace`, `cargo run -p cache_scanner_check`, `cargo build --release -p codex_cache_care`, and `ISCC.exe scripts\installer.iss` locally to confirm 100% offline test pass and `CacheCare-Setup-x64.exe` `< 10,485,760` bytes.

### Implementation for User Story 5

- [X] T026 [US5] Implement runnable offline verification runner executing key scanner, env-var, TOCTOU, and updater self-checks (parity with former `CacheScanner.Check/Program.cs`) in `CacheScanner.Check/src/main.rs`
- [X] T027 [US5] Update Inno Setup script to preserve `AppId={{C3DD3636-2126-49B6-AE3E-3B2508DD723A}}`, `DefaultDirName={localappdata}\Programs\CacheCare`, `PrivilegesRequired=lowest`, and `SetupIconFile=..\CodexCacheCare\Assets\CacheCare.ico`, and add `[InstallDelete]` entries using `Type: files` for legacy v1.3.0 `.NET`/`WinAppSDK` files (`*.dll`, `*.pri`, `*.winmd`, `*.mui`, `*.deps.json`, `*.runtimeconfig.json`, `*.xbf`) and `Type: filesandordirs` for legacy subdirectories (`en-us`, `runtimes`, `Assets`) on in-place upgrade in `scripts/installer.iss`
- [X] T028 [US5] Update GitHub Actions release workflow to install Rust `x86_64-pc-windows-msvc`, run `cargo test --workspace` and `cargo run -p cache_scanner_check`, build `cargo build --release -p codex_cache_care`, compile `scripts\installer.iss`, enforce strict `<10 MB` (`< 10485760` bytes) installer size gate, package `CacheCare-portable-x64.zip`, and generate `SHA256SUMS.txt` in `.github/workflows/release.yml`
- [X] T029 [US5] Retire legacy `.NET` files (`CodexCacheCare/CodexCacheCare.csproj`, `CodexCacheCare/App.xaml`, `CodexCacheCare/App.xaml.cs`, `CodexCacheCare/MainWindow.xaml`, `CodexCacheCare/MainWindow.xaml.cs`, `CodexCacheCare/CacheEnvironment.cs`, `CodexCacheCare/CacheScanner.cs`, `CodexCacheCare/UpdateChecker.cs`, `CacheScanner.Check/CacheScanner.Check.csproj`, `CacheScanner.Check/Program.cs`, `global.json`) and remove leftover `.NET` build directories (`CodexCacheCare/bin/`, `CodexCacheCare/obj/`, `CacheScanner.Check/bin/`, `CacheScanner.Check/obj/`) after confirming Rust parity and tests pass

**Checkpoint**: Workspace builds cleanly with zero `.NET` dependencies, all offline tests pass, and `CacheCare-Setup-x64.exe` is strictly `<10 MB`.

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: Documentation alignment, compiler/clippy cleanliness, and full end-to-end validation per `quickstart.md`.

- [X] T030 [P] Update user-facing documentation (`README.md`) to reflect native Windows x64 Rust build (`v2.0.0`, `<10 MB` installer, zero `.NET`/WinAppSDK runtimes), `cargo test --workspace`, `cargo build --release`, and Inno Setup packaging in `README.md`
- [X] T031 Run `cargo clippy --workspace --all-targets` and fix any warnings without adding unnecessary complexity across `CodexCacheCare/src/` and `CacheScanner.Check/`
- [X] T032 Execute full `specs/005-rust-native-rewrite/quickstart.md` validation (offline `cargo test --workspace`, `cargo run -p cache_scanner_check`, release build, `ISCC.exe scripts\installer.iss`, `<10 MB` size gate check, and `ProductVersion == 2.0.0` check)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: No dependencies — starts immediately.
- **Phase 2 (Foundational)**: Depends on Phase 1 (`T001`–`T005`) — **BLOCKS** all user stories.
- **Phase 3 (US1 - Launch & Overview)**: Depends on Phase 2 (`T007`–`T009`).
- **Phase 4 (US2 - Scan, Inspect & Review)**: Depends on US1 (`T011`–`T013`).
- **Phase 5 (US3 - Safe Cleanup & TOCTOU)**: Depends on US2 (`T017`–`T019`).
- **Phase 6 (US4 - Auto-Updater)**: Depends on Phase 2 (`T008`) and US1 UI host (`T012`–`T013`); can be developed in parallel with US2/US3 core logic.
- **Phase 7 (US5 - Tests, Installer & CI)**: Depends on US1–US4 completion.
- **Phase 8 (Polish)**: Depends on Phase 7 completion.

### Parallel Opportunities

- **Phase 1**: `T002`, `T003`, `T004`, `T006` can run in parallel after `T001`.
- **Phase 4 (US2)**: `T014` and `T015` (tests) can run in parallel; `T016` and `T019` (modal scaffolding) can overlap cleanly once `T007` is done.
- **Phase 6 (US4)**: `T023` + `T024` (`updater.rs` + tests) have zero dependency on `scanner.rs` or `cleaner.rs` and can run in parallel with Phase 4/5.

---

## Implementation Strategy

### MVP First (Phase 1 → Phase 3 / US1)
1. Complete Setup (`T001`–`T006`) + Foundational (`T007`–`T009`).
2. Complete US1 (`T010`–`T013`) → verify native Win32 launch, `<10 MB` footprint, OS drive space card, and 4-tab bar.

### Full Parity Incremental Delivery
3. Complete US2 (`T014`–`T019`) → full scanning, 7 env-var overrides, virtual **View files**, and **Review cleanup**.
4. Complete US3 (`T020`–`T022`) → TOCTOU-protected cleanup, process guards, Recycle Bin emptying, bottom-up pruning.
5. Complete US4 (`T023`–`T025`) → background GitHub Releases SHA-256 auto-updater.
6. Complete US5 + Polish (`T026`–`T032`) → retire legacy `.NET` files, verify Inno Setup `<10 MB` installer, update CI & `README.md`.

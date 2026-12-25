---

description: "Task list for In-App Update Checker & Safe Self-Updater"
---

# Tasks: In-App Update Checker & Safe Self-Updater

**Input**: Design documents from `/specs/003-auto-update-checker/`
**Prerequisites**: [plan.md](file:///d:/cache-cleaner/specs/003-auto-update-checker/plan.md), [spec.md](file:///d:/cache-cleaner/specs/003-auto-update-checker/spec.md), [research.md](file:///d:/cache-cleaner/specs/003-auto-update-checker/research.md), [data-model.md](file:///d:/cache-cleaner/specs/003-auto-update-checker/data-model.md), [quickstart.md](file:///d:/cache-cleaner/specs/003-auto-update-checker/quickstart.md)

**Tests**: Offline unit checks for version normalization, GitHub release JSON parsing, URL host allowlist, and SHA-256 manifest verification are included in `CacheScanner.Check/Program.cs`.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (`US1`, `US2`, `US3`)
- Exact file paths are included in every task description.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Create feature branch and wire `UpdateChecker.cs` into the non-WinUI test project.

- [X] T001 Create branch `003-auto-update-checker` from `main` and add `<Compile Include="..\CodexCacheCare\UpdateChecker.cs" Link="UpdateChecker.cs" />` in `CacheScanner.Check/CacheScanner.Check.csproj`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core pure-`net10.0` data types, version comparison, URL allowlist, and GitHub release JSON parser.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [X] T002 Create `CodexCacheCare/UpdateChecker.cs` with `ReleaseInfo`, `UpdateCheckResult`, `ChecksumVerificationResult`, `DownloadProgress`, `TryParseVersion` (stripping leading `v` and normalizing 3/4-part versions), `IsTrustedReleaseUrl` (HTTPS-only on `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`), and `ParseLatestReleaseJson` (rejecting drafts/prereleases and untrusted URLs)

**Checkpoint**: Foundation ready — user story implementation can now begin.

---

## Phase 3: User Story 1 - Background Update Detection & Notification Banner (Priority: P1) 🎯 MVP

**Goal**: Quietly check GitHub `/releases/latest` once on app launch without blocking startup, and display a dismissible update notification banner when a strictly newer release exists.

**Independent Test**: Run offline `UpdateChecker` tests in `CacheScanner.Check/Program.cs` for version comparison and JSON parsing; launch `CacheCare` offline and verify 0 startup blocking and 0 error popups.

### Implementation for User Story 1

- [X] T003 [US1] Implement `CheckForUpdateAsync` (10s timeout, `User-Agent: CacheCare/<version>`, silent failure returning no-update on network/timeout/rate-limit errors) in `CodexCacheCare/UpdateChecker.cs`
- [X] T004 [US1] Add dismissible `UpdateBanner` (`InfoBar`) with **Update now** button and **View release notes** link in `CodexCacheCare/MainWindow.xaml` and trigger non-blocking background update check once on startup in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T005 [P] [US1] Add offline unit checks for `TryParseVersion`, `IsTrustedReleaseUrl`, and `ParseLatestReleaseJson` in `CacheScanner.Check/Program.cs`

**Checkpoint**: User Story 1 is functional and independently verifiable.

---

## Phase 4: User Story 2 - Verified Installer Download & Upgrade Launch (Priority: P1)

**Goal**: Download `CacheCare-Setup-x64.exe` and `SHA256SUMS.txt` with live progress, enforce mandatory SHA-256 verification (deleting the file on any failure/mismatch), prevent updates during active scan/cleanup, and launch silent Inno Setup upgrade + clean app exit.

**Independent Test**: Run offline `SHA256SUMS.txt` & `VerifyFileSha256` checks (valid hash passes; tampered file / missing entry fails); verify **Update now** is disabled while busy and displays progress/errors in `MainWindow`.

### Implementation for User Story 2

- [X] T006 [US2] Implement `TryParseChecksumManifest`, `VerifyFileSha256` (constant-time hash comparison), streaming `DownloadAndVerifyInstallerAsync` (validating post-redirect URI host and deleting temp installer on any error or hash mismatch), and `LaunchInstaller` (`/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS`) in `CodexCacheCare/UpdateChecker.cs`
- [X] T007 [US2] Wire **Update now** click handler in `CodexCacheCare/MainWindow.xaml.cs` with busy guard (disabled while `isBusy` or already downloading), live download progress, verified installer launch + `Application.Current.Exit()`, and error banner fallback with manual release link
- [X] T008 [P] [US2] Add offline unit checks for `TryParseChecksumManifest` and `VerifyFileSha256` (valid match, tampered file mismatch, missing filename, malformed manifest) in `CacheScanner.Check/Program.cs`

**Checkpoint**: User Stories 1 and 2 work independently with end-to-end verified upgrade safety.

---

## Phase 5: User Story 3 - Automated Checksum Publishing in Releases (Priority: P2)

**Goal**: Automatically generate and attach `SHA256SUMS.txt` covering `CacheCare-Setup-x64.exe` and `CacheCare-portable-x64.zip` on every GitHub Release.

**Independent Test**: Inspect `.github/workflows/release.yml` to verify `SHA256SUMS.txt` is generated with lowercase SHA-256 hashes and basenames and included in `softprops/action-gh-release` `files:`.

### Implementation for User Story 3

- [X] T009 [P] [US3] Add `Generate SHA-256 checksums` step (`SHA256SUMS.txt` for `CacheCare-Setup-x64.exe` and `CacheCare-portable-x64.zip`) and attach `SHA256SUMS.txt` to GitHub Release assets in `.github/workflows/release.yml`

**Checkpoint**: All 3 user stories are independently functional and verifiable.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Documentation and full build/test verification.

- [X] T010 [P] Update `README.md` to document the built-in update checker and SHA-256 verified self-update behavior
- [X] T011 Run full verification (`dotnet run --project CacheScanner.Check` and `dotnet build CodexCacheCare\CodexCacheCare.csproj -c Debug --no-restore`) per `specs/003-auto-update-checker/quickstart.md`

---

## Dependencies & Execution Order

- **Setup (Phase 1)** → **Foundational (Phase 2)** → **US1 (Phase 3)** → **US2 (Phase 4)** → **Polish (Phase 6)**.
- **US3 (`T009`)** modifies `.github/workflows/release.yml` only and can run in parallel with any user story.
- Within US1 & US2, `CacheScanner.Check/Program.cs` tests (`T005`, `T008`) can run in parallel with `MainWindow.xaml(.cs)` tasks once `UpdateChecker.cs` methods exist.

## Implementation Strategy

- **MVP First**: Phase 1 + Phase 2 + US1 (`T003`–`T005`) delivers safe background update detection and notification banner.
- **Full Delivery**: Add US2 (`T006`–`T008`) for SHA-256 verified one-click upgrade + US3 (`T009`) for automated `SHA256SUMS.txt` publishing in CI.

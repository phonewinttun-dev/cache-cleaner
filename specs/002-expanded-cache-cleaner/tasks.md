---

description: "Task list for Expanded Cache Cleaner with Category File Review & Drive Space Overview"
---

# Tasks: Expanded Cache Cleaner with Category File Review & Drive Space Overview

**Input**: Design documents from `/specs/002-expanded-cache-cleaner/`
**Prerequisites**: [plan.md](file:///d:/cache-cleaner/specs/002-expanded-cache-cleaner/plan.md), [spec.md](file:///d:/cache-cleaner/specs/002-expanded-cache-cleaner/spec.md), [research.md](file:///d:/cache-cleaner/specs/002-expanded-cache-cleaner/research.md), [data-model.md](file:///d:/cache-cleaner/specs/002-expanded-cache-cleaner/data-model.md), [quickstart.md](file:///d:/cache-cleaner/specs/002-expanded-cache-cleaner/quickstart.md)

**Tests**: Automated scanner, safety, pruning, cancellation, and drive-space verification checks are included in `CacheScanner.Check/Program.cs`.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (`US1`, `US2`, `US3`, `US4`, `US5`)
- Exact file paths are included in every task description.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Verify baseline tests and restore WinUI 3 build packages before code changes.

- [X] T001 Verify baseline scanner checks via `dotnet run --project CacheScanner.Check` and restore WinUI 3 packages via `dotnet restore CodexCacheCare\CodexCacheCare.csproj`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core data model, fast reparse-safe scanner/pruner engine, progress/cancel plumbing, and 4-target UI shell required by all user stories.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [X] T002 Expand `CacheTarget` (`Antigravity`, `Codex`, `System`, `Developer`), `CacheKind` (all 18 values from `data-model.md`), `CacheFile` (adding `RootPath`), `RecycleBinStats`, `ScanResult`, `OperationProgress`, `CleanupOutcome`, and `DriveSpaceInfo` in `CodexCacheCare/CacheScanner.cs`
- [X] T003 Optimize folder traversal in `CodexCacheCare/CacheScanner.cs` to validate root ancestors once via `EnsurePhysicalPath` and check `FileAttributes.ReparsePoint` per child via `DirectoryInfo.EnumerateFileSystemInfos()`, adding throttled (~100ms) `IProgress<OperationProgress>?` and `CancellationToken` support
- [X] T004 Implement unified `DeleteBatch` cleanup routine in `CodexCacheCare/CacheScanner.cs` enforcing target-aware `IsTargetRunning` guard (`Antigravity` and `Codex` only), per-file reparse-point + TOCTOU verification, graceful locked-file skipping, bottom-up empty subdirectory pruning (stopping strictly below `RootPath`), progress reporting, and cancellation
- [X] T005 Update `SelectorBar` (`Antigravity`, `Codex`, `System & Temp`, `Dev Caches`), refactor `TargetChanged`, `ApplyTargetCopy`, and `TargetName` for all 4 targets with clean tab-switch state reset, add live progress indicator + Cancel button, and introduce `CategoryDescriptor` (`Warning`, `IsCaution`) in `CodexCacheCare/MainWindow.xaml` and `CodexCacheCare/MainWindow.xaml.cs`

**Checkpoint**: Foundation ready — user story implementation can now begin.

---

## Phase 3: User Story 1 - Inspect Category Files & Receive Safe-Removal Warnings (Priority: P1) 🎯 MVP

**Goal**: Let users open a responsive read-only file inspection dialog (largest-first + path search/filter) for any non-empty category and display tailored per-category safety warnings in the confirmation dialog before permanent deletion.

**Independent Test**: Scan any target, click **View files** on a populated category to verify sorted paths, sizes, timestamps, and search filter; click **Review cleanup** to verify category-specific safety warnings appear and cancelling deletes zero files.

### Implementation for User Story 1

- [X] T006 [US1] Add a **View files** inspection button (disabled when empty) and explicit caution badge (when `IsCaution` is true) to each category row in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T007 [US1] Implement the read-only Category File Review `ContentDialog` with a virtualized `ListView` sorted largest-first (`OrderByDescending(f => f.Bytes)`), path substring search `TextBox`, category summary header, and Recycle Bin shell-managed note in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T008 [US1] Upgrade `ReviewClicked` confirmation dialog in `CodexCacheCare/MainWindow.xaml.cs` to display every selected category's file count, size, and tailored safety warning (caution warnings, app-close notice, package re-download notice, locked-file skip notice, permanent Recycle Bin notice) before executing deletion

**Checkpoint**: User Story 1 is functional and independently verifiable.

---

## Phase 4: User Story 2 - Clean Missing Antigravity Caches & Caution Items (Priority: P1)

**Goal**: Expand Antigravity scanning to include `Partitions\*\(Cache|Code Cache|GPUCache|DawnWebGPUCache|DawnGraphiteCache|Shared Dictionary)`, `GrShaderCache`, `ShaderCache`, `Crashpad`, agent `log`, plus two separate unchecked-by-default caution categories (`Agent worktrees` and `Webview IndexedDB`), while keeping all protected user/webview data untouched.

**Independent Test**: Run `dotnet run --project CacheScanner.Check` with Antigravity partition, crashpad, shader, worktree, IndexedDB, protected-data, and symlink fixtures; verify only targeted categories are scanned/cleaned and protected data remains 100% intact.

### Implementation for User Story 2

- [X] T009 [US2] Expand `ScanAntigravity` in `CodexCacheCare/CacheScanner.cs` to scan `Partitions\*\(Cache|Code Cache|GPUCache|DawnWebGPUCache|DawnGraphiteCache|Shared Dictionary)`, `GrShaderCache`, `ShaderCache` (`AntigravityDesktop`), `Crashpad` (`AntigravityApp`), agent `log` (`AntigravityAgent`), `worktrees` (`AntigravityWorktrees`), and `Partitions\*\IndexedDB` (`AntigravityIndexedDb`) while excluding protected paths
- [X] T010 [US2] Register `Agent worktrees` and `Webview IndexedDB` as separate unchecked-by-default caution categories with tailored warnings and updated Antigravity protected-data copy in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T011 [P] [US2] Add Antigravity partition cache, `Crashpad`, `GrShaderCache`, `ShaderCache`, agent `log`, `worktrees`, `IndexedDB`, protected-data exclusion, and directory-junction/reparse-point exclusion assertions in `CacheScanner.Check/Program.cs`

**Checkpoint**: User Stories 1 and 2 work independently with full Antigravity coverage.

---

## Phase 5: User Story 3 - Clean Windows System & Temp Files and Recycle Bin (Priority: P1)

**Goal**: Provide the **System & Temp** target scanning `%TEMP%`, `C:\Windows\Temp`, `C:\Windows\SoftwareDistribution\Download`, `CrashDumps`/`Minidump`/`WER`, and `C:\` Recycle Bin via Win32 Shell APIs, skipping locked/in-use files gracefully.

**Independent Test**: Switch to **System & Temp**, scan and clean temp files while apps are running, verify locked files are skipped and reported without aborting cleanup, and verify Recycle Bin stats/empty use Shell APIs.

### Implementation for User Story 3

- [X] T012 [US3] Implement `SHQueryRecycleBinW` / `SHEmptyRecycleBinW` across `"C:\\"` and `"D:\\"` (for each present drive, aggregating counts/bytes and handling `E_UNEXPECTED` as benign empty) and `ScanSystem` (`SystemUserTemp`, `SystemWindowsTemp`, `SystemWindowsUpdate`, `SystemCrashAndWer`, `SystemRecycleBin`) in `CodexCacheCare/CacheScanner.cs`
- [X] T013 [US3] Wire `CacheTarget.System` path resolution, category descriptors/warnings, Recycle Bin inspection/empty flow, and removed-vs-skipped status reporting in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T014 [P] [US3] Add System & Temp fixture scanning, locked-file skipping, and bottom-up empty subdirectory pruning assertions (preserving root folder and non-empty folders) in `CacheScanner.Check/Program.cs`

**Checkpoint**: User Story 3 is functional and independently verifiable.

---

## Phase 6: User Story 4 - Clean Developer Package Caches (Priority: P1)

**Goal**: Provide the **Dev Caches** target scanning NuGet, npm, Gradle, Maven, and pip caches with live progress feedback, working cancellation, and empty subdirectory pruning.

**Independent Test**: Switch to **Dev Caches**, start a scan, verify live progress and Cancel responsiveness, inspect category files, and verify package re-download warnings appear before cleanup.

### Implementation for User Story 4

- [X] T015 [US4] Implement `ScanDeveloper` (`DevNuGet`, `DevNpm`, `DevGradle`, `DevMaven`, `DevPip`) in `CodexCacheCare/CacheScanner.cs` with progress and cancellation support
- [X] T016 [US4] Wire `CacheTarget.Developer` path resolution, category descriptors with package re-download warnings, live progress updates, and Cancel button lifecycle (`CancellationTokenSource`) in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T017 [P] [US4] Add Dev Caches fixture scanning and `CancellationToken` cancellation assertions in `CacheScanner.Check/Program.cs`

**Checkpoint**: User Story 4 is functional and independently verifiable.

---

## Phase 7: User Story 5 - C: Drive Space Overview Card (Priority: P2)

**Goal**: Display a live **C: Drive Space** overview card showing Used / Free / Total space on launch and automatically refreshing after cleanup to highlight space freed.

**Independent Test**: Launch `CodexCacheCare` and verify `C:` Used, Free, Total, and usage bar render immediately; run a cleanup and verify the card refreshes with updated Free space and freed delta.

### Implementation for User Story 5

- [X] T018 [US5] Implement `GetDriveSpace(string driveName = "C")` using `System.IO.DriveInfo` in `CodexCacheCare/CacheScanner.cs`
- [X] T019 [US5] Add the `C:` Drive Space Overview card (Used / Free / Total, `ProgressBar`, Freed delta) in `CodexCacheCare/MainWindow.xaml` and refresh it on startup and after every cleanup in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T020 [P] [US5] Add `GetDriveSpace("C")` sanity check in `CacheScanner.Check/Program.cs`

**Checkpoint**: All 5 user stories are independently functional and verifiable.

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: Documentation and full end-to-end validation.

- [X] T021 [P] Update `README.md` to document all 4 targets (`Antigravity`, `Codex`, `System & Temp`, `Dev Caches`), caution categories, Category File Review, and the `C:` Drive Space card
- [X] T022 Run full verification (`dotnet run --project CacheScanner.Check` and `dotnet build CodexCacheCare\CodexCacheCare.csproj -c Debug`) per `specs/002-expanded-cache-cleaner/quickstart.md`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — run first.
- **Foundational (Phase 2)**: Depends on Phase 1 — blocks all user stories.
- **User Stories (Phases 3–7)**: All depend on Phase 2.
  - Sequential recommended order: **US1 (P1)** → **US2 (P1)** → **US3 (P1)** → **US4 (P1)** → **US5 (P2)**.
  - Within each story, `CacheScanner.Check/Program.cs` tasks (`[P]`) can be written in parallel with `MainWindow.xaml.cs` tasks once the `CacheScanner.cs` task in that story is complete.
- **Polish (Phase 8)**: Depends on all desired user stories being complete.

### Parallel Opportunities

- `T011` (`CacheScanner.Check/Program.cs`) can run in parallel with `T010` (`MainWindow.xaml.cs`) once `T009` completes.
- `T014` (`CacheScanner.Check/Program.cs`) can run in parallel with `T013` (`MainWindow.xaml.cs`) once `T012` completes.
- `T017` (`CacheScanner.Check/Program.cs`) can run in parallel with `T016` (`MainWindow.xaml.cs`) once `T015` completes.
- `T020` (`CacheScanner.Check/Program.cs`) can run in parallel with `T019` (`MainWindow.xaml(.cs)`) once `T018` completes.

---

## Implementation Strategy

### MVP First (User Story 1 + User Story 2)

1. Complete Phase 1 (Setup) + Phase 2 (Foundational).
2. Complete Phase 3 (US1: Category File Review & Safe-Removal Warnings) + Phase 4 (US2: Antigravity Missing Caches & Caution Categories).
3. Validate via `dotnet run --project CacheScanner.Check` and WinUI build.

### Incremental Delivery

1. Add Phase 5 (US3: System & Temp + Recycle Bin).
2. Add Phase 6 (US4: Dev Caches + Progress/Cancel).
3. Add Phase 7 (US5: C: Drive Space Overview Card).
4. Complete Phase 8 (README + full verification).

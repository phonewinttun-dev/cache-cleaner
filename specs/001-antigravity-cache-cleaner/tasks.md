---

description: "Task list for Antigravity-Focused Dual-Target Cache Cleaner"
---

# Tasks: Antigravity-Focused Dual-Target Cache Cleaner

**Input**: Design documents from `/specs/001-antigravity-cache-cleaner/`
**Prerequisites**: [plan.md](file:///d:/cache-cleaner/specs/001-antigravity-cache-cleaner/plan.md), [spec.md](file:///d:/cache-cleaner/specs/001-antigravity-cache-cleaner/spec.md), [research.md](file:///d:/cache-cleaner/specs/001-antigravity-cache-cleaner/research.md), [data-model.md](file:///d:/cache-cleaner/specs/001-antigravity-cache-cleaner/data-model.md), [quickstart.md](file:///d:/cache-cleaner/specs/001-antigravity-cache-cleaner/quickstart.md)

**Tests**: Verification checks are included in `CacheScanner.Check/Program.cs` to validate scanner scope, protected-data exclusion, TOCTOU protection, and deletion behavior.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (`US1`, `US2`, `US3`)
- Exact file paths are included in every task description.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Confirm baseline build and existing verification checks pass before modifying code.

- [X] T001 Verify baseline scanner checks pass via `dotnet run --project CacheScanner.Check` in `CacheScanner.Check/CacheScanner.Check.csproj`
- [ ] T002 Verify baseline WinUI 3 app builds cleanly via `dotnet build CodexCacheCare` in `CodexCacheCare/CodexCacheCare.csproj` *(blocked by NuGet download timeout for `Microsoft.Windows.AI.MachineLearning.2.1.1`)*

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core enum and data model extensions in `CacheScanner.cs` required by all user stories.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [X] T003 Add `CacheTarget` enum (`Antigravity`, `Codex`) and extend `CacheKind` enum (`AntigravityDesktop`, `AntigravityApp`, `AntigravityAgent`, `Desktop`, `Backups`, `Models`) in `CodexCacheCare/CacheScanner.cs`
- [X] T004 Refactor folder-scanning helpers (`ScanFolder`, `AddFile`, `Inspect`) in `CodexCacheCare/CacheScanner.cs` so both Antigravity and Codex scan methods share the same physical-path and metadata-capture logic without duplication

**Checkpoint**: Foundation ready — user story implementation can now begin.

---

## Phase 3: User Story 1 - Scan and Clear Antigravity Caches (Priority: P1) 🎯 MVP

**Goal**: Enable scanning, inspecting, selecting, and permanently deleting rebuildable Antigravity caches (`Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `.old-*` backups, `CachedData`, `CachedExtensionVSIXs`, `logs`, and `.gemini\antigravity` runtime `cache`, `crashes`, `browser_recordings`) while keeping `conversations`, `brain`, `knowledge`, `User`, `Local Storage`, `Session Storage`, `Preferences`, and `mcp_config.json` untouched, with Antigravity focused by default.

**Independent Test**: Run `dotnet run --project CacheScanner.Check` with Antigravity fixture directories to verify only rebuildable Antigravity categories are scanned and protected directories are excluded; launch `CodexCacheCare` and verify Antigravity is displayed by default with its 3 categories.

### Implementation for User Story 1

- [X] T005 [US1] Implement `ScanAntigravity(string agyProfile, string geminiAgyHome)` in `CodexCacheCare/CacheScanner.cs` to scan `AntigravityDesktop` (`Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache` and `.old-YYYYMMDD-HHmmss-fff` backups), `AntigravityApp` (`CachedData`, `CachedExtensionVSIXs`, `logs`), and `AntigravityAgent` (`cache`, `crashes`, `browser_recordings`) while excluding all other paths
- [X] T006 [US1] Add Antigravity category descriptors (`AntigravityDesktop`, `AntigravityApp`, `AntigravityAgent`) and Antigravity default path resolution (`%APPDATA%\Antigravity` and `%USERPROFILE%\.gemini\antigravity`) in `CodexCacheCare/MainWindow.xaml.cs`
- [X] T007 [US1] Update header copy, protected-data notice, and default category rendering in `CodexCacheCare/MainWindow.xaml` and `CodexCacheCare/MainWindow.xaml.cs` to present Antigravity as the primary/default experience
- [X] T008 [P] [US1] Add Antigravity scan and protected-data exclusion fixture assertions (`conversations`, `brain`, `knowledge`, `User`, `Local Storage`, `mcp_config.json`) in `CacheScanner.Check/Program.cs`

**Checkpoint**: User Story 1 is functional and independently verifiable.

---

## Phase 4: User Story 2 - Dual-Target Support for Antigravity and Codex (Priority: P2)

**Goal**: Allow switching between **Antigravity** (default/primary) and **Codex** (secondary) within the same window, keeping each target's scan results, selection counts, and protected-data notices isolated.

**Independent Test**: Switch the target selector between Antigravity and Codex in `CodexCacheCare`, run scans on each target, and verify categories, counts, sizes, and protected-data notices reflect only the active target without mixing selections.

### Implementation for User Story 2

- [X] T009 [US2] Add a `SelectorBar` (`TargetSelector`) with **Antigravity** (`IsSelected="True"`) and **Codex** items to the dashboard header in `CodexCacheCare/MainWindow.xaml`
- [X] T010 [US2] Wire `TargetSelector.SelectionChanged` in `CodexCacheCare/MainWindow.xaml.cs` to update `activeTarget`, reset `scan`/`hasScan` state cleanly, update subtitle, protected-data notice, and `InfoBar`, and re-render only the active target's categories
- [X] T011 [US2] Route `ScanCache()` in `CodexCacheCare/MainWindow.xaml.cs` to call `CacheScanner.ScanAntigravity(...)` or `CacheScanner.Scan(...)` based on `activeTarget`, and disable `TargetSelector` during busy states in `SetBusy(bool busy)`

**Checkpoint**: User Stories 1 and 2 both work independently with clean target isolation.

---

## Phase 5: User Story 3 - Running Process Guard and File Integrity Protection (Priority: P3)

**Goal**: Prevent file deletion when the active target's processes are running (`Antigravity` / `language_server` for Antigravity; `codex` / `codex-app-server` / `codex-cli` for Codex) and preserve symlink/reparse-point and TOCTOU file-integrity checks.

**Independent Test**: Attempt cleanup while Antigravity is running to verify the warning blocks deletion; run `dotnet run --project CacheScanner.Check` to verify modified-file TOCTOU rejection and reparse-point exclusion.

### Implementation for User Story 3

- [X] T012 [US3] Replace `CodexIsRunning()` with target-aware `IsTargetRunning(CacheTarget target)` in `CodexCacheCare/CacheScanner.cs` checking `Antigravity` and `language_server` for `CacheTarget.Antigravity`, and `codex`, `codex-app-server`, `codex-cli` for `CacheTarget.Codex`
- [X] T013 [US3] Update `ReviewClicked` in `CodexCacheCare/MainWindow.xaml.cs` to call `CacheScanner.IsTargetRunning(activeTarget)` and display target-specific confirmation and running-process warning messages
- [X] T014 [P] [US3] Verify TOCTOU modified-file rejection and reparse-point exclusion for Antigravity cache files in `CacheScanner.Check/Program.cs`

**Checkpoint**: All user stories (US1, US2, US3) are implemented and independently verifiable.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Documentation, accessibility, and final end-to-end validation.

- [X] T015 [P] Update `README.md` to document Antigravity-focused dual-target cleanup scope and protected data boundaries
- [ ] T016 Run full verification (`dotnet run --project CacheScanner.Check` passed; `dotnet build CodexCacheCare` pending NuGet restore of `Microsoft.Windows.AI.MachineLearning.2.1.1`) per `specs/001-antigravity-cache-cleaner/quickstart.md`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — run first to establish clean baseline.
- **Foundational (Phase 2)**: Depends on Phase 1 — blocks all user stories.
- **User Stories (Phase 3–5)**: All depend on Foundational (Phase 2).
  - Recommended sequential order: **US1 (P1)** → **US2 (P2)** → **US3 (P3)**.
- **Polish (Phase 6)**: Depends on completion of US1, US2, and US3.

### Parallel Opportunities

- Within **US1**: `T008` (`CacheScanner.Check/Program.cs`) can be written in parallel once `T005` (`CacheScanner.cs`) is complete.
- Within **US3**: `T014` (`CacheScanner.Check/Program.cs`) can run in parallel with `T013` (`MainWindow.xaml.cs`) once `T012` is complete.
- Within **Phase 6**: `T015` (`README.md`) can be updated in parallel with final code checks before `T016`.

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1 (Setup) + Phase 2 (Foundational).
2. Complete Phase 3 (User Story 1: Antigravity scanning, categories, and default focus).
3. Validate with `dotnet run --project CacheScanner.Check` and `dotnet build CodexCacheCare`.

### Incremental Delivery

1. Add Phase 4 (User Story 2: `SelectorBar` dual-target switching to Codex).
2. Add Phase 5 (User Story 3: target-scoped `IsTargetRunning` guard and TOCTOU checks).
3. Finish with Phase 6 (README update and final verification).

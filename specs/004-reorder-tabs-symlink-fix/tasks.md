---
description: "Dependency-ordered task list for Reorder Cleanup Tabs, Full-Path Link Safety & Cross-Device Windows Discovery"
---

# Tasks: Reorder Cleanup Tabs, Full-Path Link Safety & Cross-Device Windows Discovery

**Input**: Design documents from `/specs/004-reorder-tabs-symlink-fix/`

**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/cache-environment-and-scanner.md`, `quickstart.md`

**Tests**: Automated security and cross-device verification tests in `CacheScanner.Check/Program.cs` are included because they are explicitly required by `spec.md` (`FR-007`, `SC-002`, `SC-003`, `SC-005`, `SC-006`, `SC-007`).

**Organization**: Tasks are grouped by user story (`US1`, `US2`, `US3`) so each story can be implemented and validated independently.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: Maps to user stories in `spec.md` (`US1`, `US2`, `US3`)
- Exact file paths are included in every task description

## Path Conventions

- Desktop application: `CodexCacheCare/`
- Linked verification harness: `CacheScanner.Check/`
- Documentation: `README.md`

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Manifest configuration required for cross-device Windows long-path awareness

- [X] T001 [P] Add `<longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>` inside `<windowsSettings>` in `CodexCacheCare/app.manifest`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Pure `net10.0` cross-device discovery and path resolution module shared by `CodexCacheCare` and `CacheScanner.Check`

- [X] T002 Create pure `net10.0` `DeviceEnvironment`, `CodexLocations`, and `CacheEnvironment` (`Discover`, `DiscoverFixedDrives`, `FormatDriveList`, `ResolveSystemRoots`, `ResolveAntigravityPaths`, `ResolveCodexPaths`, `ResolveDeveloperRoots`) in `CodexCacheCare/CacheEnvironment.cs` enforcing fully-qualified path validation (`Path.IsPathFullyQualified`), bare-drive-root rejection, `GRADLE_USER_HOME\caches` scoping, `SystemUserTemp` resolution of active `TempDir` alongside `%LOCALAPPDATA%\Temp` (deduplicated), case-insensitive root deduplication, and `[SystemDriveRoot]` fallback when drive enumeration returns empty
- [X] T003 Link `..\CodexCacheCare\CacheEnvironment.cs` as a compiled source file in `CacheScanner.Check/CacheScanner.Check.csproj`

**Checkpoint**: Foundation module compiles cleanly under pure `net10.0` and is ready for all user stories

---

## Phase 3: User Story 1 - Reordered Target Tabs (Priority: P1) [MVP]

**Goal**: Display top tabs in exact order `System & Temp` (default on launch), `Antigravity`, `Codex`, `Dev Caches` with consistent startup UI copy

**Independent Test**: Build and launch `CodexCacheCare`, verify left-to-right tab order is `System & Temp`, `Antigravity`, `Codex`, `Dev Caches`, confirm `System & Temp` is selected on startup with matching header/subtitle/status/protected-data copy, and verify switching tabs resets scan state cleanly

### Implementation for User Story 1

- [X] T004 [US1] Reorder `TargetSelector` `SelectorBarItem` elements to `SystemTab` (`IsSelected="True"`), `AntigravityTab`, `CodexTab`, `DeveloperTab`, update initial startup copy (`HeaderTitle`, `Subtitle`, `Status`, `ProtectedData`) to **System & Temp**, add `x:Name="DriveSpaceTitle"` to the drive card header, and update `DriveSpaceBar` default `AutomationProperties.Name` to a non-hardcoded label in `CodexCacheCare/MainWindow.xaml`
- [X] T005 [US1] Set initial `activeTarget = CacheTarget.System` and align `TargetChanged` tab selection mapping with the new order in `CodexCacheCare/MainWindow.xaml.cs`

**Checkpoint**: User Story 1 is independently buildable and verifiable in the desktop UI

---

## Phase 4: User Story 2 - Full-Path Link & Junction Protection During Batch Cleanup (Priority: P1)

**Goal**: Close the batch-delete TOCTOU intermediate-directory symlink/junction vulnerability and ensure safe post-verification `ReadOnly` deletion and empty-directory pruning

**Independent Test**: Run `dotnet run --project CacheScanner.Check` and verify a post-scan intermediate-directory NTFS junction swap leaves external target files untouched (`SkippedFiles` incremented) while legitimate sibling files and verified physical `ReadOnly` files are cleaned

### Implementation & Verification for User Story 2

- [X] T006 [US2] Harden `DeleteVerifiedFile`, `DeleteBatch`, and `PruneEmptyDirectories` in `CodexCacheCare/CacheScanner.cs` to call `EnsurePhysicalPath(entry.Path)` immediately before any attribute modification or deletion for every file (removing the root-only `verifiedRoots`/`failedRoots` cache), clear `FileAttributes.ReadOnly` only after full-path reparse-point and snapshot metadata verification succeed, and verify `EnsurePhysicalPath(dir)` before clearing `ReadOnly` and deleting each empty subdirectory
- [X] T007 [US2] Upgrade `TryCreateJunction` to create standard-user NTFS junctions (`mklink /J` with `Directory.CreateSymbolicLink` fallback) and add a post-scan TOCTOU intermediate-directory junction swap regression test in `CacheScanner.Check/Program.cs` asserting external target files stay intact, the swapped junction directory itself is preserved (not pruned/deleted), linked entries increment `SkippedFiles`, and valid physical sibling files and empty physical subdirectories are deleted and pruned

**Checkpoint**: User Story 2 security fix is verified deterministically on a standard non-elevated Windows account

---

## Phase 5: User Story 3 - Consistent Cross-Device Windows Path & Drive Discovery (Priority: P1)

**Goal**: Eliminate all hardcoded `C:`/`D:`/`C:\Windows`/`C:\ProgramData` paths, auto-discover OS folders and local fixed drives on launch, and honor standard environment-variable cache overrides consistently across Windows devices

**Independent Test**: Run `dotnet run --project CacheScanner.Check` to verify simulated single-drive, multi-drive (`C:`, `D:`, `E:`), and non-`C:` (`D:\Windows`) layouts, all 7 environment-variable overrides (including dedup and invalid/bare-root rejection), `ReadOnly` deletion, and >260-char nested path scan/delete/prune; launch desktop app to verify dynamic drive space and Recycle Bin labels

### Implementation & Verification for User Story 3

- [X] T008 [US3] Update `ScanCodex` (add `IEnumerable<string> codexHomes` overload while preserving the single-home overload), `ScanSystem`, and `DeleteBatch` in `CodexCacheCare/CacheScanner.cs` to accept `IReadOnlyList<string>? recycleBinDrives` defaulting to `CacheEnvironment.DiscoverFixedDrives()` and remove hardcoded `RecycleBinDrives = ["C:\\", "D:\\"]`
- [X] T009 [US3] Wire startup `CacheEnvironment.Discover()`, dynamic `DriveSpaceTitle` (`"{SystemDriveLabel} Drive space"`), `DriveSpaceBar` `AutomationProperties.Name`, `RefreshDriveSpace` (`GetDriveSpace(device.SystemDriveRoot)` + dynamic error text), `ReviewClicked` (`freeBefore`/`freeAfter` `GetDriveSpace(device.SystemDriveRoot)` + dynamic Recycle Bin emptied status text), `ApplyTargetCopy` subtitle, `ShowCategoryFilesAsync` Recycle Bin inspection text, dynamic `SystemWindowsTemp` & Recycle Bin category descriptions/warnings using `CacheEnvironment.FormatDriveList(device.RecycleBinDrives)`, and `CacheEnvironment.Resolve*` root resolution into `CodexCacheCare/MainWindow.xaml.cs`
- [X] T010 [US3] Add automated verification checks in `CacheScanner.Check/Program.cs` covering verified physical `ReadOnly` file deletion without admin, >260-character nested directory/file scan, delete, and prune, simulated single-drive / multi-drive / non-`C:` OS discovery and path resolution, and all 7 environment-variable overrides (`CODEX_HOME`, `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`) including case-insensitive deduplication and rejection of empty, relative, malformed, and bare-root values

**Checkpoint**: All three user stories work together cleanly and pass automated verification

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Documentation alignment and end-to-end build/verification pass

- [X] T011 [P] Update `README.md` to reflect the new tab order (`System & Temp`, `Antigravity`, `Codex`, `Dev Caches`), **System & Temp** startup default, dynamic OS drive/folder and fixed-drive Recycle Bin discovery, full-path TOCTOU link safety, and supported environment-variable overrides
- [X] T012 Run `dotnet run --project CacheScanner.Check` and `dotnet build CodexCacheCare\CodexCacheCare.csproj`, verify 0 errors and 0 warnings, and confirm all criteria in `specs/004-reorder-tabs-symlink-fix/quickstart.md`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1 — `T001`)**: No dependencies; can run in parallel with `T002`.
- **Foundational (Phase 2 — `T002` → `T003`)**: `T003` depends on `T002`; blocks `T008` and `T009`.
- **User Story 1 (`T004` → `T005`)**: Independent of `T006`–`T008`; can run right after Phase 1/2.
- **User Story 2 (`T006` → `T007`)**: Modifies `CacheScanner.cs` and `CacheScanner.Check/Program.cs`; independent of `MainWindow.xaml(.cs)`.
- **User Story 3 (`T008` → `T009`, `T010`)**: `T008` builds on `T002` and `T006` (same file `CacheScanner.cs`); `T009` builds on `T005` and `T008` (same file `MainWindow.xaml.cs`); `T010` builds on `T003`, `T007`, and `T008` (same file `CacheScanner.Check/Program.cs`).
- **Polish (Phase 6 — `T011`, `T012`)**: `T011` (`README.md`) can run in parallel with Phase 5; `T012` runs last after all implementation tasks complete.

### Parallel Opportunities

```text
# Parallel batch 1 (different files):
T001 (CodexCacheCare/app.manifest)
T002 (CodexCacheCare/CacheEnvironment.cs)
T004 (CodexCacheCare/MainWindow.xaml)

# Parallel batch 2 (after batch 1):
T003 (CacheScanner.Check/CacheScanner.Check.csproj)
T006 + T008 (CodexCacheCare/CacheScanner.cs - sequential in same file)
T011 (README.md)

# Parallel batch 3 (after batch 2):
T005 + T009 (CodexCacheCare/MainWindow.xaml.cs - sequential in same file)
T007 + T010 (CacheScanner.Check/Program.cs - sequential in same file)

# Final verification:
T012 (dotnet run --project CacheScanner.Check + dotnet build CodexCacheCare\CodexCacheCare.csproj)
```

---

## Implementation Strategy

### MVP First (User Story 1)
1. Complete `T001`–`T005` to deliver the reordered tab layout and `System & Temp` startup default.
2. Validate tab ordering and switching independently.

### Full Feature Delivery (All P1 Stories)
1. Complete `T006`–`T007` to close the batch-delete TOCTOU symlink/junction gap and prove it via `mklink /J` regression tests.
2. Complete `T008`–`T010` to enable cross-device startup discovery, dynamic Recycle Bin drives, `ReadOnly`/long-path reliability, and standard env-var overrides.
3. Complete `T011`–`T012` to align `README.md` and pass full offline verification + WinUI 3 build with 0 warnings.

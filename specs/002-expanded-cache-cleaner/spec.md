# Feature Specification: Expanded Cache Cleaner with Category File Review & Drive Space Overview

**Feature Branch**: `002-expanded-cache-cleaner`

**Created**: 2026-12-24

**Status**: Draft

**Input**: User description: "Add Antigravity missing caches (Partitions\*, Crashpad, GrShaderCache) + System & Temp + Dev Caches + C: Drive Space Card. I should be able to review what each cache files (according to category) are and receive warning before deleting for safe removal."

## Clarifications

### Session 2026-12-25

- Q: Should Antigravity `worktrees` and `Partitions\*\IndexedDB` be included in the cleanup scope? → A: Yes, include both `worktrees` and `Partitions\*\IndexedDB` as cleanable items with explicit safety warnings shown before deletion.
- Q: How should `worktrees` and `Partitions\*\IndexedDB` be grouped in the Antigravity target? → A: As two separate caution categories (`Agent worktrees` and `Webview IndexedDB`), both unchecked by default with distinct warning indicators and category-specific pre-deletion warnings.
- Q: Should the Category File Review view be read-only or allow per-file/subfolder deselection? → A: Read-only inspection view (largest-first sorting with search/filter for path, size, and last modified) while keeping deletion selection strictly at the category checkbox level.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Inspect Category Files & Receive Safe-Removal Warnings (Priority: P1)

As a user preparing to delete cache files, I want to inspect the actual files inside each scanned category and read clear, category-specific warnings before confirming deletion, so that I know exactly what will be removed and what side effects to expect.

**Why this priority**: Expanding cleanup scope to system temp, Recycle Bin, and developer package caches increases the risk of unintended removal or surprise side effects (such as package re-downloads or permanent Recycle Bin emptying). Transparent per-category file inspection and tailored pre-deletion warnings are essential for safe removal.

**Independent Test**: Can be tested independently by scanning any target, opening the file review view for a populated category to verify its files (paths, sizes, and counts) are accurately listed, selecting one or more categories, and verifying the confirmation dialog displays tailored safety warnings for every selected category before any file is deleted.

**Acceptance Scenarios**:

1. **Given** a scan has completed with one or more non-empty categories, **When** the user chooses to inspect a category, **Then** the application displays the files belonging to that category (showing file path or relative path, file size, and last modified date) along with the category's total file count and size.
2. **Given** a category contains thousands of files, **When** the user opens that category's file review, **Then** the file list remains responsive and allows the user to locate or browse the largest or specific files without freezing the interface.
3. **Given** the user selects one or more categories and starts cleanup review, **When** the confirmation summary appears, **Then** it displays the selected categories, file counts, total size, and explicit safety warnings tailored to the selected categories (e.g., permanent deletion notice, application-close requirement for app targets, package re-download notice for developer caches, locked-file skip notice for system temp, and permanent emptying notice for Recycle Bin).
4. **Given** the confirmation summary is open, **When** the user cancels, **Then** zero files are deleted and the current scan and selection state remain intact.

---

### User Story 2 - Clean Missing Antigravity Caches & Caution Items (Priority: P1)

As an Antigravity user, I want the Antigravity target to detect and clear previously missed rebuildable caches—specifically embedded webview partition caches, crash dumps, GPU shader caches, and agent logs—as well as optional caution items (`worktrees` and `Partitions\*\IndexedDB`) with explicit safety warnings, while keeping all user conversations, brain artifacts, knowledge, settings, plugins, and core storage strictly untouched.

**Why this priority**: Embedded webview partition caches, crash dumps, and stale agent worktrees account for the vast majority of Antigravity disk usage (over 4.4 GB in typical usage), whereas the existing scan only captures a small fraction.

**Independent Test**: Can be tested independently by scanning an Antigravity profile containing partition caches (`Cache`, `Code Cache`, `GPUCache`, `DawnWebGPUCache`, `DawnGraphiteCache`, `Shared Dictionary`), `Partitions\*\IndexedDB`, `Crashpad`, `GrShaderCache`, `ShaderCache`, agent `log`, and `worktrees`, alongside protected data (`Local Storage`, `Session Storage`, `User`, `conversations`, `brain`, `knowledge`, `plugin_data`), and verifying that only the targeted categories are scanned and deleted, with prominent warnings displayed for `worktrees` and `IndexedDB`.

**Acceptance Scenarios**:

1. **Given** Antigravity has webview partition directories containing rebuildable cache folders (`Cache`, `Code Cache`, `GPUCache`, `DawnWebGPUCache`, `DawnGraphiteCache`, `Shared Dictionary`) and `IndexedDB`, **When** the user scans the Antigravity target, **Then** those files are discovered and included in the scan totals while protected partition storage (`Local Storage`, `Session Storage`, `Cookies`, `Service Worker`) is excluded.
2. **Given** Antigravity has `Crashpad`, `GrShaderCache`, `ShaderCache`, agent `log`, or `worktrees` files, **When** the user scans the Antigravity target, **Then** those files are grouped into appropriate selectable Antigravity categories, with `worktrees` and `IndexedDB` clearly marked with safety warnings before deletion.
3. **Given** protected Antigravity data (`conversations`, `brain`, `knowledge`, `plugin_data`, `plugin_bin`, `User`, `mcp_config.json`) exists, **When** the user clears all Antigravity categories, **Then** 100% of protected data remains intact.

---

### User Story 3 - Clean Windows System & Temp Files and Recycle Bin (Priority: P1)

As a Windows user whose `C:` drive rapidly fills with temporary files, I want a dedicated **System & Temp** target to scan, review, and clean User Temp, Windows Temp, Windows Update download cache, crash dumps / error reports, and the Recycle Bin without needing manual scripts.

**Why this priority**: Temporary files regrow by multiple gigabytes within days and are the most frequent recurring cleanup task.

**Independent Test**: Can be tested independently by switching to the **System & Temp** target, running a scan, inspecting the discovered categories, and cleaning selected categories while verifying that in-use/locked files are gracefully skipped and reported rather than aborting the entire cleanup.

**Acceptance Scenarios**:

1. **Given** the user switches to the **System & Temp** target and runs a scan, **Then** the application scans and categorizes User Temp (`%TEMP%`), Windows Temp (`C:\Windows\Temp`), Windows Update download cache (`C:\Windows\SoftwareDistribution\Download`), Crash Dumps & Windows Error Reporting (`CrashDumps`, `Minidump`, `WER`), and the Recycle Bin.
2. **Given** some temporary files are currently locked by running applications or require elevated permissions, **When** the user runs cleanup on **System & Temp**, **Then** the application does not block the entire cleanup; it deletes all removable files, removes empty leftover subdirectories, skips locked/inaccessible files safely, and reports both the removed total and the remaining skipped count/size.
3. **Given** the user selects the Recycle Bin category and confirms after viewing the permanent-deletion warning, **When** cleanup runs, **Then** the Recycle Bin is emptied safely through standard system cleanup behavior rather than raw system-folder deletion.

---

### User Story 4 - Clean Developer Package Caches (Priority: P1)

As a developer working with .NET, Node.js, Java/Android, and Python projects, I want a dedicated **Dev Caches** target to scan, review, and clear rebuildable package caches (NuGet, npm, Gradle, Maven, and pip) with progress feedback and cancellation support.

**Why this priority**: Developer package caches accumulate tens of gigabytes on the `C:` drive and contain tens of thousands of small files that take minutes to clear manually.

**Independent Test**: Can be tested independently by switching to the **Dev Caches** target, running a scan across NuGet, npm, Gradle, Maven, and pip cache locations, verifying progress feedback and cancelability, reviewing category files, and clearing selected caches with a clear warning that future builds will re-download packages.

**Acceptance Scenarios**:

1. **Given** the user switches to the **Dev Caches** target and runs a scan, **Then** the application scans and categorizes NuGet caches (global packages, HTTP cache, scratch/temp), npm caches (local and roaming), Gradle caches, Maven repository cache, and pip cache.
2. **Given** scanning or deleting involves tens of thousands of files, **When** the operation is running, **Then** the application displays live progress (such as active category and file/byte progress) and provides a working Cancel action that stops the operation cleanly and reports what was completed so far.
3. **Given** the user clears a developer cache category, **When** deletion completes, **Then** empty subdirectories inside the cleared cache root are also removed while keeping the root cache folder intact (or cleanly removable on rebuild) and skipping any locked files gracefully.

---

### User Story 5 - C: Drive Space Overview Card (Priority: P2)

As a user cleaning disk space, I want a **C: Drive Space** overview card visible on the dashboard showing Used, Free, and Total space—and automatically updating after cleanup to highlight how much space was freed—so I can immediately see the real impact of my cleanup.

**Why this priority**: Seeing drive free space before and after cleanup directly answers whether enough disk space has been reclaimed without switching to File Explorer or running terminal commands.

**Independent Test**: Can be tested independently by launching the application to verify the `C:` drive Used, Free, and Total space are displayed accurately, running any cleanup, and verifying the card refreshes to show updated Free space and the space freed delta.

**Acceptance Scenarios**:

1. **Given** the application launches, **When** the dashboard renders, **Then** the `C:` Drive Space card displays current Used, Free, and Total capacity in human-readable units (e.g., GB) along with a visual usage indicator.
2. **Given** the user completes a cleanup operation, **When** cleanup finishes, **Then** the `C:` Drive Space card automatically refreshes to show the updated Used and Free space alongside the amount of space freed by the cleanup.

---

### Edge Cases

- What happens when a target cache directory does not exist (e.g., Gradle or Maven is not installed)? The category shows `0 B` and `0 files`, its checkbox and file-inspection action remain disabled, and no error is raised.
- What happens when a file inside a scanned category is modified or deleted by another process between scan and cleanup? The integrity check detects the change, skips that file safely, and includes it in the skipped summary.
- What happens when a cache folder contains a symbolic link or directory junction (reparse point)? The linked path is never traversed or deleted, and it is counted as a skipped path.
- What happens when the user runs **System & Temp** cleanup without administrator privileges? Accessible user temp files are cleaned normally; inaccessible system files (such as protected files in `C:\Windows\Temp` or `SoftwareDistribution\Download`) are skipped gracefully with a clear notice that some system items require elevated permissions or are in use.
- What happens when the user cancels a long-running scan or deletion mid-way? The operation halts promptly, partial scan results are discarded (or clearly marked incomplete so accidental partial deletion cannot occur), and partial deletion reports exact files/bytes already removed before cancellation.
- What happens when the user switches target tabs while reviewing a category or after a scan? The active scan state, file review view, and category selections reset cleanly for the newly selected target so files from one target are never mixed with another.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST expand the **Antigravity** target to scan and categorize previously missed rebuildable caches (`Partitions\*\Cache`, `Partitions\*\Code Cache`, `Partitions\*\GPUCache`, `Partitions\*\DawnWebGPUCache`, `Partitions\*\DawnGraphiteCache`, `Partitions\*\Shared Dictionary`, `Crashpad`, `GrShaderCache`, `ShaderCache`, and agent `log`) and expose `worktrees` (**Agent worktrees**) and `Partitions\*\IndexedDB` (**Webview IndexedDB**) as two separate, unchecked-by-default caution categories with distinct warning indicators and tailored pre-deletion warnings, while continuing to exclude all protected user and webview data (`conversations`, `brain`, `knowledge`, `plugin_data`, `plugin_bin`, `User`, `Local Storage`, `Session Storage`, `Network`, `Partitions\*\Cookies`, `Partitions\*\Service Worker`, and `mcp_config.json`).
- **FR-002**: System MUST provide a **System & Temp** target supporting selectable categories for User Temp (`%TEMP%`), Windows Temp (`C:\Windows\Temp`), Windows Update download cache (`C:\Windows\SoftwareDistribution\Download`), Crash Dumps & Error Reporting (`%LOCALAPPDATA%\CrashDumps`, `C:\Windows\Minidump`, `C:\ProgramData\Microsoft\Windows\WER`), and the Recycle Bin (`C:` and `D:` drives when present).
- **FR-003**: System MUST provide a **Dev Caches** target supporting selectable categories for NuGet (`.nuget\packages`, `NuGet\v3-cache`, `NuGetScratch`), npm (`%LOCALAPPDATA%\npm-cache`, `%APPDATA%\npm-cache`), Gradle (`.gradle\caches`), Maven (`.m2\repository`), and pip (`%LOCALAPPDATA%\pip\Cache`).
- **FR-004**: System MUST allow users to open a read-only inspection view of the scanned files for any non-empty category before deletion, displaying each item's path, size, and last-modified timestamp sorted largest-first with search/filter support for large file lists without freezing the UI, while keeping deletion selection strictly at the category checkbox level.
- **FR-005**: System MUST present a pre-deletion confirmation summary showing every selected category, its file count, its total size, and explicit category-specific safety warnings before permanently deleting any files.
- **FR-006**: System MUST enforce target-appropriate safety guards during deletion:
  - Block cleanup with a clear warning if the target application is running for **Antigravity** and **Codex** targets.
  - Allow cleanup while skipping locked/in-use or permission-denied files gracefully for **System & Temp** and **Dev Caches** targets, reporting the count and size of skipped/remaining items.
- **FR-007**: System MUST preserve physical-path safety (excluding symlinks/junctions/reparse points) and pre-deletion file integrity checks (skipping files whose size or timestamps changed after scanning) across all file-based targets, without redundant ancestor re-checks that degrade large scans.
- **FR-008**: System MUST empty the Recycle Bin across `C:` and `D:` drives (when present) using safe system-level Recycle Bin operations rather than raw directory deletion of `$Recycle.Bin`, and query their combined item count and size accurately.
- **FR-009**: System MUST remove empty subdirectories left behind after deleting files within cleaned cache directories, without removing the root cache directory itself or any directory that still contains skipped/locked files.
- **FR-010**: System MUST display live progress feedback and provide a Cancel action during scanning and deletion so long-running operations on tens of thousands of files remain transparent and controllable.
- **FR-011**: System MUST display a **C: Drive Space** overview card on the dashboard showing current Used, Free, and Total space on launch, and automatically refresh it after cleanup to display updated space and the amount freed.
- **FR-012**: System MUST explicitly keep high-risk manual-review locations (`Docker / WSL` and `Downloads`) outside automated cleanup scope and clearly communicate protected/excluded boundaries per target.

### Key Entities

- **Cache Target**: A top-level cleanup domain (`Antigravity`, `Codex`, `System & Temp`, `Dev Caches`) defining its categories, root paths, protected-data notice, pre-deletion safety warnings, and whether running-process blocking applies.
- **Cache Category**: A selectable grouping of rebuildable files (or the Recycle Bin) within a target, holding its display title, description, safety warning text, file count, total logical size, and inspectable list of scanned items.
- **Cache Item**: An individual scanned file belonging to a category, capturing its path, relative display path, logical size in bytes, creation timestamp, and last-modified timestamp.
- **Drive Space Snapshot**: A point-in-time reading of `C:` drive Total, Used, and Free capacity, plus optional before/after delta showing space reclaimed by the latest cleanup.
- **Cleanup Operation Progress & Outcome**: Live progress state (phase, active category, processed count/total, cancellable) and final summary (files removed, bytes freed, empty folders pruned, items skipped due to locks/changes/permissions).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Scanning an Antigravity profile with populated webview partitions, crash dumps, and worktrees discovers 100% of targeted rebuildable caches plus `worktrees` and `Partitions\*\IndexedDB` (with safety warnings displayed before deletion) while leaving 100% of protected user and webview storage untouched.
- **SC-002**: Users can open and review the file list for any non-empty category (including categories with 20,000+ files) in under 2 seconds without the interface becoming unresponsive.
- **SC-003**: 100% of cleanup attempts require explicit confirmation displaying category-specific safety warnings before any file is permanently removed, and cancelling removes 0 files.
- **SC-004**: Running **System & Temp** or **Dev Caches** cleanup while other applications are open completes without crashing, skips 100% of locked/in-use files safely, and accurately reports removed vs. skipped counts.
- **SC-005**: Users can cancel an in-progress scan or deletion and receive a responsive halt within 2 seconds.
- **SC-006**: The `C:` Drive Space card displays accurate Used, Free, and Total space within 1 second of launch and updates immediately upon cleanup completion to reflect the freed space.

## Assumptions

- Target environment is Windows 10 22H2+ / Windows 11 with a standard `C:` system drive; standard environment variables (`%TEMP%`, `%LOCALAPPDATA%`, `%APPDATA%`, `%USERPROFILE%`) resolve the default cache locations.
- The application runs without mandatory administrator elevation by default; system folders requiring elevation (`C:\Windows\Temp`, `C:\Windows\SoftwareDistribution\Download`) are cleaned on a best-effort basis with clear reporting of skipped items.
- High-risk personal or stateful locations (`Docker / WSL`, `Downloads`, browser login/storage data, and `Partitions\*\Service Worker` / `Cookies`) are intentionally excluded from automated deletion in this feature. Antigravity `worktrees` and `Partitions\*\IndexedDB` are included as warning-gated categories so users can clear them deliberately after reviewing the risks.
- Logical file sizes remain the standard metric for category and file size reporting, while the `C:` Drive Space card reports actual OS-reported drive Used/Free/Total capacity.
- All deletions remain permanent (not moved to Recycle Bin), and developer caches cleared by the user will be automatically re-downloaded by their respective toolchains on next build or restore.

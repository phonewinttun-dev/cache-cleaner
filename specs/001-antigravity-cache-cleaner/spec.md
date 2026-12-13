# Feature Specification: Antigravity-Focused Dual-Target Cache Cleaner

**Feature Branch**: `001-antigravity-cache-cleaner`

**Created**: 2026-12-13

**Status**: Draft

**Input**: User description: "Add cache cleaner for Antigravity, dual-target supporting both Antigravity and Codex with Antigravity as the primary focus, including full rebuildable Antigravity cache categories and running-process protection before deletion."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Scan and Clear Antigravity Caches (Priority: P1)

As an Antigravity user, I want the application to open focused on Antigravity so I can scan, inspect, selectively choose, and permanently clear rebuildable Antigravity caches without risking my conversations, knowledge, credentials, or settings.

**Why this priority**: Antigravity is the user's primary tool, and its desktop and agent caches accumulate hundreds of megabytes of rebuildable files. Delivering a safe, Antigravity-first scan-and-clean flow provides immediate standalone value.

**Independent Test**: Can be tested independently by launching the application, scanning known Antigravity cache locations, verifying that only rebuildable Antigravity cache categories appear with accurate file counts and sizes, selecting one or more categories, and confirming deletion removes only those files while preserving conversations, settings, and project data.

**Acceptance Scenarios**:

1. **Given** the application is launched, **When** the main dashboard loads, **Then** Antigravity is presented as the primary/default target ready to scan.
2. **Given** Antigravity cache files exist across desktop caches (`Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache` and any timestamped `.old-*` backups), app/extension caches (`CachedData`, `CachedExtensionVSIXs`, `logs`), and agent runtime caches (`cache`, `crashes`, `browser_recordings`), **When** the user triggers a cache scan, **Then** the system displays file counts and logical sizes grouped by clear Antigravity categories.
3. **Given** Antigravity user data (`conversations`, `brain`, `knowledge`, `User`, `Local Storage`, `Session Storage`, `Preferences`, `mcp_config.json`) exists alongside caches, **When** the user scans and clears all available Antigravity cache categories, **Then** all protected user data remains untouched.
4. **Given** one or more Antigravity cache categories are selected, **When** the user chooses to review and confirm cleanup, **Then** a confirmation summary shows the selected categories, file counts, and total size before permanently deleting the files.

---

### User Story 2 - Dual-Target Support for Antigravity and Codex (Priority: P2)

As a user who primarily uses Antigravity but also uses Codex occasionally, I want to switch between or manage both Antigravity and Codex cache targets in one application while keeping Antigravity as the primary focus.

**Why this priority**: Preserving existing Codex cache cleaning capabilities alongside the new Antigravity cleaner avoids maintaining separate tools while prioritizing the user's primary workflow.

**Independent Test**: Can be tested independently by switching to or inspecting the Codex target in the same application, scanning Codex caches (`Desktop cache`, `Previous cache copies`, `Model catalog`), and verifying Codex cleanup works without affecting Antigravity data or settings.

**Acceptance Scenarios**:

1. **Given** the application is open, **When** the user views the target selector or dashboard, **Then** Antigravity is selected by default and Codex is available as a secondary target.
2. **Given** the user switches to the Codex target, **When** the user runs a scan, **Then** the existing Codex cache categories (`Desktop cache`, `Previous cache copies`, `Model catalog`) are scanned and displayed accurately.
3. **Given** the user switches between Antigravity and Codex targets, **When** a target is selected, **Then** the displayed categories, file counts, sizes, and selection state accurately reflect only the active target (or clearly separate each target's state without mixing selections).

---

### User Story 3 - Running Process Guard and File Integrity Protection (Priority: P3)

As a user, I want the cleaner to block deletion if the target application is currently running, skip linked paths, and verify files have not changed since scanning, so that active sessions are never corrupted and unintended files are never deleted.

**Why this priority**: Deleting active cache files while Antigravity or Codex is running can cause crashes or locked-file errors, and skipping symlinks/changed files prevents accidental data loss.

**Independent Test**: Can be tested independently by attempting to confirm cleanup while an Antigravity process is running (verifying cleanup is blocked with a clear warning), and by modifying a scanned cache file or introducing a linked path before deletion (verifying it is skipped).

**Acceptance Scenarios**:

1. **Given** the user confirms cleanup for Antigravity while an Antigravity application or background language server process is running, **When** the cleanup check runs, **Then** deletion is aborted and the user is warned to exit Antigravity before trying again.
2. **Given** the user confirms cleanup for Codex while a Codex process is running, **When** the cleanup check runs, **Then** deletion is aborted and the user is warned to exit Codex and any Codex CLI sessions before trying again.
3. **Given** a scanned cache file is modified, removed, or becomes inaccessible between scanning and deletion, **When** cleanup runs, **Then** that file is safely skipped and the final status reports how many files were removed versus skipped.
4. **Given** a cache folder or file path contains a symbolic link or junction (reparse point), **When** scanning or deleting runs, **Then** the linked path is excluded and reported as skipped rather than followed.

---

### Edge Cases

- What happens when Antigravity or Codex is not installed or has no cache directories yet? The scan completes cleanly with 0 files and 0 B, keeping category checkboxes disabled.
- What happens when `CODEX_HOME` or user profile directories do not exist? Missing locations are ignored gracefully without failing the scan.
- What happens when some cache files are locked by an unrelated background process even after the main app is closed? Locked files are skipped without crashing, and the final summary reports both removed and skipped counts.
- What happens when a user switches targets mid-session after scanning one target? The UI clearly resets or separates scan results per target so files from one target are never mistakenly summarized or deleted under another target's context.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST support two cache targets—**Antigravity** (primary/default) and **Codex** (secondary)—and launch with Antigravity focused by default.
- **FR-002**: System MUST scan Antigravity desktop profile caches (`Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`) and timestamped backup copies matching `.old-YYYYMMDD-HHmmss-fff` under the Antigravity roaming profile directory.
- **FR-003**: System MUST scan Antigravity application and extension caches (`CachedData`, `CachedExtensionVSIXs`, `logs`) under the Antigravity roaming profile directory as selectable category/categories.
- **FR-004**: System MUST scan Antigravity agent/CLI runtime caches (`cache`, `crashes`, `browser_recordings`) under the user's `.gemini/antigravity` directory.
- **FR-005**: System MUST preserve existing Codex cache scanning across Codex roaming profiles (standard and Microsoft Store profiles) and `CODEX_HOME` / `.codex` (`models_cache.json`).
- **FR-006**: System MUST exclude all protected user data—including Antigravity `conversations`, `brain`, `knowledge`, `User`, `Local Storage`, `Session Storage`, `Preferences`, `mcp_config.json`, and Codex chats, credentials, settings, browser storage, plugins, and project files—from scanning and deletion.
- **FR-007**: Users MUST be able to view file counts and logical sizes per category, select or deselect individual categories that contain files, and review a confirmation summary before permanent deletion.
- **FR-008**: System MUST check whether processes belonging to the active target are running (`Antigravity` / `language_server` for Antigravity; `codex` / `codex-app-server` / `codex-cli` for Codex) before deleting any files, and abort with a clear warning if detected.
- **FR-009**: System MUST exclude linked paths (reparse points/symlinks) during both scanning and deletion, and verify file size and timestamps match the scan snapshot before deleting each file.
- **FR-010**: System MUST report scan and cleanup outcomes clearly, including total files removed, total bytes freed, and any skipped paths or files.

### Key Entities

- **Cache Target**: Represents an application ecosystem whose caches can be scanned and cleaned (`Antigravity` as primary, `Codex` as secondary), with its own root locations, categories, protected-data notice, and running-process rules.
- **Cache Category**: A user-selectable grouping of rebuildable cache files within a target (e.g., Antigravity Desktop Cache, Antigravity App & Extension Cache, Antigravity Agent Cache, Codex Desktop Cache, Codex Backups, Codex Model Catalog), displaying title, description, file count, and logical size.
- **Cache File**: An individual scanned file belonging to a category, capturing its physical path, logical byte size, creation timestamp, and last-modified timestamp for pre-deletion verification.
- **Scan Result**: The outcome of scanning a target, containing discovered cache files and a list of skipped linked or inaccessible paths.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Users can launch the application, scan Antigravity caches, and review cleanup categories in under 5 seconds for typical cache sizes (hundreds of megabytes / thousands of files).
- **SC-002**: 100% of protected user data paths (`conversations`, `brain`, `knowledge`, `User`, `Local Storage`, `mcp_config.json`, and Codex sessions/settings) remain intact after running a full cleanup of all selectable categories.
- **SC-003**: 100% of cleanup attempts while the active target's application process is running are blocked before any file is deleted.
- **SC-004**: 100% of files modified after scanning or located behind reparse points/symlinks are skipped rather than deleted.
- **SC-005**: Users can switch between Antigravity and Codex targets and complete a scan-and-review workflow for either target with clear visual distinction of the active target.

## Assumptions

- Antigravity stores its desktop profile caches under the standard Windows roaming application data directory (`%APPDATA%\Antigravity`) and its agent/CLI data under `%USERPROFILE%\.gemini\antigravity`.
- Rebuildable Antigravity caches (`Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `CachedData`, `CachedExtensionVSIXs`, `logs`, `cache`, `crashes`, `browser_recordings`) are safe for Antigravity to regenerate automatically on next launch if deleted while Antigravity is closed.
- Logical file sizes (`file.Length`) remain the standard metric for reporting cache sizes, consistent with existing Codex Cache Care behavior.
- Deletion remains permanent (direct file deletion, not moving to Recycle Bin), as explicitly warned in the review confirmation dialog.

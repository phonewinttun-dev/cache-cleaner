# Feature Specification: Reorder Cleanup Tabs & Full-Path Link Safety

**Feature Branch**: `004-reorder-tabs-symlink-fix`

**Created**: 2026-12-28

**Status**: Draft

**Input**: User description: "reorder tabs: System & Temp, Antigravity, Codex, Dev Caches. Fix the security issue found too."

## Clarifications

### Session 2026-12-28

- Q: How should Windows system folders, the drive space overview, and Recycle Bin drives be determined across different Windows devices? → A: Automatically detect the device's OS folders and ready local fixed drives on initial launch instead of relying on hardcoded drive letters (such as `C:` or `D:`).
- Q: How should permissions, read-only cache files, and long file paths (>260 characters) be handled across Windows devices? → A: Run non-elevated (best-effort) on all devices without UAC prompts; clear read-only attributes on verified physical cache files and support long paths (>260 characters) while safely skipping and reporting locked or admin-protected items.
- Q: How should custom cache directories configured via standard Windows environment variables be handled? → A: Honor standard environment-variable overrides (`CODEX_HOME`, `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`) alongside default locations with path deduplication so custom-configured and default Windows devices clean consistently.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Reordered Target Tabs (Priority: P1)

As a CacheCare user, I want the target cleanup tabs displayed in the order **System & Temp**, **Antigravity**, **Codex**, and **Dev Caches** so that general Windows cleanup appears first, followed by AI tool caches and developer package caches in a logical progression.

**Why this priority**: Tab order directly determines the user's primary workflow and discoverability whenever they open CacheCare to free disk space.

**Independent Test**: Can be tested independently by launching the application, inspecting the visible tab bar order from left to right, and selecting each tab in sequence to confirm its title, subtitle, protected-data notice, and cleanup categories match the selected target.

**Acceptance Scenarios**:

1. **Given** the user opens CacheCare, **When** they view the top target selector bar, **Then** the four tabs appear from left to right in the exact order: **System & Temp**, **Antigravity**, **Codex**, **Dev Caches**.
2. **Given** the user opens CacheCare, **When** the main window finishes loading, **Then** **System & Temp** is selected by default, and the initial page title, subtitle, status prompt, protected-data notice, and category list all correspond to **System & Temp**.
3. **Given** the user switches between any of the four tabs in their new order, **When** each tab is selected, **Then** any previous scan result is cleared cleanly and the displayed categories, descriptions, and scan behavior correspond accurately to the newly selected tab.

---

### User Story 2 - Full-Path Link & Junction Protection During Batch Cleanup (Priority: P1)

As a CacheCare user cleaning temporary, system, or developer folders, I want every file deletion in a cleanup batch to verify that no parent or intermediate directory along the file's full path has been replaced with a symbolic link, junction, or reparse point after scanning, so that CacheCare can never be tricked into deleting files outside the intended physical folder.

**Why this priority**: Cache locations such as user/system temp folders can change between scanning and deletion. Checking only the top-level scan root and the final file leaves a time-of-check-to-time-of-use (TOCTOU) gap where a swapped intermediate directory link could redirect deletion to an unintended location.

**Independent Test**: Can be tested independently by scanning a real nested folder, replacing an intermediate subdirectory with a junction or symbolic link pointing to a separate protected directory containing a matching file, running batch cleanup, and confirming the protected directory's file remains untouched while the affected entry is safely skipped and reported.

**Acceptance Scenarios**:

1. **Given** a file inside a nested subdirectory was included in a scan snapshot, **When** an intermediate subdirectory between the scan root and the file is replaced with a symbolic link or junction before batch cleanup runs, **Then** the cleanup process refuses to delete through that link, leaves the link target's files completely untouched, counts the entry as skipped, and continues processing remaining valid files safely.
2. **Given** a scan contains normal physical subdirectories and files with no links or reparse points, **When** the user confirms batch cleanup, **Then** all selected unchanged physical files are deleted normally and empty physical subdirectories are pruned without regressions or noticeable delay.
3. **Given** an ancestor directory above the scan root or the target file itself becomes a symbolic link or reparse point after scanning, **When** batch cleanup runs, **Then** the file is skipped safely and reported without deleting any redirected target.
4. **Given** batch cleanup finishes after skipping one or more linked paths, **When** empty subdirectories are pruned, **Then** no linked or reparse-point folder is traversed or removed, and folders still containing skipped items are preserved.

---

### User Story 3 - Consistent Cross-Device Windows Path & Drive Discovery (Priority: P1)

As a CacheCare user running the app on any Windows PC (whether single-drive `C:`, multi-drive `C:`/`D:`/`E:`, or non-`C:` OS installations), I want the application to automatically detect my device's actual OS folders, system drive, and ready local fixed drives on initial launch so that scanning and clearing temp and cache files behaves consistently on every Windows machine.

**Why this priority**: Hardcoded drive letters (`C:`, `D:`) and fixed system paths cause inconsistent behavior, missed Recycle Bin drives, or broken system-folder detection across different Windows hardware and OS setups.

**Independent Test**: Can be tested independently by initializing path and drive discovery against varied simulated/detected drive layouts (single drive, multi-drive, non-`C:` OS folder locations) and confirming that OS folders, the drive space card, and Recycle Bin targets adapt dynamically without errors or hardcoded drive assumptions.

**Acceptance Scenarios**:

1. **Given** CacheCare launches on a Windows device with any valid OS drive and one or more ready local fixed drives, **When** initial startup discovery completes, **Then** the drive space overview displays the detected OS system drive and all System & Temp folders resolve against the device's actual Windows, ProgramData, user profile, and temp locations.
2. **Given** a Windows device has a single local fixed drive (`C:`) or multiple local fixed drives (`C:`, `D:`, `E:`), **When** the user scans and clears the Recycle Bin category, **Then** all detected ready local fixed drives are queried and emptied consistently while removable and network drives are excluded.
3. **Given** a scanned cache contains read-only physical files (such as Git object files in worktrees or package cache metadata) or deeply nested paths exceeding 260 characters, **When** batch cleanup runs on a standard non-elevated Windows account, **Then** verified physical read-only and long-path files are deleted cleanly without UAC prompts, while any locked or administrator-protected files are skipped and reported.
4. **Given** a Windows device defines standard environment-variable cache overrides (such as `NUGET_PACKAGES`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`, `NPM_CONFIG_CACHE`, or `CODEX_HOME`), **When** the user scans and cleans that tab, **Then** both the configured override paths and default paths are resolved, deduplicated, and cleaned safely without scanning the same physical folder twice or failing on empty/invalid variable values.

---

### Edge Cases

- What happens when multiple scanned files share the same intermediate directory that was swapped into a junction before cleanup? Every file beneath that swapped directory is safely skipped without deleting anything in the junction target, and all unrelated valid files in other directories are still cleaned.
- What happens when a large cache (such as tens of thousands of developer package files in deeply nested folders) is cleaned after full-path verification is enabled? Cleanup remains responsive with live progress updates and cancellation support without degrading into unacceptable slowness.
- What happens when a verified physical cache file has the read-only attribute set or resides at a path longer than 260 characters on a Windows device with default OS path settings? Only after passing full-path link verification and snapshot metadata checks, its read-only flag is cleared so deletion succeeds consistently; long paths are scanned, deleted, and pruned without failing on legacy 260-character limits.
- What happens when a cache environment variable points to the same path as a default location, uses a relative or malformed path, or points to a non-existent folder? Resolved paths are normalized and deduplicated case-insensitively so files are never double-counted; empty, invalid, or non-existent override paths are ignored safely without blocking the scan.
- What happens when a directory along the path is deleted or becomes inaccessible between scanning and cleanup? The affected file is counted as skipped and cleanup continues cleanly for the remaining items.
- What happens when the user cancels a scan or cleanup after switching tabs in the new order? Cancellation stops the operation cleanly and leaves the currently selected tab consistent with its displayed state.
- What happens when user documentation describes the tab order or startup tab? Documentation stays aligned with the actual tab order and startup behavior so users are not misled.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST display the target cleanup tabs from left to right in the exact order: **System & Temp**, **Antigravity**, **Codex**, **Dev Caches**.
- **FR-002**: System MUST open on **System & Temp** by default on launch, with the initial header title, subtitle, status message, protected-data notice, and category list consistent with **System & Temp**.
- **FR-003**: System MUST preserve the existing cleanup categories, caution warnings, inspection behavior, and protected-data exclusions within each of the four tabs unchanged.
- **FR-004**: During batch cleanup, System MUST verify that every path component along a file's full path (from its root ancestors through all intermediate directories down to the file itself) is a physical path free of symbolic links, junctions, and reparse points immediately before deleting that file.
- **FR-005**: When any ancestor, intermediate directory, or file along a target path is detected as a symbolic link, junction, or reparse point during batch cleanup, System MUST skip deleting that file, leave any linked destination untouched, record the file as skipped in the cleanup outcome, and continue cleaning remaining safe files.
- **FR-006**: System MUST retain existing file integrity checks (matching size and timestamps against the scan snapshot) and safe empty-directory pruning (never traversing or removing linked folders or scan roots) alongside the full-path link check.
- **FR-007**: System MUST include automated verification tests proving that an intermediate-directory junction or symbolic link introduced between scanning and batch cleanup is blocked from deleting files in the link target while legitimate sibling files are still cleaned.
- **FR-008**: On initial launch, System MUST automatically discover the device's actual Windows OS system drive, OS folders (Windows directory, ProgramData, user profile, roaming/local app data, and active user temp directory alongside the default local AppData temp folder, deduplicated), and ready local fixed drives without hardcoded drive letters, and MUST reflect the detected system drive in the drive space overview and detected local fixed drives across all Recycle Bin labels, inspection dialogs, and cleanup summaries (excluding removable and network drives).
- **FR-009**: System MUST run consistently without requiring administrator elevation (best-effort) across all Windows devices: after verifying a file's full physical path (no links/reparse points) and scan snapshot match, System MUST handle read-only file attributes and deeply nested paths exceeding 260 characters so user-accessible cache files delete reliably, while safely skipping and reporting locked or administrator-protected files.
- **FR-010**: System MUST resolve standard environment-variable cache overrides (`CODEX_HOME`, `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`) alongside default Windows cache locations, normalizing and deduplicating candidate roots case-insensitively and safely ignoring empty, malformed, or non-existent paths.
- **FR-011**: User-facing documentation MUST accurately reflect the new tab order, startup tab behavior, dynamic cross-device drive/folder discovery, and supported environment-variable overrides.

### Key Entities

- **Cleanup Target Tab**: One of the four selectable cleanup domains (**System & Temp**, **Antigravity**, **Codex**, **Dev Caches**), defining its display order, header copy, protected-data notice, and associated cleanup categories.
- **Device Environment**: The startup-discovered snapshot of the current Windows machine's OS system drive, standard OS folders (Windows, ProgramData, user profile, roaming/local app data, temp), and ready local fixed drives used to resolve scan roots and UI drive labels consistently across devices.
- **Scanned File Entry**: A recorded file candidate from a scan snapshot containing its full path, top-level scan root, category, size, and timestamps used for pre-deletion verification.
- **Cleanup Outcome**: Summary of a batch cleanup execution including counts and total sizes of deleted items, skipped items (including link-blocked paths), pruned empty folders, and whether the operation was cancelled or blocked by a running target app.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of app launches display the four tabs in the exact order **System & Temp**, **Antigravity**, **Codex**, **Dev Caches**, with initial window copy and category rows matching the active startup tab with zero visual mismatch.
- **SC-002**: 100% of simulated post-scan intermediate-directory symlink/junction swap attempts during batch cleanup leave files in the redirected destination intact (0 unauthorized deletions) and accurately report the blocked entries as skipped.
- **SC-003**: 100% of existing scanning, inspection, safety, and cleanup verification checks continue to pass without regression alongside new regression checks for intermediate-path link attacks.
- **SC-004**: Batch cleanup over nested caches runs off the UI thread with periodic live progress updates and cooperative cancellation (0 further files deleted once cancelled, 0 UI-thread blocking).
- **SC-005**: 100% of supported Windows drive and OS-folder layouts (single-drive, multi-drive, and non-`C:` OS folder setups) resolve system folders, drive space display, and local fixed Recycle Bin targets dynamically on startup with zero hardcoded `C:`/`D:` failures.
- **SC-006**: 100% of verified physical read-only cache files and deeply nested (>260-character) user-accessible cache files are scanned and deleted cleanly without administrator elevation, while locked or admin-protected items are skipped with 0 unhandled crashes.
- **SC-007**: 100% of supported environment-variable cache overrides resolve cleanly with 0 duplicate file entries when an override matches a default path and 0 scan failures when an override is unset, empty, invalid, or points to a missing folder.

## Assumptions

- Only the top-level target tab order is changing; the order of cleanup categories inside each tab remains unchanged.
- Existing running-application guards (requiring Antigravity or Codex to close before deleting their caches) remain unchanged.
- Symbolic link and junction protection continues to operate without requiring administrator elevation for standard user-accessible directories.
- Release packaging and version bumping are separate from this feature unless explicitly requested during planning or implementation.

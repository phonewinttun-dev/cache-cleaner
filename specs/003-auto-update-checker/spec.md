# Feature Specification: In-App Update Checker & Safe Self-Updater

**Feature Branch**: `003-auto-update-checker`

**Created**: 2026-12-25

**Status**: Draft

**Input**: User description: "option 1" (Built-in GitHub Releases Update Checker with SHA-256 checksum verification, notification banner, user-triggered download and silent installer upgrade)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Background Update Detection & Notification Banner (Priority: P1)

As a `CacheCare` user, I want the application to quietly check for a newer official release on launch (without slowing down or blocking startup) and notify me with a clear, dismissible banner when an update is available, so that I always know when a newer version is ready.

**Why this priority**: Discovering new releases automatically is the core value of the updater. Running it silently in the background ensures offline users and normal workflows are never interrupted.

**Independent Test**: Can be tested independently by launching the app against a simulated release metadata response containing a higher version number and verifying the update notification banner appears with the new version number and a link to release notes, while launching offline or on the latest version shows no error or banner.

**Acceptance Scenarios**:

1. **Given** the user launches `CacheCare` with internet access and a newer official release exists, **When** the background check finishes, **Then** a non-blocking update banner appears showing the available version number, an **Update now** action, and a **View release notes** action.
2. **Given** the user is already running the latest version (or a newer pre-release/local build), **When** the background check finishes, **Then** no update banner is displayed.
3. **Given** the user is offline, behind a restrictive network, or the release check exceeds its timeout/rate limit, **When** the background check fails, **Then** the application fails silently without displaying an error popup or slowing down the dashboard.
4. **Given** an update banner is displayed, **When** the user dismisses it, **Then** the banner closes cleanly and normal cache scanning/cleaning continues uninterrupted.

---

### User Story 2 - Verified Installer Download & Upgrade Launch (Priority: P1)

As a user who clicks **Update now**, I want the application to download the new installer, verify its integrity against the official published checksum, and launch the upgrade smoothly (closing the running app automatically) so that I can update safely without manually visiting the website.

**Why this priority**: An unverified auto-downloaded executable creates a severe security risk. Mandatory integrity verification before execution guarantees safe, trustworthy updates.

**Independent Test**: Can be tested independently by triggering **Update now** against a valid test release with a matching checksum (verifying download progress, successful checksum verification, and installer launch) and against a tampered/mismatched checksum (verifying the downloaded file is deleted and never executed).

**Acceptance Scenarios**:

1. **Given** the update banner is shown and the user clicks **Update now**, **When** the download starts, **Then** the application displays download progress and disables duplicate update triggers until the operation finishes or fails.
2. **Given** the installer and its official checksum file finish downloading, **When** the computed checksum matches the published checksum exactly, **Then** the application launches the installer in quiet upgrade mode and exits cleanly so the installer can replace the application files and relaunch the updated version.
3. **Given** the checksum file is missing, unreadable, malformed, or the computed checksum does not match the downloaded installer, **When** verification fails, **Then** the downloaded installer is immediately deleted, it is never executed, and the user sees a clear error message with a link to download manually from the official releases page.
4. **Given** the user is currently running a cache scan or cleanup operation, **When** the user views the update banner, **Then** the **Update now** action is prevented (or waits until the operation finishes) so an active cleanup is never interrupted mid-way.

---

### User Story 3 - Automated Checksum Publishing in Releases (Priority: P2)

As a project maintainer publishing a new release, I want the release process to automatically generate and attach a checksum manifest alongside the installer and portable archive, so that every published release is immediately verifiable by the in-app updater and manual downloaders.

**Why this priority**: Without a published checksum manifest attached to every release, the in-app updater cannot safely verify downloads.

**Independent Test**: Can be tested independently by running the release build/packaging step and verifying that the generated checksum manifest contains valid SHA-256 entries matching both release artifacts (`CacheCare-Setup-x64.exe` and `CacheCare-portable-x64.zip`).

**Acceptance Scenarios**:

1. **Given** a new release tag is published, **When** the release workflow builds the installer and portable archive, **Then** a checksum file (`SHA256SUMS.txt`) containing the SHA-256 hash and filename of each artifact is generated and attached to the release.

---

### Edge Cases

- What happens when the user checks for updates while offline or behind a proxy that returns an error? The background check swallows the failure quietly with no disruptive error dialog.
- What happens when the remote release uses a tag format with or without a leading `v` (e.g., `v1.1.2` vs `1.1.2`) or extra numeric segments (`1.1.2.0`)? Version parsing normalizes the leading `v` and compares numeric semantic version parts accurately.
- What happens when a newer release exists as a draft or prerelease? Only the latest official published (non-draft, non-prerelease) release is considered for automatic update notifications.
- What happens when the downloaded installer URL does not belong to the official HTTPS release host? The updater rejects non-HTTPS or unexpected-host URLs before downloading.
- What happens when the user clicks **Update now** on a portable (non-installed) copy or cancels? Download errors or unexpected environments fail safely without deleting or modifying the currently running application files; users can always use the **View release notes** link to download manually.
- What happens when a previously downloaded temporary installer file already exists in temp storage? It is overwritten cleanly (or replaced via a unique filename) and deleted immediately if verification fails.
- What happens when the application version is checked repeatedly within a short period? Automatic checks run at most once per app launch (no aggressive polling loop) to stay well within public rate limits.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST automatically check for a newer official published release once per application launch in the background without blocking startup or delaying dashboard interactivity.
- **FR-002**: System MUST compare the normalized latest release version against the current running application version and show an update notification banner ONLY when the remote version is strictly newer.
- **FR-003**: System MUST handle network errors, timeouts, rate limits, and malformed responses silently during automatic background checks so normal app usage is never disrupted.
- **FR-004**: System MUST display the available version number, a **View release notes** link (opening the official release page), a dismiss action, and an **Update now** action in the update notification banner.
- **FR-005**: System MUST only accept update download URLs served over HTTPS from the official repository release host, rejecting any other scheme or host.
- **FR-006**: System MUST download both the installer (`CacheCare-Setup-x64.exe`) and the official checksum manifest (`SHA256SUMS.txt`), displaying clear download progress and preventing duplicate concurrent downloads.
- **FR-007**: System MUST verify the downloaded installer's SHA-256 digest against the exact entry in `SHA256SUMS.txt` before execution; on any missing file, parse error, or mismatch, the system MUST delete the downloaded installer, abort execution, and display a clear error message with a manual download option.
- **FR-008**: System MUST prevent starting an update installation while a cache scan or cleanup operation is actively running.
- **FR-009**: Upon successful verification, the system MUST launch the downloaded installer with silent upgrade behavior (closing/replacing the running app safely) and exit the current application instance cleanly.
- **FR-010**: The release pipeline MUST automatically compute and publish `SHA256SUMS.txt` containing SHA-256 checksums for `CacheCare-Setup-x64.exe` and `CacheCare-portable-x64.zip` on every release.
- **FR-011**: System MUST expose version comparison and checksum-manifest parsing/verification logic in a pure, testable component so automated checks can validate edge cases without launching the full desktop UI or making live network calls.

### Key Entities

- **Release Info**: Metadata describing the latest official release (`Version`, `TagName`, `ReleaseNotesUrl`, `InstallerUrl`, `ChecksumUrl`).
- **Update Check Result**: Outcome of a version check (`IsUpdateAvailable`, `CurrentVersion`, `LatestRelease`).
- **Checksum Verification Result**: Outcome of parsing `SHA256SUMS.txt` and comparing the local file's SHA-256 digest (`IsValid`, `ExpectedHash`, `ActualHash`, `ErrorMessage`).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: App launch time and dashboard interactivity are unaffected by the update check (0 ms UI blocking; offline check failure produces 0 error dialogs).
- **SC-002**: 100% of version comparisons across standard tags (`v1.1.1`, `1.1.2`, `1.1.2.0`, equal versions, older remote versions) classify accurately.
- **SC-003**: 100% of tampered installers, missing checksums, mismatched hashes, or non-HTTPS/unexpected-host URLs are blocked from execution and removed from temporary storage.
- **SC-004**: Users can initiate an upgrade in a single click (**Update now**) and see live download progress before the installer runs and upgrades the application cleanly.
- **SC-005**: Every newly published release includes a valid `SHA256SUMS.txt` asset covering both the installer and portable archive.

## Assumptions

- Official releases are hosted publicly on GitHub under `phonewinttun-dev/cache-cleaner` with standard asset names `CacheCare-Setup-x64.exe`, `CacheCare-portable-x64.zip`, and `SHA256SUMS.txt`.
- Existing Inno Setup installer behavior (`PrivilegesRequired=lowest`, installing under `%LOCALAPPDATA%\Programs\CacheCare`) supports in-place quiet upgrades via standard silent flags without requiring administrator elevation.
- Automatic checks run once per app launch without persistent local cache settings or background polling timers.
- Users on `v1.1.1` (released before this feature) will need to install the first version containing the updater once manually; all subsequent releases will notify and self-update automatically.
- Portable zip users can still use the **View release notes** link to download updates manually if they prefer not to install via Setup.

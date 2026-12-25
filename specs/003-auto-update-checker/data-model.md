# Data Model: In-App Update Checker & Safe Self-Updater

**Feature**: `003-auto-update-checker` | **Date**: 2026-12-25

## Records & Value Objects (in `CodexCacheCare/UpdateChecker.cs`)

### `ReleaseInfo`
Parsed metadata for the latest official GitHub release:
- `Version` (`Version`) — normalized 4-part numeric version (e.g., `1.1.2.0` from `v1.1.2`)
- `TagName` (`string`) — raw GitHub tag (e.g., `"v1.1.2"`)
- `ReleaseNotesUrl` (`string`) — HTTPS URL to the GitHub release page (`https://github.com/phonewinttun-dev/cache-cleaner/releases/...`)
- `InstallerUrl` (`string`) — HTTPS URL to `CacheCare-Setup-x64.exe`
- `ChecksumUrl` (`string?`) — HTTPS URL to `SHA256SUMS.txt` (null if missing from release assets; triggers safe block on update)

### `UpdateCheckResult`
Outcome of checking whether a newer version exists:
- `IsUpdateAvailable` (`bool`) — `true` only when `LatestRelease is not null && LatestRelease.Version > CurrentVersion`
- `CurrentVersion` (`Version`) — normalized running assembly version
- `LatestRelease` (`ReleaseInfo?`)

### `ChecksumVerificationResult`
Outcome of verifying a downloaded installer against `SHA256SUMS.txt`:
- `IsValid` (`bool`)
- `ExpectedHash` (`string?`) — normalized lowercase 64-char hex digest from `SHA256SUMS.txt`
- `ActualHash` (`string?`) — computed lowercase 64-char hex digest of downloaded file
- `ErrorMessage` (`string?`) — user-facing failure reason when `IsValid == false`

### `DownloadProgress`
Streaming download progress:
- `BytesDownloaded` (`long`)
- `TotalBytes` (`long?`) — from `Content-Length` if provided
- `Percent` (`double?`) — `0..100` when `TotalBytes > 0`

## Validation Rules

1. **Version Normalization**: Leading `v`/`V` stripped; `-prerelease`/`+metadata` stripped; missing `Build`/`Revision` components normalized to `0` so `1.1.2` == `1.1.2.0`.
2. **Draft / Prerelease Exclusion**: Releases with `draft == true` or `prerelease == true` are rejected (`ParseLatestReleaseJson` returns `null`).
3. **Host Allowlist**: Download URLs and post-redirect URLs must use `https://` and a host in `{"github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"}`.
4. **Checksum Format**: Each line in `SHA256SUMS.txt` is matched as `<64-hex-chars><whitespace>[*]<filename>`; lookup matches `CacheCare-Setup-x64.exe` case-insensitively on basename.

## State Transitions

```mermaid
stateDiagram-v2
    [*] --> Checking: App Launch (Background)
    Checking --> UpToDate: Remote <= Current / Offline / Error (Silent)
    Checking --> UpdateAvailable: Remote > Current (Show Banner)
    UpdateAvailable --> Dismissed: User Closes Banner
    UpdateAvailable --> Downloading: User Clicks Update Now (when not busy)
    Downloading --> Verifying: Installer + SHA256SUMS.txt Downloaded
    Verifying --> Failed: Missing/Mismatch Hash (Delete Temp File + Show Error)
    Downloading --> Failed: Network/Host Error (Delete Temp File + Show Error)
    Verifying --> LaunchingInstaller: Hash Verified (Start Setup /SILENT & Exit App)
```

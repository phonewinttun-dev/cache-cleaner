# Research & Technical Decisions: In-App Update Checker & Safe Self-Updater

**Feature**: `003-auto-update-checker` | **Date**: 2026-12-25

## 1. Release Metadata & HTTP Client

- **Decision**: Use .NET 10 built-in `HttpClient` + `System.Text.Json.JsonDocument` against `https://api.github.com/repos/phonewinttun-dev/cache-cleaner/releases/latest` with `User-Agent: CacheCare/<version>` and `Accept: application/vnd.github+json`.
- **Rationale**:
  - Zero new NuGet packages; works identically in `CodexCacheCare` (`net10.0-windows`) and `CacheScanner.Check` (`net10.0`).
  - GitHub's `/releases/latest` endpoint automatically returns only the latest published, non-draft, non-prerelease release (and we still double-check `draft` and `prerelease` flags defensively).
  - Running once per app launch with a short 10-second timeout keeps traffic far below GitHub's 60 req/hr unauthenticated limit and never delays startup.
- **Alternatives Considered**:
  - Octokit.NET: Rejected as heavy external dependency for a single GET endpoint.
  - Velopack: Rejected per user's Option 1 selection; avoids replacing Inno Setup and breaking existing upgrade continuity.

## 2. URL & Redirect Security Validation

- **Decision**: Enforce HTTPS-only URLs on an explicit GitHub host allowlist (`github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`) for both parsed `browser_download_url` values and the final `HttpResponseMessage.RequestMessage?.RequestUri` after redirects.
- **Rationale**:
  - GitHub release downloads redirect from `github.com` to `objects.githubusercontent.com` or `release-assets.githubusercontent.com`. Checking both pre-request and post-redirect URIs prevents downgrade or open-redirect hijacking.
- **Alternatives Considered**:
  - Allowing any HTTPS URL: Rejected because a compromised metadata response could point to an untrusted host.

## 3. SHA-256 Checksum Manifest Format & Verification

- **Decision**: Generate `SHA256SUMS.txt` in `.github/workflows/release.yml` using standard GNU coreutils format (`<lowercase-64-hex>  <filename>`) for `CacheCare-Setup-x64.exe` and `CacheCare-portable-x64.zip`. Verify downloaded installer bytes using `System.Security.Cryptography.SHA256` and constant-time comparison (`CryptographicOperations.FixedTimeEquals`), deleting the temp installer immediately on any mismatch or parse error.
- **Rationale**:
  - Standard `SHA256SUMS.txt` format is both human-readable for manual verification and trivially parseable without third-party libraries.
  - Deleting the temp installer on failure guarantees a tampered binary is never left behind or executed.

## 4. Silent Inno Setup Upgrade Invocation

- **Decision**: Launch the verified temp installer (`%TEMP%\CacheCare-Update-<version>-<guid>.exe`) via `Process.Start(new ProcessStartInfo(path, "/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS") { UseShellExecute = true })` and immediately exit the running app (`Application.Current.Exit()`).
- **Rationale**:
  - Matches existing [installer.iss](file:///d:/cache-cleaner/scripts/installer.iss) (`PrivilegesRequired=lowest`, `DefaultDirName={localappdata}\Programs\CacheCare`, `[Run]` post-install launch).
  - `/SILENT` shows minimal progress without wizard prompts; `/CLOSEAPPLICATIONS` + immediate `Application.Current.Exit()` prevents file-in-use lock errors during overwrite.
- **Alternatives Considered**:
  - `/VERYSILENT`: Rejected because showing the brief Inno Setup progress bar reassures the user that the update is actively installing after `CacheCare` closes.

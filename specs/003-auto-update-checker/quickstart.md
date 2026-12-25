# Quickstart & Validation Guide: In-App Update Checker & Safe Self-Updater

**Feature**: `003-auto-update-checker` | **Date**: 2026-12-25

## Automated Verification (`CacheScanner.Check`)

Run the pure .NET 10 verification suite from the repository root:

```powershell
dotnet run --project CacheScanner.Check
```

**Expected outcomes**:
- All existing `CacheScanner` checks continue to pass.
- `UpdateChecker` unit checks pass:
  - Version parsing & normalization (`v1.1.1`, `1.1.2`, `1.1.2.0`, equal/older/newer comparisons).
  - Release JSON parsing (valid release, draft/prerelease rejection, missing installer asset, missing checksum asset).
  - URL security validation (allows official HTTPS GitHub release hosts, rejects `http://` and untrusted hosts).
  - `SHA256SUMS.txt` parsing & file verification (matching hash passes; tampered file or missing entry fails).

## Desktop Application Build & Manual Verification (`CodexCacheCare`)

```powershell
dotnet build CodexCacheCare\CodexCacheCare.csproj -c Debug --no-restore
```

1. Launch `CacheCare.exe` while offline (or on current latest version): confirm 0 startup delay and 0 error banners.
2. Verify `release.yml` YAML syntax and checksum generation step produces valid `SHA256SUMS.txt` entries for `CacheCare-Setup-x64.exe` and `CacheCare-portable-x64.zip`.
3. After publishing a release containing `SHA256SUMS.txt`, launch an older version (`1.1.x`) and verify:
   - Update banner appears with version number, **Update now**, and **View release notes**.
   - **Update now** is disabled while scanning/cleaning.
   - Clicking **Update now** downloads, verifies SHA-256, launches Inno Setup `/SILENT`, and exits cleanly.

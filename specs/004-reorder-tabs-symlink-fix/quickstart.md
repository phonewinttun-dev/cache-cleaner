# Quickstart Validation Guide: 004-reorder-tabs-symlink-fix

## Prerequisites
- Windows 10 22H2+ or Windows 11 (x64, standard non-elevated user account)
- .NET 10 SDK installed (`global.json`)

## 1. Automated Verification Harness (`CacheScanner.Check`)

Run the offline verification suite from the repository root:

```powershell
dotnet run --project CacheScanner.Check
```

### Expected Outcomes
- All existing checks pass (Codex, Antigravity, System & Temp, Dev Caches, cancellation, drive space, UpdateChecker).
- **TOCTOU Intermediate Junction Security Test**:
  - Scans a nested physical directory containing a file (`root/sub/target.tmp`) and a valid sibling file (`root/keep-clean/ok.tmp`).
  - Replaces `root/sub` with a real NTFS directory junction (`mklink /J`) pointing to an external protected directory containing a matching `target.tmp`.
  - Runs `CacheScanner.DeleteBatch(...)`.
  - Confirms `external/target.tmp` is completely untouched, the linked entry is counted in `SkippedFiles`, and `root/keep-clean/ok.tmp` is deleted cleanly.
- **Read-Only & Long-Path (>260 chars) Verification**:
  - Scans and deletes a verified physical `ReadOnly` file without admin elevation.
  - Scans, deletes, and prunes a deeply nested path exceeding 260 characters cleanly.
- **Cross-Device Discovery & Env-Var Override Verification**:
  - Verifies simulated single-drive, multi-drive (`C:`, `D:`, `E:`), and non-`C:` (`D:\Windows`) environments resolve system folders, system drive label, and Recycle Bin drives without hardcoded `C:`/`D:`.
  - Verifies `CODEX_HOME`, `NUGET_PACKAGES`, `NUGET_HTTP_CACHE_PATH`, `NUGET_SCRATCH`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME` (`\caches` only), and `PIP_CACHE_DIR` resolve, deduplicate when equal to defaults, and safely ignore empty, relative, malformed, or bare-root values.

## 2. Desktop Application Build & Manual Smoke Check

```powershell
dotnet build CodexCacheCare\CodexCacheCare.csproj
```

Launch `CodexCacheCare\bin\Debug\net10.0-windows10.0.26100.0\win-x64\CacheCare.exe` and verify:
1. Top tab bar order from left to right is: **System & Temp**, **Antigravity**, **Codex**, **Dev Caches**.
2. App opens on **System & Temp** by default with matching header, subtitle, status prompt, protected-data notice, and category rows.
3. Drive space card displays the detected OS system drive (e.g., `C: Drive space`) and Recycle Bin row displays detected local fixed drives (e.g., `Recycle Bin (C:, D:)`).
4. Switching across all four tabs resets prior scan state and shows the right categories/copy for each tab.
5. Scanning **System & Temp** works smoothly and **View files** / **Review cleanup** work cleanly without UAC prompts.

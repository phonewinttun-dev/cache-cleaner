# Parity & Interface Contracts: CacheCare Native Rust Rewrite

**Feature**: `005-rust-native-rewrite`  
**Baseline**: CacheCare v1.3.0 (`phonewinttun-dev/cache-cleaner`)

## 1. Environment-Variable Override Contract (7 Overrides)

All override paths pass through `normalize_override_path(raw: Option<&str>) -> Option<PathBuf>`:
- Rejects `None`, empty, or whitespace-only values.
- Rejects relative paths (must be fully qualified Windows drive or UNC path).
- Rejects invalid Windows path characters (`< > " | ? *`, control chars `< 32`, or `:` at any index other than `1`).
- Normalizes separators and strips trailing slashes; rejects bare drive roots (e.g., `C:\`, `D:`).
- Deduplicates case-insensitively per `(CacheKind, path)` (or per home/profile list for Codex).

| Env Var | Target / Category | Resolution Rule |
|---------|-------------------|-----------------|
| `CODEX_HOME` | Codex / Model catalog | Checked alongside `%USERPROFILE%\.codex` for `models_cache.json` |
| `NUGET_PACKAGES` | Dev / NuGet | Checked alongside `%USERPROFILE%\.nuget\packages` |
| `NUGET_HTTP_CACHE_PATH` | Dev / NuGet | Checked alongside `%LOCALAPPDATA%\NuGet\v3-cache` |
| `NUGET_SCRATCH` | Dev / NuGet | Checked alongside `%TEMP%\NuGetScratch` |
| `NPM_CONFIG_CACHE` | Dev / npm | Checked alongside `%LOCALAPPDATA%\npm-cache` and `%APPDATA%\npm-cache` |
| `GRADLE_USER_HOME` | Dev / Gradle | Appends `\caches` to validated override; checked alongside `%USERPROFILE%\.gradle\caches` |
| `PIP_CACHE_DIR` | Dev / pip | Checked alongside `%LOCALAPPDATA%\pip\Cache` |

## 2. Scan Scope & Protected-Data Exclusion Contract

- **System & Temp**:
  - User temp: `%TEMP%` + `%LOCALAPPDATA%\Temp` (deduplicated)
  - Windows temp: `%SystemRoot%\Temp`
  - Windows Update: `%SystemRoot%\SoftwareDistribution\Download`
  - Crash & WER: `%LOCALAPPDATA%\CrashDumps`, `%SystemRoot%\Minidump`, `%ProgramData%\Microsoft\Windows\WER`
  - Recycle Bin: `SHQueryRecycleBinW` / `SHEmptyRecycleBinW` across `DeviceEnvironment.recycle_bin_drives`
  - Excluded: `Docker / WSL`, `Downloads`
- **Antigravity**:
  - `%APPDATA%\Antigravity`:
    - Desktop & webview: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `GrShaderCache`, `ShaderCache`, plus `<DesktopFolder>.old-YYYYMMDD-HHmmss-fff`
    - App/extension/crash: `CachedData`, `CachedExtensionVSIXs`, `logs`, `Crashpad`
    - `Partitions\*`: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `Shared Dictionary` → Desktop & webview; `IndexedDB` → Caution (`AntigravityIndexedDb`)
  - `%USERPROFILE%\.gemini\antigravity`:
    - Agent runtime: `cache`, `crashes`, `browser_recordings`, `log`
    - `worktrees` → Caution (`AntigravityWorktrees`)
  - Excluded: `conversations`, `brain`, `knowledge`, `plugin_data`, `plugin_bin`, `User`, `Local Storage`, `Session Storage`, `Network`, `Partitions\*\Cookies`, `Partitions\*\Service Worker`, `mcp_config.json`
- **Codex**:
  - Profiles: `%APPDATA%\Codex`, `%LOCALAPPDATA%\Packages\OpenAI.Codex_2p2nqsd0c76g0\LocalCache\Roaming\Codex`
  - Desktop: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`
  - Backups: `<DesktopFolder>.old-YYYYMMDD-HHmmss-fff`
  - Models: `models_cache.json` under `CODEX_HOME` and `%USERPROFILE%\.codex`
  - Excluded: chats, credentials, settings, browser storage, plugins, project files

## 3. Running-Process Guard Contract

- **Antigravity**: block cleanup if any running process image name (case-insensitive, with or without `.exe`) matches `Antigravity` or `language_server`.
- **Codex**: block cleanup if any running process image name matches `codex`, `codex-app-server`, or `codex-cli`.
- **System & Temp** and **Dev Caches**: no process blocking; best-effort skip on locked/in-use/admin-protected files.

## 4. TOCTOU & Deletion Safety Contract

1. Scan never traverses `FILE_ATTRIBUTE_REPARSE_POINT` (recorded in `skipped`).
2. Before deleting any `CacheFile`:
   - `ensure_physical_path(&entry.path)` checks every ancestor component from drive root down to the file itself for `FILE_ATTRIBUTE_REPARSE_POINT`.
   - Re-reads metadata (`len`, `created_filetime`, `modified_filetime`); any mismatch skips the file without touching attributes.
   - Only after both checks pass: clears `FILE_ATTRIBUTE_READONLY` if set, then deletes file (using `\\?\` extended path for long paths).
3. Bottom-up directory pruning:
   - Collects unique parent directories strictly below each `entry.root_path`.
   - Processes deepest paths first (descending path length).
   - Re-verifies `ensure_physical_path(&dir)` and `!REPARSE_POINT`, clears `READONLY` if set, calls non-recursive `remove_dir`. Never deletes `root_path` or non-empty directories.

## 5. GitHub Releases Auto-Updater Contract

- Endpoint: `https://api.github.com/repos/phonewinttun-dev/cache-cleaner/releases/latest` (10s timeout, `User-Agent: CacheCare/<version>`, `Accept: application/vnd.github+json`).
- Ignores `draft: true` and `prerelease: true`.
- Trusted HTTPS hosts only: `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com` (verified on initial URL and final post-redirect URL).
- Assets: `CacheCare-Setup-x64.exe` and `SHA256SUMS.txt` (manifest capped at 1 MiB, `<64-hex> [*]<filename>` format).
- On checksum failure or download error: delete temp installer file immediately, never execute.
- On success: launch `<temp_installer> /SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS` and exit app cleanly.

## 6. Release Artifact & Upgrade Contract

- Target version: `2.0.0` (embedded as `ProductVersion` in `CacheCare.exe`, read automatically by `scripts/installer.iss`).
- Artifacts:
  - `CacheCare-Setup-x64.exe` — **MUST be `< 10,485,760` bytes (< 10 MB)**, Inno Setup 6, `PrivilegesRequired=lowest`, `AppId={{C3DD3636-2126-49B6-AE3E-3B2508DD723A}}`, `DefaultDirName={localappdata}\Programs\CacheCare`, `MinVersion=10.0.19045`, `SetupIconFile=..\CodexCacheCare\Assets\CacheCare.ico`.
  - `CacheCare-portable-x64.zip` — contains `CacheCare.exe` (self-contained single binary).
  - `SHA256SUMS.txt` — lowercase hex SHA-256 lines (`<hash>  <filename>`) for both artifacts.
- Upgrade cleanup: `[InstallDelete]` in `scripts/installer.iss` removes legacy v1.3.0 `.NET`/`WinAppSDK` files in `{app}` when upgrading in-place.

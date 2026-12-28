# CacheCare

A lightweight native Windows x64 desktop utility written in Rust (zero `.NET` or Windows App SDK runtimes, `<10 MB` self-contained installer) focused on inspecting and clearing selected rebuildable Windows System & Temp, Antigravity, Codex, and Developer package caches. This is an alternative fork of **Ko Sann Lynn Htun**'s [codex-cache-cleaner](https://github.com/sannlynnhtun-coding/codex-cache-cleaner).

## Run

Download **CacheCare-Setup-x64.exe** from the [latest release](https://github.com/phonewinttun-dev/cache-cleaner/releases/latest). The self-contained installer targets Windows 10 22H2 (build 19045) or later on x64, requires no external runtimes or hardware GPU acceleration (works reliably on desktop PCs, basic VMs, and Remote Desktop), and installs for the current user with a Start menu shortcut (and optional Desktop shortcut). Upgrading over v1.3.0 automatically removes obsolete legacy runtime files. On launch, CacheCare automatically detects your Windows OS drive, system folders, and ready local fixed drives, opens maximized on **System & Temp** by default, and displays a live **System drive space** overview card.

1. Choose **System & Temp** (default), **Antigravity**, **Codex**, or **Dev Caches**, then select **Scan cache** to see item count and size by category.
2. Use **View files** on any non-empty category to open a responsive, virtualized read-only inspection list (sorted largest-first with instant path search/filter) before deciding what to clear.
3. Select the categories to clear and choose **Review cleanup** to read category-specific safety warnings.
4. For **Antigravity** and **Codex**, exit the target application before confirming deletion. For **System & Temp** and **Dev Caches**, locked or administrator-protected files are skipped safely and reported without requiring elevation. Cleanup permanently deletes selected items, prunes empty subdirectories, and refreshes the system drive space card.

## Cleanup scope

### System & Temp (Default)

- **User temp files**: active `%TEMP%` and `%LOCALAPPDATA%\Temp` (deduplicated)
- **Windows temp files**: `%SystemRoot%\Temp` (best-effort without admin)
- **Windows Update download cache**: `%SystemRoot%\SoftwareDistribution\Download` (best-effort without admin)
- **Crash dumps & error reports**: `%LOCALAPPDATA%\CrashDumps`, `%SystemRoot%\Minidump`, `%ProgramData%\Microsoft\Windows\WER`
- **Recycle Bin (Detected local fixed drives) (Caution)**: emptied via Win32 Shell APIs (`SHQueryRecycleBinW` / `SHEmptyRecycleBinW`) across all ready local fixed drives detected on startup (excluding removable and network drives).

`Docker / WSL` and `Downloads` are intentionally excluded from automated cleanup.

### Antigravity

- **Desktop & webview cache**: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, `GrShaderCache`, `ShaderCache`, `.old-YYYYMMDD-HHmmss-fff` backups under `%APPDATA%\Antigravity`, plus `Partitions\*\(Cache | Code Cache | GPUCache | DawnGraphiteCache | DawnWebGPUCache | Shared Dictionary)`.
- **App, extension & crash cache**: `CachedData`, `CachedExtensionVSIXs`, `logs`, and `Crashpad` under `%APPDATA%\Antigravity`.
- **Agent runtime cache**: `cache`, `crashes`, `browser_recordings`, and `log` under `%USERPROFILE%\.gemini\antigravity`.
- **Agent worktrees (Caution)**: `%USERPROFILE%\.gemini\antigravity\worktrees` — unchecked by default; deleting removes all worktree folders including uncommitted/unmerged code.
- **Webview IndexedDB (Caution)**: `%APPDATA%\Antigravity\Partitions\*\IndexedDB` — unchecked by default; clearing resets local webview app state/sign-in.

Conversations, brain artifacts, knowledge, plugin data/binaries, `User` settings, `Local Storage`, `Session Storage`, `Network`, `Cookies`, `Service Worker`, and MCP configuration (`mcp_config.json`) are outside this scope.

### Codex

- **Desktop cache**: `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, and `DawnWebGPUCache` under the Codex roaming profile, including the observed Microsoft Store profile.
- **Previous cache copies**: timestamped `.old-YYYYMMDD-HHmmss-fff` backups of those desktop cache folders.
- **Model catalog**: `models_cache.json` under `CODEX_HOME` (when configured) and the default `%USERPROFILE%\.codex` directory (deduplicated).

Chats, credentials, settings, browser storage, plugins, and project files are outside this scope.

### Dev Caches

- **NuGet package caches**: `NUGET_PACKAGES` / `%USERPROFILE%\.nuget\packages`, `NUGET_HTTP_CACHE_PATH` / `%LOCALAPPDATA%\NuGet\v3-cache`, `NUGET_SCRATCH` / `%TEMP%\NuGetScratch`
- **npm cache**: `NPM_CONFIG_CACHE` / `%LOCALAPPDATA%\npm-cache`, `%APPDATA%\npm-cache`
- **Gradle caches**: `%GRADLE_USER_HOME%\caches` / `%USERPROFILE%\.gradle\caches`
- **Maven repository**: `%USERPROFILE%\.m2\repository`
- **pip cache**: `PIP_CACHE_DIR` / `%LOCALAPPDATA%\pip\Cache`

Standard environment-variable overrides are normalized, deduplicated against defaults, and validated (empty, relative, malformed, and bare drive-root values are ignored safely). Cleared developer packages will be re-downloaded by their toolchains on the next build/restore.

## Safety guarantees

- Skips symbolic links, junctions, and reparse points during scanning, verifies the full path ancestry (every ancestor and intermediate directory down to each file) immediately before deletion, and re-verifies every directory before pruning (TOCTOU symlink/junction protection).
- Verifies file size and exact Windows UTC creation/modified `FILETIME` timestamps match the scan snapshot before clearing `ReadOnly` attributes or deleting verified physical files.
- Supports deeply nested (>260-character) paths via extended-length Win32 paths and non-elevated best-effort cleanup consistently across Windows devices.
- Prunes empty subdirectories bottom-up without deleting the scan root or folders holding skipped files.
- Supports live progress reporting and cooperative cancellation for large scans/cleanups.
- Checks GitHub Releases once per launch in the background and requires SHA-256 checksum verification (`SHA256SUMS.txt`) on trusted HTTPS GitHub hosts before launching an update installer.

## Build from source

From the repository root, use the Rust `x86_64-pc-windows-msvc` toolchain on Windows.

```powershell
cargo test --workspace
cargo run -p cache_scanner_check
cargo build --release -p codex_cache_care
```

To build the self-contained installer, copy `target\release\CacheCare.exe` into `portable\` and run Inno Setup 6 (6.3 or later):

```powershell
New-Item -ItemType Directory -Force -Path portable | Out-Null
Copy-Item target\release\CacheCare.exe portable\CacheCare.exe -Force
ISCC.exe scripts\installer.iss
```

Originally created by **Ko Sann Lynn Htun** ([codex-cache-cleaner](https://github.com/sannlynnhtun-coding/codex-cache-cleaner)). CacheCare is an independent utility.

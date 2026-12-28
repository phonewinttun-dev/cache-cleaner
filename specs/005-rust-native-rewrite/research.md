# Research & Technical Decisions: Lightweight Native Windows Rewrite of CacheCare

**Feature**: `005-rust-native-rewrite`  
**Date**: 2026-12-28 (Updated post-clarification)

## 1. Desktop UI Toolkit Selection (Non-GPU / VM / RDP Requirement)

- **Decision**: Use **Pure Native Win32 (`windows-sys` + Common Controls v6 `ComCtl32` + virtual `SysListView32` `LVS_OWNERDATA`)** with embedded `PerMonitorV2` DPI awareness and `Common-Controls` v6 assembly manifest.
- **Rationale**:
  - **100% Non-GPU / VM / RDP Reliability**: Uses standard Windows GDI/User32/ComCtl32 controls with zero OpenGL, Vulkan, or DirectX hardware acceleration requirements. Guaranteed to launch cleanly on basic VMs, Hyper-V, Remote Desktop sessions, and every Windows 10 22H2+ / Windows 11 x64 machine.
  - **Ultra-Compact Footprint**: Single statically linked `CacheCare.exe` (~1–2 MB release binary with LTO + strip; ~0.6–1.2 MB inside LZMA2 Inno Setup installer), 8x–10x below the `<10 MB` budget with zero external runtimes (`.NET`, `WinAppSDK`, `WebView2`).
  - **Instant Performance at Scale**: Cold launch in `<100 ms`; native virtual `ListView` (`LVS_OWNERDATA` + `LVN_GETDISPINFOW`) renders 20,000–100,000+ scanned files in the **View files** modal in `<50 ms` with instant substring filtering and zero UI lag.
  - **Native Accessibility & UX**: Standard Win32 controls (`WC_TABCONTROL`, `BUTTON`/`BS_AUTOCHECKBOX`, `PROGRESS_CLASS`, `EDIT`, `SysListView32`) provide native keyboard navigation, focus rings, Segoe UI typography, and Windows UI Automation (UIA) support automatically.
  - **Fast Builds & Zero Licensing Risk**: Uses only MIT/Apache-2.0 `windows-sys`, avoiding multi-hundred-crate GPU/shader build trees.
- **Alternatives considered**:
  - *`eframe`/`egui` (`glow`)*: Requires OpenGL 2.0+; fails on basic VMs/RDP without hardware OpenGL drivers.
  - *`eframe`/`egui` (`wgpu`)*: Supports DX12 WARP software fallback, but pulls in a large dependency tree (`wgpu`, `naga`, `winit`) adding ~6–9 MB to the executable and risking the `<10 MB` budget.
  - *Tauri 2*: Requires external Microsoft Edge WebView2 runtime and Node/JS toolchain.
  - *Slint*: Dual-licensed (GPLv3/commercial) and adds `.slint` DSL compiler overhead.

## 2. Windows Native OS & Filesystem Interop

- **Decision**: Use `windows-sys` (minimal feature flags) for all Win32 OS, filesystem, shell, process, and UI APIs, paired with an explicit extended-length path (`\\?\`) helper for paths >260 characters.
- **Rationale**:
  - Exact Win32 APIs for v1.3.0 parity:
    - Known folders: `SHGetKnownFolderPath` (`FOLDERID_Windows`, `FOLDERID_ProgramData`, `FOLDERID_Profile`, `FOLDERID_RoamingAppData`, `FOLDERID_LocalAppData`).
    - Drive discovery & space: `GetLogicalDriveStringsW`, `GetDriveTypeW` (`DRIVE_FIXED`), `GetDiskFreeSpaceExW` (verifies drive readiness without media prompts).
    - Recycle Bin: `SHQueryRecycleBinW`, `SHEmptyRecycleBinW` (`SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND`, treating `S_OK` and `E_UNEXPECTED` `0x8000FFFF` as success).
    - Process guard: `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)` + `Process32FirstW` / `Process32NextW` matching `Antigravity.exe`, `language_server.exe`, `codex.exe`, `codex-app-server.exe`, `codex-cli.exe` (case-insensitive).
    - Reparse-point, attributes & exact timestamps: `GetFileAttributesW` (`FILE_ATTRIBUTE_REPARSE_POINT`, `FILE_ATTRIBUTE_READONLY`), `SetFileAttributesW`, `DeleteFileW`, `RemoveDirectoryW`, and `std::os::windows::fs::MetadataExt` for exact 64-bit `FILETIME` creation/write timestamps.
    - Shell launch: `ShellExecuteW` to open HTTPS release notes URLs and launch verified Inno Setup upgrades.
  - Prepending `\\?\` for long absolute paths guarantees >260-character path support even when the Windows `LongPathsEnabled` registry key is disabled, complementing `<longPathAware>true</longPathAware>` in `CodexCacheCare/app.manifest`.

## 3. Background HTTP Client & SHA-256 Auto-Updater

- **Decision**: Use `ureq` (blocking HTTP client on a background `std::thread`) with Windows native TLS (`native-tls` / Schannel), plus `sha2` and `serde_json`.
- **Rationale**:
  - Zero `tokio`/`hyper`/`reqwest` async runtime overhead; uses `std::thread` + `std::sync::mpsc` + Win32 `PostMessageW` (`WM_APP + N`) to wake the UI thread immediately with 0 ms polling overhead.
  - Windows Schannel (`native-tls`) uses the OS certificate store, respects enterprise Windows proxies/root CAs, and avoids bundling a separate TLS root store.
  - Validates both initial and post-redirect URLs against the exact v1.3.0 trusted HTTPS allowlist (`github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`), caps `SHA256SUMS.txt` at 1 MiB, and compares the 32-byte SHA-256 digest in constant time.

## 4. Repository Structure, Version `2.0.0` & Upgrade Continuity

- **Decision**:
  - Preserve the existing repository folder layout using a root `Cargo.toml` workspace:
    - `CodexCacheCare/`: Main Rust crate (`codex_cache_care` lib + `CacheCare` binary), keeping `CodexCacheCare/Assets/CacheCare.ico` and `CodexCacheCare/app.manifest` in-place.
    - `CacheScanner.Check/`: Offline verification & integration test crate (`cache_scanner_check`), runnable via both `cargo test --workspace` and `cargo run -p cache_scanner_check`.
    - Retire legacy `.csproj`, `.xaml`, `.cs`, and `global.json` files once Rust parity is verified.
  - Set workspace release version to **`2.0.0`** (`ProductVersion = 2.0.0.0` embedded via `winresource` in `CodexCacheCare/build.rs`), so `scripts/installer.iss` reads `2.0.0` directly from `CacheCare.exe` and existing `v1.3.0` users auto-update seamlessly.
  - Preserve Inno Setup `AppId={{C3DD3636-2126-49B6-AE3E-3B2508DD723A}}`, `DefaultDirName={localappdata}\Programs\CacheCare`, `PrivilegesRequired=lowest`, `SetupIconFile=..\CodexCacheCare\Assets\CacheCare.ico`, and asset names (`CacheCare-Setup-x64.exe`, `CacheCare-portable-x64.zip`, `SHA256SUMS.txt`).
  - Add `[InstallDelete]` entries in `scripts/installer.iss` to remove obsolete v1.3.0 `.NET` / `WinAppSDK` runtime files (`*.dll`, `*.pri`, `*.winmd`, `*.mui`, `*.deps.json`, `*.runtimeconfig.json`, `*.xbf`, `en-us`, etc.) on in-place upgrade.
  - Configure `[profile.release]` with `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, and `panic = "abort"`.

# Implementation Plan: Lightweight Native Windows Rewrite of CacheCare

**Branch**: `005-rust-native-rewrite` | **Date**: 2026-12-28 (Updated post-clarification) | **Spec**: [spec.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/spec.md)  
**Input**: Feature specification from `/specs/005-rust-native-rewrite/spec.md`

## Summary

Rewrite CacheCare (`v2.0.0`) in-place within the existing repository structure (`CodexCacheCare/` + `CacheScanner.Check/` coordinated by a root `Cargo.toml` workspace) as a lightweight, self-contained native Windows x64 Rust desktop application using pure Win32 / Common Controls v6 (`windows-sys`) + `ureq` (Windows Schannel TLS) + `sha2`. Delivers full v1.3.0 feature parity, 100% non-GPU/VM/RDP launch reliability, a `<10 MB` (target ~1–2 MB) Inno Setup installer with zero external runtimes, seamless in-place upgrade over v1.3.0, comprehensive offline automated tests, and an updated GitHub Actions release pipeline.

## Technical Context

**Language/Version**: Rust (2021 edition, `rustc 1.101.0` / `x86_64-pc-windows-msvc`), release version `2.0.0`  
**Primary Dependencies**:
- GUI & Windows Native APIs: `windows-sys` (User32, GDI32, ComCtl32 v6 + virtual `SysListView32`, Shell32 Recycle Bin & Known Folders, FileSystem/Attributes, Toolhelp32 Process Snapshot, `ShellExecuteW`)
- Updater & Serialization: `ureq` (with `native-tls` / Windows Schannel), `sha2`, `serde`, `serde_json`
- Build resources: `winresource` (`CodexCacheCare/build.rs` embedding `CodexCacheCare/Assets/CacheCare.ico`, `CodexCacheCare/app.manifest` with `Common-Controls` v6 + `PerMonitorV2` + `longPathAware=true`, and `ProductVersion = 2.0.0`)

**Storage**: Stateless local filesystem inspection/cleanup (no local database or persistent config)  
**Testing**: `cargo test --workspace` and `cargo run -p cache_scanner_check` (100% offline, non-elevated tests covering env-var overrides, discovery, scanner parity, protected exclusions, TOCTOU intermediate-dir junctions/symlinks, snapshot mismatch, ReadOnly, >260-char paths, bottom-up pruning, and updater/SHA-256 verification)  
**Target Platform**: Windows 10 22H2 (build 19045)+ / Windows 11 x64, including basic VMs and Remote Desktop sessions without hardware GPU acceleration  
**Project Type**: Native Windows desktop application (Rust Cargo workspace preserving `CodexCacheCare/` and `CacheScanner.Check/`)  
**Performance Goals**: Cold launch `<1 s` (target `<100 ms`); **View files** open & filter on 20,000+ items `<2 s` (virtual `LVS_OWNERDATA` ListView); cooperative cancel `<2 s`; 0 ms UI blocking from background update check  
**Constraints**: `CacheCare-Setup-x64.exe` strictly `<10 MB` (`< 10,485,760` bytes); zero `.NET` / `WinAppSDK` / `WebView2` / hardware-GPU dependencies; non-elevated per-user install and best-effort cleanup; full-path TOCTOU symlink/junction protection  
**Scale/Scope**: 4 tabs, 18 cache categories, 7 env-var overrides, 2 modal dialogs (**View files**, **Review cleanup**), live drive space card, background SHA-256 updater, Inno Setup + GitHub Actions release pipeline

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- `.specify/memory/constitution.md` currently contains the default template placeholders with no project-specific ratified overrides.
- Applying core engineering standards (simplicity, library/UI separation for offline testability, security-first TOCTOU & SHA-256 verification, zero unnecessary abstractions):
  - **Library-first core**: All non-UI logic (`models`, `win_api`, `env`, `scanner`, `cleaner`, `updater`) lives in `CodexCacheCare/src/lib.rs` so `CacheScanner.Check/` verifies 100% of business and safety logic offline without launching a GUI window.
  - **Minimal dependency footprint**: Pure Win32 UI + `ureq` + `sha2` + `serde_json` — no async runtime (`tokio`), no web engine (`WebView2`), no GPU/shader stack (`wgpu`/`glow`).
  - **Post-design re-check**: PASS — all clarifications (`CodexCacheCare/` + `CacheScanner.Check/` layout, non-GPU reliability, `v2.0.0`) are satisfied with zero unjustified complexity.

## Project Structure

### Documentation (this feature)

```text
specs/005-rust-native-rewrite/
├── plan.md                              # This file (/speckit-plan output)
├── research.md                          # Phase 0 technical decisions & tradeoffs
├── data-model.md                        # Phase 1 entities, categories, UI state machine
├── quickstart.md                        # Phase 1 build, test, and validation guide
├── contracts/
│   └── parity-and-interfaces.md         # v1.3.0 parity, TOCTOU, env-var, updater, installer contracts
└── tasks.md                             # Phase 2 output (/speckit-tasks — not created here)
```

### Source Code (repository root — preserving current project structure)

```text
Cargo.toml                               # Cargo workspace: members = ["CodexCacheCare", "CacheScanner.Check"], version = "2.0.0", [profile.release]

CodexCacheCare/
├── Cargo.toml                           # Package "codex_cache_care" (lib + [[bin]] name = "CacheCare")
├── build.rs                             # Embeds Assets/CacheCare.ico, app.manifest, and ProductVersion 2.0.0
├── app.manifest                         # Common-Controls v6 + PerMonitorV2 DPI + longPathAware=true + Win10/11 compatibility
├── Assets/
│   ├── CacheCare.ico                    # Preserved app & installer icon
│   ├── CacheCare.png
│   └── CacheCare.svg
└── src/
    ├── lib.rs                           # Public core exports for CacheScanner.Check offline tests
    ├── main.rs                          # #![windows_subsystem = "windows"] entry point + InitCommonControlsEx + Win32 message loop
    ├── models.rs                        # CacheTarget, CacheKind, CategoryDescriptor, CacheFile, ScanResult, CleanupOutcome, DriveSpaceInfo
    ├── win_api.rs                       # Safe wrappers over windows-sys (KnownFolders, FixedDrives, RecycleBin, Processes, \\?\ LongPaths, Attributes, ShellExecute)
    ├── env.rs                           # DeviceEnvironment discovery & 7 env-var override normalization/dedup
    ├── scanner.rs                       # System, Antigravity, Codex, Developer scan routines + throttled progress & AtomicBool cancel
    ├── cleaner.rs                       # Full-path TOCTOU checks, snapshot validation, ReadOnly/>260 deletion, bottom-up pruning, process guard
    ├── updater.rs                       # GitHub Releases API check, trusted-host HTTPS validation, SHA-256 download/verify, silent launch
    └── ui/
        ├── mod.rs                       # Main HWND, WM_APP worker message dispatch, DPI-scaled layout, Segoe UI font, window state
        ├── dashboard.rs                 # Update banner, Drive space card, 4-tab bar, category rows, action/progress bar
        └── modals.rs                    # View files dialog (virtual SysListView32 LVS_OWNERDATA + live filter) & Review cleanup dialog (caution warnings)

CacheScanner.Check/
├── Cargo.toml                           # Package "cache_scanner_check" depending on codex_cache_care
├── src/
│   └── main.rs                          # Runnable offline verification CLI entrypoint (parity with former dotnet run --project CacheScanner.Check)
└── tests/
    ├── env_and_discovery.rs             # DeviceEnvironment, drive ordering, 7 env-var overrides & invalid inputs
    ├── scanner_parity.rs                # System, Antigravity, Codex, Developer scopes + protected-data exclusions
    ├── safety_and_toctou.rs             # Intermediate-dir junction/symlink TOCTOU, snapshot mismatch, ReadOnly, >260 paths, bottom-up pruning
    └── updater_verification.rs          # Semver parsing, draft/prerelease filter, trusted-host HTTPS, SHA256SUMS parsing & tamper rejection

scripts/
└── installer.iss                        # Updated Inno Setup 6 script (AppId preserved, Assets path preserved, [InstallDelete] for legacy v1.3.0 files)

.github/workflows/
└── release.yml                          # Updated CI: cargo test --workspace, cargo build --release, ISCC, <10 MB gate, portable zip, SHA256SUMS.txt
```

**Structure Decision**: Preserves the exact existing top-level directories (`CodexCacheCare/`, `CacheScanner.Check/`, `scripts/`, `.github/workflows/`, `specs/`) as a Cargo workspace with `CodexCacheCare` producing `CacheCare.exe` and `CacheScanner.Check` owning the offline verification suite. Legacy `.NET` files (`*.csproj`, `*.cs`, `*.xaml`, `global.json`) are removed in-place as part of the rewrite.

## Architecture Overview

```mermaid
flowchart TB
    UI["CodexCacheCare/src/ui/*<br/>Pure Win32 + ComCtl32 v6 + Virtual LVS_OWNERDATA<br/>(Zero GPU/OpenGL dependency, VM & RDP safe)"]
    BG["std::thread Workers<br/>mpsc + PostMessageW(WM_APP) + AtomicBool Cancel"]
    Core["CodexCacheCare/src/lib.rs<br/>env | scanner | cleaner | updater | models"]
    Win["CodexCacheCare/src/win_api.rs (windows-sys)<br/>KnownFolders, FixedDrives, RecycleBin, Processes, \\?\ LongPaths, FILETIME"]
    Net["ureq + native-tls (Schannel) + sha2<br/>GitHub Releases HTTPS + SHA-256"]
    Tests["CacheScanner.Check/<br/>Offline cargo test + CLI check runner"]

    UI <--> BG
    BG --> Core
    Core --> Win
    Core --> Net
    Tests --> Core
```

## Complexity Tracking

No constitution violations. Pure Win32 + minimal `windows-sys`/`ureq`/`sha2` avoids GPU/runtime bloat while preserving the existing repository structure.

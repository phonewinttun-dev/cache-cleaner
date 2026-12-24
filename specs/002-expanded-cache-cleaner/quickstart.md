# Quickstart & Validation Guide: Expanded Cache Cleaner

**Feature**: `002-expanded-cache-cleaner` | **Date**: 2026-12-25

## Prerequisites

- Windows 10 22H2+ or Windows 11 (x64)
- .NET 10 SDK (`dotnet --version` matches `global.json`)
- Network access for initial `dotnet restore` of `CodexCacheCare` (Windows App SDK packages)

## Automated Scanner Verification (`CacheScanner.Check`)

Run the pure .NET 10 verification suite from the repository root:

```powershell
dotnet run --project CacheScanner.Check
```

**Expected outcomes**:
- Existing Codex and Antigravity checks continue to pass.
- Antigravity scan discovers `Partitions\*\(Cache|Code Cache|GPUCache|DawnWebGPUCache|DawnGraphiteCache|Shared Dictionary)`, `Crashpad`, `GrShaderCache`, `ShaderCache`, agent `log`, `worktrees` (`AntigravityWorktrees`), and `Partitions\*\IndexedDB` (`AntigravityIndexedDb`).
- Protected paths (`conversations`, `brain`, `knowledge`, `plugin_data`, `User`, `Local Storage`, `Session Storage`, `Cookies`, `Service Worker`, `mcp_config.json`) remain 100% excluded and untouched.
- System & Temp and Dev Caches fixture scans accurately categorize target roots and skip missing folders cleanly.
- Reparse-point / symlink / junction fixtures are skipped during both scanning and deletion.
- TOCTOU modified-file fixtures are rejected on deletion.
- Empty subdirectories under a cleaned cache root are pruned while preserving the root folder and any folder holding skipped files.
- Cancellation via `CancellationToken` halts scanning and deletion cleanly.
- `DriveSpaceInfo` returns valid positive `TotalBytes` and `FreeBytes` for `C:`.

## Desktop Application Build & Manual Verification (`CodexCacheCare`)

1. Restore and build the WinUI 3 application:

```powershell
dotnet restore CodexCacheCare\CodexCacheCare.csproj
dotnet build CodexCacheCare\CodexCacheCare.csproj -c Debug
```

2. Launch `CodexCacheCare` and verify each user journey:
   - **C: Drive Space Card (US5)**: Confirm `C:` Used / Free / Total and usage bar display on launch.
   - **Antigravity Missing Caches & Caution Categories (US2)**: Scan **Antigravity**, verify Desktop/Webview, App/Crashpad, Agent, `Agent worktrees` (caution badge), and `Webview IndexedDB` (caution badge) appear with expected sizes and unchecked by default.
   - **Category File Review (US1)**: Click **View files** on a populated category (including one with thousands of files), verify files render sorted largest-first with path, size, and last-modified timestamp, and confirm search filtering stays responsive.
   - **Tailored Pre-Deletion Warnings (US1)**: Select categories (including a caution category) and click **Review cleanup**; verify the confirmation dialog shows every selected category's count, size, and tailored safety warning. Click **Cancel** and verify zero files are deleted.
   - **System & Temp (US3)**: Switch to **System & Temp**, scan `%TEMP%`, `Windows Temp`, `Windows Update`, `Crash Dumps / WER`, and `Recycle Bin`; clean User Temp and verify locked files are skipped gracefully without blocking cleanup and the `C:` Drive Space card updates with freed space.
   - **Dev Caches & Cancel (US4)**: Switch to **Dev Caches**, start a scan, verify live progress and Cancel responsiveness.

# Implementation Plan: Reorder Cleanup Tabs, Full-Path Link Safety & Cross-Device Windows Discovery

**Branch**: `004-reorder-tabs-symlink-fix` | **Date**: 2026-12-28 | **Spec**: [spec.md](file:///d:/cache-cleaner/specs/004-reorder-tabs-symlink-fix/spec.md)

**Input**: Feature specification from `/specs/004-reorder-tabs-symlink-fix/spec.md`

## Summary

Deliver three tightly scoped improvements to `CacheCare` without adding external dependencies or extra projects:
1. **Tab Reordering & Startup Default**: Reorder the `SelectorBar` tabs in `MainWindow.xaml(.cs)` to **System & Temp** (default on startup), **Antigravity**, **Codex**, **Dev Caches**, aligning startup copy and `README.md`.
2. **Full-Path TOCTOU Link Protection & Reliable Non-Elevated Deletion**: Fix the `DeleteBatch` symlink/junction gap in `CacheScanner.cs` by enforcing full-path `EnsurePhysicalPath(entry.Path)` immediately before attribute clearing and deletion for every file (and `EnsurePhysicalPath(dir)` during bottom-up empty-directory pruning), safely clearing `ReadOnly` only on verified physical entries, and enabling `longPathAware` in `app.manifest` + >260-char path verification.
3. **Cross-Device Windows Path & Drive Auto-Discovery**: Add a focused, pure `net10.0` `CacheEnvironment.cs` (linked into `CacheScanner.Check`) that discovers the OS system drive, OS known folders, and ready local fixed Recycle Bin drives on initial launch (removing hardcoded `C:`/`D:`/`C:\Windows`/`C:\ProgramData` assumptions) and resolves standard environment-variable cache overrides (`CODEX_HOME`, `NUGET_*`, `NPM_CONFIG_CACHE`, `GRADLE_USER_HOME`, `PIP_CACHE_DIR`) with validation and case-insensitive deduplication.

## Technical Context

**Language/Version**: C# 13 / .NET 10 (`net10.0-windows10.0.26100.0` for `CodexCacheCare`, `net10.0` for `CacheScanner.Check`)

**Primary Dependencies**: .NET 10 BCL (`System.IO`, `System.Runtime.InteropServices`), existing `Microsoft.WindowsAppSDK` 2.1.3 (zero new NuGet packages)

**Storage**: Local Windows NTFS/fixed drives (stateless runtime discovery on startup; no persistent settings database)

**Testing**: `CacheScanner.Check` console verification harness (`dotnet run --project CacheScanner.Check`) + WinUI 3 build verification (`dotnet build CodexCacheCare\CodexCacheCare.csproj`)

**Target Platform**: Windows 10 22H2+ / Windows 11 (x64, standard non-elevated user account)

**Project Type**: Windows desktop utility (`WinExe`) + linked pure-.NET test harness

**Performance Goals**: Zero noticeable UI startup delay during drive/OS folder discovery; live throttled progress (100 ms) and cooperative cancellation preserved during large nested cache scans/cleanups

**Constraints**: `CacheEnvironment.cs` and `CacheScanner.cs` MUST remain pure `net10.0` with zero WinUI/XAML dependencies so `CacheScanner.Check` compiles directly against them; non-elevated best-effort operation (no UAC manifest elevation); zero new NuGet dependencies; never clear `ReadOnly` or delete before full-path reparse-point + snapshot verification

**Scale/Scope**: 1 new pure-.NET file (`CacheEnvironment.cs`), targeted updates to `CacheScanner.cs`, `MainWindow.xaml`, `MainWindow.xaml.cs`, `app.manifest`, `CacheScanner.Check.csproj`, `CacheScanner.Check/Program.cs`, and `README.md`

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- `.specify/memory/constitution.md` contains template placeholders with no ratified custom overrides.
- Repository engineering principles enforced: pragmatic simplicity (smallest complete change, zero new projects/packages), security-first (full-path TOCTOU symlink/junction verification before any attribute mutation or deletion; bare-root env-var rejection), deterministic automated verification in `CacheScanner.Check`.
- **Pre-Phase 0 Gate Result**: PASS.
- **Post-Phase 1 Gate Result**: PASS (`CacheEnvironment.cs` stays pure `net10.0`, no speculative abstractions, full offline testability for cross-device and TOCTOU scenarios).

## Project Structure

### Documentation (this feature)

```text
specs/004-reorder-tabs-symlink-fix/
├── plan.md                                 # This file
├── research.md                             # Phase 0 technical decisions
├── data-model.md                           # Phase 1 entities, validation rules, tab state
├── quickstart.md                           # Phase 1 validation guide
├── contracts/
│   └── cache-environment-and-scanner.md    # Module & UI contracts
├── checklists/
│   └── requirements.md                     # Spec quality checklist (16/16 passing)
└── tasks.md                                # Phase 2 task breakdown (/speckit-tasks)
```

### Source Code (repository root)

```text
CodexCacheCare/
├── CacheEnvironment.cs      # NEW: pure net10.0 startup drive/OS folder discovery & env-var root resolution
├── CacheScanner.cs          # Full-path EnsurePhysicalPath per file/prune, verified ReadOnly delete, dynamic RecycleBinDrives & multi-home Codex support
├── MainWindow.xaml          # Reordered SelectorBar (System & Temp default first), System & Temp initial copy, named DriveSpaceTitle
├── MainWindow.xaml.cs       # Startup CacheEnvironment.Discover(), dynamic Drive space & Recycle Bin copy, System default activeTarget
└── app.manifest             # Add longPathAware=true for Windows long-path support

CacheScanner.Check/
├── CacheScanner.Check.csproj # Link ..\CodexCacheCare\CacheEnvironment.cs
└── Program.cs                # Regression tests: TOCTOU intermediate junction (mklink /J), ReadOnly delete, >260-char path, cross-device discovery & env-var overrides

README.md                     # Update tab order, default startup tab, dynamic drive/OS discovery & env-var overrides
```

**Structure Decision**: Reuse the existing 2-project layout (`CodexCacheCare` + linked `CacheScanner.Check`) by adding one small pure-.NET file (`CacheEnvironment.cs`) matching the precedent established by `UpdateChecker.cs` in feature `003-auto-update-checker`.

## Complexity Tracking

No constitution violations; zero new projects or dependencies.

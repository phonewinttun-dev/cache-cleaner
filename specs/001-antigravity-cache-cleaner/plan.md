# Implementation Plan: Antigravity-Focused Dual-Target Cache Cleaner

**Branch**: `001-antigravity-cache-cleaner` | **Date**: 2026-12-13 | **Spec**: [spec.md](file:///d:/cache-cleaner/specs/001-antigravity-cache-cleaner/spec.md)

**Input**: Feature specification from `/specs/001-antigravity-cache-cleaner/spec.md`

## Summary

Extend the existing WinUI 3 `CodexCacheCare` application into an **Antigravity-focused dual-target cache cleaner** supporting **Antigravity** (primary/default target) and **Codex** (secondary target). Core scanning, path-safety, TOCTOU verification, and target-specific running-process guards live in `CacheScanner.cs`; `MainWindow.xaml` and `MainWindow.xaml.cs` add target switching (defaulting to Antigravity), target-specific category descriptors and protected-data notices, and clean state isolation between targets. `CacheScanner.Check` is extended to verify Antigravity and Codex scan/delete/exclusion behavior using isolated temp fixtures.

## Technical Context

**Language/Version**: C# (.NET 10, `net10.0-windows10.0.26100.0` for GUI, `net10.0` for `CacheScanner.Check`)  
**Primary Dependencies**: `Microsoft.WindowsAppSDK` `2.1.3`, `Microsoft.Windows.SDK.BuildTools` `10.0.28000.1839`  
**Storage**: Local Windows filesystem (`%APPDATA%\Antigravity`, `%USERPROFILE%\.gemini\antigravity`, `%APPDATA%\Codex`, `%LOCALAPPDATA%\Packages\OpenAI.Codex_2p2nqsd0c76g0\LocalCache\Roaming\Codex`, `CODEX_HOME` / `%USERPROFILE%\.codex`)  
**Testing**: `CacheScanner.Check` console fixture runner (`dotnet run --project CacheScanner.Check`) and `dotnet build CodexCacheCare`  
**Target Platform**: Windows 10 22H2+ (x64), unpackaged self-contained WinUI 3 desktop application  
**Project Type**: Desktop app (`CodexCacheCare`) + standalone verification console app (`CacheScanner.Check`)  
**Performance Goals**: Scan typical cache trees (hundreds of MB / thousands of files) in < 5 seconds off-UI-thread via `Task.Run`  
**Constraints**: Exclude all reparse points/symlinks (`EnsurePhysicalPath`), enforce TOCTOU metadata match before deletion, block deletion if target processes are running, zero modification to protected user data  
**Scale/Scope**: Single-window desktop utility, 2 targets, 6 total cache categories (3 Antigravity, 3 Codex)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

`.specify/memory/constitution.md` currently contains the default template without custom ratified gates. Applying the repository's existing engineering standards:
- **Simplicity & Minimalism**: Keep the existing two-project structure (`CodexCacheCare` + `CacheScanner.Check`) with no new NuGet packages, no speculative service/DI layers, and direct extension of `CacheScanner.cs` and `MainWindow`.
- **Safety First**: Preserve `EnsurePhysicalPath` reparse-point checks, TOCTOU `FileInfo` verification in `Delete`, and add target-scoped `IsTargetRunning(CacheTarget)` guards.
- **Verification**: All scanner changes must be covered by deterministic temp-directory assertions in `CacheScanner.Check/Program.cs`.

## Project Structure

### Documentation (this feature)

```text
specs/001-antigravity-cache-cleaner/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── checklists/
│   └── requirements.md  # Spec quality checklist
└── tasks.md             # Phase 2 output (/speckit-tasks)
```

### Source Code (repository root)

```text
CodexCacheCare/
├── CacheScanner.cs          # Target-aware scanning, process guard, and safe deletion
├── MainWindow.xaml          # Target selector (Antigravity default / Codex), dashboard, bottom bar
├── MainWindow.xaml.cs       # Target switching, scan/review/clear orchestration, protected-data text
├── CodexCacheCare.csproj    # Existing WinUI 3 project (unchanged dependencies)
└── Assets/                  # Existing app assets

CacheScanner.Check/
├── CacheScanner.Check.csproj # Links ..\CodexCacheCare\CacheScanner.cs
└── Program.cs                # Fixture tests for Antigravity + Codex scan, exclusion, TOCTOU, delete

scripts/
└── installer.iss             # Existing Inno Setup script
```

**Structure Decision**: Keep the existing two-project layout and update `CacheScanner.cs`, `MainWindow.xaml`, `MainWindow.xaml.cs`, and `CacheScanner.Check/Program.cs` in place. No new projects or external dependencies are needed.

## Complexity Tracking

No constitution violations or extra complexity introduced.

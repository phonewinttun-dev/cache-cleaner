# Implementation Plan: Expanded Cache Cleaner with Category File Review & Drive Space Overview

**Branch**: `002-expanded-cache-cleaner` | **Date**: 2026-12-25 | **Spec**: [spec.md](file:///d:/cache-cleaner/specs/002-expanded-cache-cleaner/spec.md)

**Input**: Feature specification from `/specs/002-expanded-cache-cleaner/spec.md`

## Summary

Expand `CacheCare` from a 2-target (Antigravity/Codex) cleaner into a 4-target Windows disk & developer cache cleaner (**Antigravity**, **Codex**, **System & Temp**, **Dev Caches**) with:
1. Previously missed Antigravity caches (`Partitions\*`, `Crashpad`, `GrShaderCache`, `ShaderCache`, agent `log`) plus two separate caution-flagged categories (`Agent worktrees`, `Webview IndexedDB`).
2. Read-only **Category File Review** (largest-first virtualized list + path filter) and tailored per-category pre-deletion safety warnings.
3. Fast reparse-point-safe scanning, empty subdirectory pruning, live progress reporting, and cancellation support for 100k+ file trees.
4. Safe Windows Shell Recycle Bin query/empty (`SHQueryRecycleBinW` / `SHEmptyRecycleBinW`) and a live **C: Drive Space** overview card.

## Technical Context

**Language/Version**: C# 13 / .NET 10 (`net10.0-windows10.0.26100.0` for `CodexCacheCare`, `net10.0` for `CacheScanner.Check`)

**Primary Dependencies**: `Microsoft.WindowsAppSDK` 2.1.3 (WinUI 3, self-contained x64), `Microsoft.Windows.SDK.BuildTools` 10.0.28000.1839, native Win32 `shell32.dll` P/Invoke (zero new NuGet packages)

**Storage**: Local Windows NTFS filesystem (direct metadata scan & file deletion + Shell Recycle Bin API; no database)

**Testing**: `CacheScanner.Check` console verification harness (`dotnet run --project CacheScanner.Check`) + manual WinUI 3 end-to-end verification

**Target Platform**: Windows 10 22H2+ / Windows 11 (x64, non-elevated standard user by default)

**Project Type**: Windows desktop application (`WinExe`) + linked pure-.NET scanner test harness

**Performance Goals**: Category file review opens in `< 2s` for 20k–135k files; cancel halts within `< 2s`; `C:` drive space card loads in `< 1s`; single-pass `EnumerateFileSystemInfos` eliminates redundant ancestor `GetFileAttributes` syscalls

**Constraints**: `CacheScanner.cs` MUST remain free of WinUI/XAML dependencies so `CacheScanner.Check` (`net10.0`) compiles directly against it; zero new third-party dependencies; keep existing simple file structure without unnecessary abstraction layers

**Scale/Scope**: Single-window WinUI 3 app handling 4 targets, 18 categories, and up to ~200,000 scanned files in memory

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- `.specify/memory/constitution.md` currently contains template placeholders with no ratified custom constraints.
- Project engineering standards enforced:
  - Simplicity-first: reuse existing `CacheScanner.cs` + `MainWindow.xaml(.cs)` architecture with no extra projects or unnecessary DI/MVVM boilerplate.
  - Security & safety-first: preserve physical-path reparse-point exclusion, TOCTOU pre-deletion verification, protected-data boundaries, explicit caution badges, and tailored pre-deletion warnings.
  - Testability: all new scanner, pruning, cancellation, symlink, and drive-space logic verified in `CacheScanner.Check/Program.cs`.
- **Gate Result**: PASS (pre-research and post-design).

## Project Structure

### Documentation (this feature)

```text
specs/002-expanded-cache-cleaner/
├── plan.md              # This file
├── research.md          # Phase 0 technical decisions
├── data-model.md        # Phase 1 entities, categories, and state transitions
├── quickstart.md        # Phase 1 build & verification guide
├── checklists/
│   └── requirements.md  # Spec quality checklist
└── tasks.md             # Phase 2 task breakdown (created by /speckit-tasks)
```

### Source Code (repository root)

```text
CodexCacheCare/
├── CacheScanner.cs          # Expanded enums, target scanners, fast reparse check, pruning, progress/cancel, Shell Recycle Bin, DriveSpaceInfo
├── MainWindow.xaml          # 4-tab SelectorBar, C: Drive Space overview card, progress/cancel bar, category rows with Inspect button & caution badges
├── MainWindow.xaml.cs       # Target routing, Category File Review dialog, tailored safety warnings, async progress/cancel lifecycle
└── CodexCacheCare.csproj    # Unchanged (no new packages)

CacheScanner.Check/
├── Program.cs               # Expanded automated verification fixtures (Antigravity partitions/worktrees/IndexedDB, System, Dev, symlink, TOCTOU, pruning, cancel, drive space)
└── CacheScanner.Check.csproj # Unchanged (links CacheScanner.cs)

README.md                    # Updated documentation for 4 targets, caution categories, file review, and C: Drive Space card
```

**Structure Decision**: Keep the existing 2-project layout (`CodexCacheCare` + `CacheScanner.Check`) and place all core scanning/deletion/Shell/drive logic in `CodexCacheCare/CacheScanner.cs` (linked into `CacheScanner.Check`) and UI logic in `CodexCacheCare/MainWindow.xaml(.cs)`. No new projects or external packages are required.

## Complexity Tracking

No constitution violations; no extra projects, layers, or dependencies introduced.

# Implementation Plan: In-App Update Checker & Safe Self-Updater

**Branch**: `003-auto-update-checker` | **Date**: 2026-12-25 | **Spec**: [spec.md](file:///d:/cache-cleaner/specs/003-auto-update-checker/spec.md)

**Input**: Feature specification from `/specs/003-auto-update-checker/spec.md`

## Summary

Add a lightweight, zero-dependency GitHub Releases update checker and SHA-256-verified self-updater to `CacheCare`:
1. A pure `net10.0` `UpdateChecker.cs` module (linked into `CacheScanner.Check` for offline unit testing) handling version normalization, GitHub `/releases/latest` parsing, HTTPS host allowlist enforcement, streaming download with progress, `SHA256SUMS.txt` verification, and silent Inno Setup launch.
2. A dismissible `UpdateBanner` (`InfoBar`) in `MainWindow.xaml(.cs)` that checks once in the background on launch, disables **Update now** during active scans/cleanups, and reports download/verification status cleanly.
3. Automated `SHA256SUMS.txt` generation and release attachment in `.github/workflows/release.yml`.

## Technical Context

**Language/Version**: C# 13 / .NET 10 (`net10.0-windows10.0.26100.0` for `CodexCacheCare`, `net10.0` for `CacheScanner.Check`)

**Primary Dependencies**: .NET 10 BCL (`System.Net.Http`, `System.Text.Json`, `System.Security.Cryptography`), existing `Microsoft.WindowsAppSDK` 2.1.3 (zero new NuGet packages)

**Storage**: Temporary file in `%TEMP%` during download (deleted immediately on verification failure)

**Testing**: `CacheScanner.Check` console verification harness (`dotnet run --project CacheScanner.Check`) + WinUI 3 Debug build verification

**Target Platform**: Windows 10 22H2+ / Windows 11 (x64, standard non-elevated user)

**Project Type**: Windows desktop application (`WinExe`) + linked pure-.NET test harness + GitHub Actions workflow

**Performance Goals**: 0 ms UI startup blocking; 10s metadata request timeout; streaming download with throttled UI progress

**Constraints**: `UpdateChecker.cs` MUST remain pure `net10.0` with zero WinUI/XAML dependencies so `CacheScanner.Check` compiles directly against it; zero new NuGet packages; strict HTTPS + host allowlist + mandatory SHA-256 verification before executing any downloaded binary

**Scale/Scope**: 1 new source file (`UpdateChecker.cs`), small additions to `MainWindow.xaml`, `MainWindow.xaml.cs`, `CacheScanner.Check`, `.github/workflows/release.yml`, and `README.md`

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- `.specify/memory/constitution.md` has no ratified custom overrides.
- Security-first & simplicity-first enforced: zero third-party packages, strict HTTPS/host allowlist, mandatory SHA-256 verification with immediate temp-file cleanup on failure, offline unit tests in `CacheScanner.Check`.
- **Gate Result**: PASS.

## Project Structure

### Documentation (this feature)

```text
specs/003-auto-update-checker/
├── plan.md              # This file
├── research.md          # Phase 0 technical decisions
├── data-model.md        # Phase 1 entities, validation rules, state transitions
├── quickstart.md        # Phase 1 verification guide
├── checklists/
│   └── requirements.md  # Spec quality checklist
└── tasks.md             # Phase 2 task breakdown (created by /speckit-tasks)
```

### Source Code (repository root)

```text
CodexCacheCare/
├── UpdateChecker.cs         # NEW: pure net10.0 GitHub release checker, URL allowlist, SHA-256 verifier, downloader
├── MainWindow.xaml          # Add dismissible UpdateBanner InfoBar with Update now / Release notes actions
└── MainWindow.xaml.cs       # Background launch check, download progress, busy guard, verified installer launch & exit

CacheScanner.Check/
├── CacheScanner.Check.csproj # Link ..\CodexCacheCare\UpdateChecker.cs
└── Program.cs                # Offline unit checks for version compare, JSON parsing, URL allowlist, SHA-256 verify

.github/workflows/
└── release.yml              # Generate and attach SHA256SUMS.txt to every GitHub Release

README.md                    # Document built-in update checker & SHA-256 verification
```

**Structure Decision**: Reuse the existing 2-project layout by adding a single focused `UpdateChecker.cs` file (linked into `CacheScanner.Check`) and minimal UI wiring in `MainWindow.xaml(.cs)` plus 1 step in `release.yml`.

## Complexity Tracking

No constitution violations; zero new projects or dependencies.

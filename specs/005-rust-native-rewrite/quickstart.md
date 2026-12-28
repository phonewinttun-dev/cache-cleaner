# Quickstart Validation Guide: CacheCare Native Rust Rewrite (v2.0.0)

**Feature**: `005-rust-native-rewrite`  
**References**: [spec.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/spec.md), [data-model.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/data-model.md), [parity-and-interfaces.md](file:///d:/cache-cleaner/specs/005-rust-native-rewrite/contracts/parity-and-interfaces.md)

## Prerequisites

- Windows 10 22H2 (build 19045) or Windows 11 x64
- Rust toolchain (`x86_64-pc-windows-msvc`, e.g. `%USERPROFILE%\.cargo\bin`)
- Inno Setup 6.3+ (`ISCC.exe`) for building `CacheCare-Setup-x64.exe`

## 1. Run Automated Offline Tests

Ensure all core safety, scanner, env-var, TOCTOU, long-path, ReadOnly, pruning, and updater tests pass offline without administrator privileges:

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo test --workspace -- --nocapture
cargo run -p cache_scanner_check
```

**Expected**: 100% of unit and integration tests pass with 0 network calls and 0 skipped security assertions.

## 2. Build Release Binary & Verify Footprint

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo build --release -p codex_cache_care
Get-Item target\release\CacheCare.exe | Select-Object Name, @{N='SizeMB';E={[math]::Round($_.Length/1MB,2)}}, @{N='Version';E={$_.VersionInfo.ProductVersion}}
```

**Expected**: Single self-contained `CacheCare.exe` (no `.dll` sidecars) with `ProductVersion = 2.0.0`, embedded `CodexCacheCare/Assets/CacheCare.ico`, `Common-Controls` v6, `PerMonitorV2` DPI awareness, and `longPathAware=true`.

## 3. Build Installer, Portable Zip & Checksums

```powershell
New-Item -ItemType Directory -Force -Path portable | Out-Null
Copy-Item target\release\CacheCare.exe portable\CacheCare.exe -Force
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" scripts\installer.iss
Compress-Archive -Path portable\CacheCare.exe -DestinationPath CacheCare-portable-x64.zip -Force
```

Verify the `<10 MB` installer gate:

```powershell
$size = (Get-Item portable\CacheCare-Setup-x64.exe).Length
if ($size -ge 10485760) { throw "Installer exceeds 10 MB budget: $size bytes" }
"Installer size: $([math]::Round($size / 1MB, 2)) MB"
```

## 4. End-to-End Manual UI Verification

1. Launch `portable\CacheCare.exe` on Windows x64 (and verify on a basic VM / Remote Desktop session if available):
   - Verify startup opens on **System & Temp** with tabs ordered: **System & Temp**, **Antigravity**, **Codex**, **Dev Caches**.
   - Verify **System drive space** card displays the detected OS drive's Used/Free/Total capacity.
   - Verify Recycle Bin label lists detected ready local fixed drives.
2. Run **Scan cache** on **System & Temp** and **Dev Caches**:
   - Verify live progress and **Cancel** responsiveness.
   - Open **View files** on a large category; confirm largest-first sort and responsive path filtering.
   - Open **Review cleanup**; confirm category-specific warnings and verify **Cancel** deletes 0 files.
3. Verify **Antigravity** / **Codex** running-process guard blocks cleanup when the app is running.
4. Confirm offline launch produces 0 error popups from the background update check.
5. Verify in-place upgrade over an existing v1.3.0 install cleans up legacy runtime files in `%LOCALAPPDATA%\Programs\CacheCare`.

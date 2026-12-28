# Internal Module & UI Contracts: 004-reorder-tabs-symlink-fix

## 1. `CacheEnvironment` Contract (`CodexCacheCare/CacheEnvironment.cs`, pure `net10.0`)

```csharp
internal sealed record DeviceEnvironment(
    string SystemDriveRoot,
    string SystemDriveLabel,
    string WindowsDir,
    string ProgramDataDir,
    string UserProfileDir,
    string RoamingAppDataDir,
    string LocalAppDataDir,
    string TempDir,
    IReadOnlyList<string> RecycleBinDrives);

internal sealed record CodexLocations(
    IReadOnlyList<string> Homes,
    IReadOnlyList<string> Profiles);

internal static class CacheEnvironment
{
    internal static DeviceEnvironment Discover();
    internal static string[] DiscoverFixedDrives(string? systemDriveRoot = null);
    internal static string FormatDriveList(IReadOnlyList<string> drives);

    internal static (CacheKind Kind, string Path)[] ResolveSystemRoots(DeviceEnvironment env);
    internal static (string AgyProfile, string GeminiAgyHome) ResolveAntigravityPaths(DeviceEnvironment env);
    internal static CodexLocations ResolveCodexPaths(DeviceEnvironment env, Func<string, string?>? getEnv = null);
    internal static (CacheKind Kind, string Path)[] ResolveDeveloperRoots(DeviceEnvironment env, Func<string, string?>? getEnv = null);
}
```

### Invariants
- `Discover()` never throws for inaccessible individual drives; unreadable drives are skipped safely, and `RecycleBinDrives` always falls back to `[SystemDriveRoot]` if none are returned.
- All `Resolve*` helpers are pure and deterministic given `(env, getEnv)`, allowing 100% offline verification in `CacheScanner.Check` across simulated single-drive, multi-drive, non-`C:` OS drive, and custom environment-variable setups.
- `GRADLE_USER_HOME` always resolves to `<GRADLE_USER_HOME>\caches`, never the bare `GRADLE_USER_HOME` root.
- Invalid, relative, empty, or bare-drive-root environment variable values are silently ignored without throwing.

## 2. `CacheScanner` Contract Updates (`CodexCacheCare/CacheScanner.cs`, pure `net10.0`)

- `ScanCodex(IEnumerable<string> codexHomes, string[] profiles, IProgress<OperationProgress>? progress = null, CancellationToken cancellationToken = default)` (keeping existing single-`string codexHome` overload forwarding cleanly for backwards compatibility with existing checks).
- `ScanSystem(IEnumerable<(CacheKind Kind, string Path)> roots, bool includeRecycleBin = true, IProgress<OperationProgress>? progress = null, CancellationToken cancellationToken = default, IReadOnlyList<string>? recycleBinDrives = null)`:
  - When `includeRecycleBin` is true, queries `recycleBinDrives ?? CacheEnvironment.DiscoverFixedDrives()`.
- `DeleteBatch(CacheTarget target, IReadOnlyList<CacheFile> files, bool emptyRecycleBin = false, IProgress<OperationProgress>? progress = null, CancellationToken cancellationToken = default, IReadOnlyList<string>? recycleBinDrives = null)`:
  - Calls `DeleteVerifiedFile(entry)` for every entry, which enforces `EnsurePhysicalPath(entry.Path)` + snapshot verification + post-verification `ReadOnly` attribute clearing before deletion.
  - Empties `recycleBinDrives ?? CacheEnvironment.DiscoverFixedDrives()` when `emptyRecycleBin` is true.
  - Prunes empty subdirectories bottom-up with `EnsurePhysicalPath(dir)` verification before each `Directory.Delete(dir, false)`.

## 3. UI Contract (`MainWindow.xaml` & `MainWindow.xaml.cs`)

- Startup tab order: `System & Temp` (selected) → `Antigravity` → `Codex` → `Dev Caches`.
- Startup discovery: `CacheEnvironment.Discover()` runs once in `MainWindow` initialization; `DriveSpaceTitle` displays `"{env.SystemDriveLabel} Drive space"` and reads `CacheScanner.GetDriveSpace(env.SystemDriveRoot)`.
- Recycle Bin category title/description/warning reflect `CacheEnvironment.FormatDriveList(env.RecycleBinDrives)` dynamically (e.g., `Recycle Bin (C:, D:)` or `Recycle Bin (C:)`).

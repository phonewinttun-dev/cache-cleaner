using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

namespace CodexCacheCare;

internal enum CacheTarget
{
    None = 0,
    Antigravity = 1,
    Codex = 2,
    System = 3,
    Developer = 4
}

internal enum CacheKind
{
    None = 0,
    Desktop = 1,
    Backups = 2,
    Models = 3,
    AntigravityDesktop = 4,
    AntigravityApp = 5,
    AntigravityAgent = 6,
    AntigravityWorktrees = 7,
    AntigravityIndexedDb = 8,
    SystemUserTemp = 9,
    SystemWindowsTemp = 10,
    SystemWindowsUpdate = 11,
    SystemCrashAndWer = 12,
    SystemRecycleBin = 13,
    DevNuGet = 14,
    DevNpm = 15,
    DevGradle = 16,
    DevMaven = 17,
    DevPip = 18
}

internal sealed record CacheFile(CacheKind Kind, string Path, string RootPath, long Bytes, DateTime Created, DateTime Modified);
internal sealed record RecycleBinStats(long ItemCount, long Bytes);
internal sealed record ScanResult(List<CacheFile> Files, List<string> Skipped, RecycleBinStats? RecycleBin = null);
internal sealed record OperationProgress(string Phase, int ProcessedItems, int TotalItems, long BytesProcessed);
internal sealed record CleanupOutcome(
    bool TargetRunning,
    bool Cancelled,
    int RemovedFiles,
    long RemovedBytes,
    int SkippedFiles,
    long SkippedBytes,
    int PrunedDirectories,
    bool RecycleBinEmptied);
internal sealed record DriveSpaceInfo(string DriveName, long TotalBytes, long FreeBytes, long UsedBytes, double UsedPercent);

internal static class CacheScanner
{
    private const long ProgressThrottleMs = 100;
    private const uint SherbNoConfirmation = 0x00000001;
    private const uint SherbNoProgressUi = 0x00000002;
    private const uint SherbNoSound = 0x00000004;
    private const int HResultUnexpected = unchecked((int)0x8000FFFF);

    private static readonly string[] DesktopFolders =
        ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache"];

    private static readonly string[] AntigravityExtraDesktopFolders =
        ["GrShaderCache", "ShaderCache"];

    private static readonly string[] AntigravityPartitionCacheFolders =
        ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache", "Shared Dictionary"];

    private static readonly string[] AntigravityAppFolders =
        ["CachedData", "CachedExtensionVSIXs", "logs", "Crashpad"];

    private static readonly string[] AntigravityAgentFolders =
        ["cache", "crashes", "browser_recordings", "log"];

    private sealed class ScanContext(ScanResult result, IProgress<OperationProgress>? progress, CancellationToken token)
    {
        public ScanResult Result { get; } = result;
        public CancellationToken Token { get; } = token;
        public long BytesFound;
        private long lastReportMs = Environment.TickCount64;

        public void Report(string phase, bool force = false)
        {
            if (progress is null) return;
            long now = Environment.TickCount64;
            if (!force && now - lastReportMs < ProgressThrottleMs) return;
            lastReportMs = now;
            progress.Report(new OperationProgress(phase, Result.Files.Count, 0, BytesFound));
        }
    }

    [StructLayout(LayoutKind.Sequential, Pack = 8)]
    private struct ShQueryRbInfo
    {
        public int CbSize;
        public long Size;
        public long NumItems;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern int SHQueryRecycleBinW(string? pszRootPath, ref ShQueryRbInfo pSHQueryRBInfo);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern int SHEmptyRecycleBinW(IntPtr hwnd, string? pszRootPath, uint dwFlags);

    internal static ScanResult Scan(string codexHome, params string[] profiles) =>
        ScanCodex(codexHome, profiles);

    internal static ScanResult ScanCodex(
        string codexHome,
        string[] profiles,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default) =>
        ScanCodex([codexHome], profiles, progress, cancellationToken);

    internal static ScanResult ScanCodex(
        IEnumerable<string> codexHomes,
        string[] profiles,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default)
    {
        var result = new ScanResult([], []);
        var ctx = new ScanContext(result, progress, cancellationToken);

        foreach (string profile in profiles.Distinct(StringComparer.OrdinalIgnoreCase))
        {
            ctx.Token.ThrowIfCancellationRequested();
            InspectRoot(ctx, profile, () =>
            {
                foreach (var entry in new DirectoryInfo(profile).EnumerateDirectories())
                {
                    ctx.Token.ThrowIfCancellationRequested();
                    if ((entry.Attributes & FileAttributes.ReparsePoint) != 0)
                    {
                        result.Skipped.Add(entry.FullName);
                        continue;
                    }

                    if (DesktopFolders.Contains(entry.Name, StringComparer.OrdinalIgnoreCase))
                        ScanFolder(ctx, entry.FullName, entry.FullName, CacheKind.Desktop);
                    else if (IsTimestampedBackup(entry.Name))
                        ScanFolder(ctx, entry.FullName, entry.FullName, CacheKind.Backups);
                }
            });
        }

        foreach (string home in codexHomes.Where(path => !string.IsNullOrWhiteSpace(path)).Distinct(StringComparer.OrdinalIgnoreCase))
        {
            ctx.Token.ThrowIfCancellationRequested();
            string modelPath = Path.Combine(home, "models_cache.json");
            AddSingleFile(ctx, modelPath, home, CacheKind.Models);
        }

        ctx.Report("Scan complete", force: true);
        return result;
    }

    internal static ScanResult ScanAntigravity(
        string agyProfile,
        string geminiAgyHome,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default)
    {
        var result = new ScanResult([], []);
        var ctx = new ScanContext(result, progress, cancellationToken);

        InspectRoot(ctx, agyProfile, () =>
        {
            foreach (var entry in new DirectoryInfo(agyProfile).EnumerateDirectories())
            {
                ctx.Token.ThrowIfCancellationRequested();
                if ((entry.Attributes & FileAttributes.ReparsePoint) != 0)
                {
                    result.Skipped.Add(entry.FullName);
                    continue;
                }

                if (DesktopFolders.Contains(entry.Name, StringComparer.OrdinalIgnoreCase) ||
                    AntigravityExtraDesktopFolders.Contains(entry.Name, StringComparer.OrdinalIgnoreCase) ||
                    IsTimestampedBackup(entry.Name))
                {
                    ScanFolder(ctx, entry.FullName, entry.FullName, CacheKind.AntigravityDesktop);
                }
                else if (AntigravityAppFolders.Contains(entry.Name, StringComparer.OrdinalIgnoreCase))
                {
                    ScanFolder(ctx, entry.FullName, entry.FullName, CacheKind.AntigravityApp);
                }
                else if (entry.Name.Equals("Partitions", StringComparison.OrdinalIgnoreCase))
                {
                    ScanAntigravityPartitions(ctx, entry.FullName);
                }
            }
        });

        InspectRoot(ctx, geminiAgyHome, () =>
        {
            foreach (var entry in new DirectoryInfo(geminiAgyHome).EnumerateDirectories())
            {
                ctx.Token.ThrowIfCancellationRequested();
                if ((entry.Attributes & FileAttributes.ReparsePoint) != 0)
                {
                    result.Skipped.Add(entry.FullName);
                    continue;
                }

                if (AntigravityAgentFolders.Contains(entry.Name, StringComparer.OrdinalIgnoreCase))
                    ScanFolder(ctx, entry.FullName, entry.FullName, CacheKind.AntigravityAgent);
                else if (entry.Name.Equals("worktrees", StringComparison.OrdinalIgnoreCase))
                    ScanFolder(ctx, entry.FullName, entry.FullName, CacheKind.AntigravityWorktrees);
            }
        });

        ctx.Report("Scan complete", force: true);
        return result;
    }

    private static void ScanAntigravityPartitions(ScanContext ctx, string partitionsDir)
    {
        foreach (var partition in new DirectoryInfo(partitionsDir).EnumerateDirectories())
        {
            ctx.Token.ThrowIfCancellationRequested();
            if ((partition.Attributes & FileAttributes.ReparsePoint) != 0)
            {
                ctx.Result.Skipped.Add(partition.FullName);
                continue;
            }

            InspectRoot(ctx, partition.FullName, () =>
            {
                foreach (var sub in partition.EnumerateDirectories())
                {
                    ctx.Token.ThrowIfCancellationRequested();
                    if ((sub.Attributes & FileAttributes.ReparsePoint) != 0)
                    {
                        ctx.Result.Skipped.Add(sub.FullName);
                        continue;
                    }

                    if (AntigravityPartitionCacheFolders.Contains(sub.Name, StringComparer.OrdinalIgnoreCase))
                        ScanFolder(ctx, sub.FullName, sub.FullName, CacheKind.AntigravityDesktop);
                    else if (sub.Name.Equals("IndexedDB", StringComparison.OrdinalIgnoreCase))
                        ScanFolder(ctx, sub.FullName, sub.FullName, CacheKind.AntigravityIndexedDb);
                }
            });
        }
    }

    internal static ScanResult ScanSystem(
        IEnumerable<(CacheKind Kind, string Path)> roots,
        bool includeRecycleBin = true,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default,
        IReadOnlyList<string>? recycleBinDrives = null)
    {
        var result = new ScanResult([], []);
        var ctx = new ScanContext(result, progress, cancellationToken);

        foreach (var (kind, path) in roots)
        {
            ctx.Token.ThrowIfCancellationRequested();
            InspectRoot(ctx, path, () => ScanFolder(ctx, path, path, kind));
        }

        RecycleBinStats? recycleBin = null;
        if (includeRecycleBin)
        {
            ctx.Token.ThrowIfCancellationRequested();
            recycleBin = QueryRecycleBin(recycleBinDrives ?? CacheEnvironment.DiscoverFixedDrives());
        }

        ctx.Report("Scan complete", force: true);
        return result with { RecycleBin = recycleBin };
    }

    internal static ScanResult ScanDeveloper(
        IEnumerable<(CacheKind Kind, string Path)> roots,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default)
    {
        var result = new ScanResult([], []);
        var ctx = new ScanContext(result, progress, cancellationToken);

        foreach (var (kind, path) in roots)
        {
            ctx.Token.ThrowIfCancellationRequested();
            InspectRoot(ctx, path, () => ScanFolder(ctx, path, path, kind));
        }

        ctx.Report("Scan complete", force: true);
        return result;
    }

    private static bool IsTimestampedBackup(string name) =>
        DesktopFolders.Any(cache => Regex.IsMatch(name,
            "^" + Regex.Escape(cache) + @"\.old-[0-9]{8}-[0-9]{6}-[0-9]{3}$",
            RegexOptions.IgnoreCase | RegexOptions.CultureInvariant));

    private static void ScanFolder(ScanContext ctx, string path, string rootPath, CacheKind kind)
    {
        var stack = new Stack<string>();
        stack.Push(path);

        while (stack.Count > 0)
        {
            ctx.Token.ThrowIfCancellationRequested();
            string current = stack.Pop();
            try
            {
                foreach (var entry in new DirectoryInfo(current).EnumerateFileSystemInfos())
                {
                    ctx.Token.ThrowIfCancellationRequested();
                    FileAttributes attrs;
                    try { attrs = entry.Attributes; }
                    catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or FileNotFoundException or DirectoryNotFoundException)
                    {
                        ctx.Result.Skipped.Add(entry.FullName);
                        continue;
                    }

                    if ((attrs & FileAttributes.ReparsePoint) != 0)
                    {
                        ctx.Result.Skipped.Add(entry.FullName);
                        continue;
                    }

                    if ((attrs & FileAttributes.Directory) != 0)
                    {
                        stack.Push(entry.FullName);
                    }
                    else if (entry is FileInfo file)
                    {
                        try
                        {
                            long len = file.Length;
                            ctx.Result.Files.Add(new CacheFile(kind, file.FullName, rootPath, len, file.CreationTimeUtc, file.LastWriteTimeUtc));
                            ctx.BytesFound += len;
                            ctx.Report("Scanning");
                        }
                        catch (Exception ex) when (ex is FileNotFoundException or DirectoryNotFoundException) { }
                        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                        {
                            ctx.Result.Skipped.Add(file.FullName);
                        }
                    }
                }
            }
            catch (Exception ex) when (ex is FileNotFoundException or DirectoryNotFoundException) { }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                ctx.Result.Skipped.Add(current);
            }
        }
    }

    private static void AddSingleFile(ScanContext ctx, string path, string rootPath, CacheKind kind) => InspectRoot(ctx, path, () =>
    {
        var file = new FileInfo(path);
        if ((file.Attributes & FileAttributes.Directory) == 0)
        {
            long len = file.Length;
            ctx.Result.Files.Add(new CacheFile(kind, path, rootPath, len, file.CreationTimeUtc, file.LastWriteTimeUtc));
            ctx.BytesFound += len;
        }
    });

    private static void InspectRoot(ScanContext ctx, string path, Action action)
    {
        try
        {
            if (!Directory.Exists(path) && !File.Exists(path))
                return;
            EnsurePhysicalPath(path);
            action();
        }
        catch (OperationCanceledException) { throw; }
        catch (Exception ex) when (ex is FileNotFoundException or DirectoryNotFoundException) { }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            ctx.Result.Skipped.Add(path);
        }
    }

    internal static void Delete(CacheFile entry) => DeleteVerifiedFile(entry);

    private static void DeleteVerifiedFile(CacheFile entry)
    {
        EnsurePhysicalPath(entry.Path);
        var file = new FileInfo(entry.Path);
        if (!file.Exists)
            throw new FileNotFoundException("The file no longer exists.", entry.Path);
        FileAttributes attrs = file.Attributes;
        if ((attrs & FileAttributes.ReparsePoint) != 0)
            throw new IOException("Linked paths are excluded.");
        if (file.Length != entry.Bytes || file.CreationTimeUtc != entry.Created ||
            file.LastWriteTimeUtc != entry.Modified)
            throw new IOException("The file changed after scanning.");
        if ((attrs & FileAttributes.ReadOnly) != 0)
            file.Attributes = attrs & ~FileAttributes.ReadOnly;
        file.Delete();
    }

    internal static CleanupOutcome DeleteBatch(
        CacheTarget target,
        IReadOnlyList<CacheFile> files,
        bool emptyRecycleBin = false,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default,
        IReadOnlyList<string>? recycleBinDrives = null)
    {
        if (target is CacheTarget.Antigravity or CacheTarget.Codex && IsTargetRunning(target))
            return new CleanupOutcome(true, false, 0, 0, 0, 0, 0, false);

        int removedFiles = 0;
        long removedBytes = 0;
        int skippedFiles = 0;
        long skippedBytes = 0;
        int prunedDirs = 0;
        bool cancelled = false;
        bool recycleBinEmptied = false;
        long lastReportMs = Environment.TickCount64;

        var dirsToPrune = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

        for (int i = 0; i < files.Count; i++)
        {
            if (cancellationToken.IsCancellationRequested)
            {
                cancelled = true;
                break;
            }

            var entry = files[i];
            try
            {
                DeleteVerifiedFile(entry);
                removedFiles++;
                removedBytes += entry.Bytes;
                string? parent = Path.GetDirectoryName(entry.Path);
                if (!string.IsNullOrEmpty(parent))
                    dirsToPrune.TryAdd(parent, entry.RootPath);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or FileNotFoundException or DirectoryNotFoundException or PathTooLongException)
            {
                skippedFiles++;
                skippedBytes += entry.Bytes;
            }

            if (progress is not null)
            {
                long now = Environment.TickCount64;
                if (now - lastReportMs >= ProgressThrottleMs)
                {
                    lastReportMs = now;
                    progress.Report(new OperationProgress("Deleting", i + 1, files.Count, removedBytes));
                }
            }
        }

        if (!cancelled && emptyRecycleBin)
        {
            progress?.Report(new OperationProgress("Emptying Recycle Bin", files.Count, files.Count, removedBytes));
            recycleBinEmptied = EmptyRecycleBin(recycleBinDrives ?? CacheEnvironment.DiscoverFixedDrives());
        }

        if (!cancelled && dirsToPrune.Count > 0)
        {
            progress?.Report(new OperationProgress("Pruning empty folders", files.Count, files.Count, removedBytes));
            prunedDirs = PruneEmptyDirectories(dirsToPrune, cancellationToken);
            if (cancellationToken.IsCancellationRequested)
                cancelled = true;
        }

        progress?.Report(new OperationProgress(cancelled ? "Cancelled" : "Cleanup complete", removedFiles + skippedFiles, files.Count, removedBytes));
        return new CleanupOutcome(false, cancelled, removedFiles, removedBytes, skippedFiles, skippedBytes, prunedDirs, recycleBinEmptied);
    }

    private static int PruneEmptyDirectories(Dictionary<string, string> seedDirs, CancellationToken cancellationToken)
    {
        var allCandidates = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

        foreach (var (startDir, rootPath) in seedDirs)
        {
            string normalizedRoot = Path.GetFullPath(rootPath).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
            string? current = Path.GetFullPath(startDir).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

            while (!string.IsNullOrEmpty(current) &&
                   current.Length > normalizedRoot.Length &&
                   current.StartsWith(normalizedRoot + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase))
            {
                if (!allCandidates.TryAdd(current, normalizedRoot))
                    break;
                string? parent = Path.GetDirectoryName(current);
                current = string.IsNullOrEmpty(parent) ? null : parent.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
            }
        }

        int pruned = 0;
        foreach (string dir in allCandidates.Keys.OrderByDescending(static dirPath => dirPath.Length))
        {
            if (cancellationToken.IsCancellationRequested)
                break;
            try
            {
                if (!Directory.Exists(dir)) continue;
                EnsurePhysicalPath(dir);
                FileAttributes attrs = File.GetAttributes(dir);
                if ((attrs & FileAttributes.ReparsePoint) != 0) continue;
                if ((attrs & FileAttributes.ReadOnly) != 0)
                    File.SetAttributes(dir, attrs & ~FileAttributes.ReadOnly);
                Directory.Delete(dir, recursive: false);
                pruned++;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or DirectoryNotFoundException or PathTooLongException) { }
        }

        return pruned;
    }

    internal static RecycleBinStats QueryRecycleBin(IReadOnlyList<string> drives)
    {
        if (!OperatingSystem.IsWindows())
            return new RecycleBinStats(0, 0);

        long totalItems = 0;
        long totalBytes = 0;
        foreach (string drive in drives)
        {
            if (!Directory.Exists(drive))
                continue;
            var info = new ShQueryRbInfo { CbSize = Marshal.SizeOf<ShQueryRbInfo>() };
            int hr = SHQueryRecycleBinW(drive, ref info);
            if (hr == 0)
            {
                totalItems += info.NumItems;
                totalBytes += info.Size;
            }
        }
        return new RecycleBinStats(totalItems, totalBytes);
    }

    internal static bool EmptyRecycleBin(IReadOnlyList<string> drives)
    {
        if (!OperatingSystem.IsWindows())
            return false;

        bool anyOk = false;
        uint flags = SherbNoConfirmation | SherbNoProgressUi | SherbNoSound;
        foreach (string drive in drives)
        {
            if (!Directory.Exists(drive))
                continue;
            int hr = SHEmptyRecycleBinW(IntPtr.Zero, drive, flags);
            if (hr == 0 || hr == HResultUnexpected)
                anyOk = true;
        }
        return anyOk;
    }

    internal static DriveSpaceInfo GetDriveSpace(string driveName = "C")
    {
        var drive = new DriveInfo(driveName);
        long total = drive.TotalSize;
        long free = drive.AvailableFreeSpace;
        long used = Math.Max(0, total - free);
        double percent = total > 0 ? used * 100.0 / total : 0;
        return new DriveSpaceInfo(drive.Name, total, free, used, percent);
    }

    internal static bool IsTargetRunning(CacheTarget target)
    {
        foreach (Process process in Process.GetProcesses())
        {
            using (process)
            {
                string name;
                try { name = process.ProcessName; }
                catch (Exception ex) when (ex is InvalidOperationException or Win32Exception) { continue; }

                bool matches = target switch
                {
                    CacheTarget.Antigravity =>
                        name.Equals("Antigravity", StringComparison.OrdinalIgnoreCase) ||
                        name.Equals("language_server", StringComparison.OrdinalIgnoreCase),
                    CacheTarget.Codex =>
                        name.Equals("codex", StringComparison.OrdinalIgnoreCase) ||
                        name.Equals("codex-app-server", StringComparison.OrdinalIgnoreCase) ||
                        name.Equals("codex-cli", StringComparison.OrdinalIgnoreCase),
                    _ => false
                };
                if (matches)
                    return true;
            }
        }
        return false;
    }

    private static void EnsurePhysicalPath(string path)
    {
        string fullPath = Path.GetFullPath(path);
        var ancestors = new Stack<string>();
        for (string? part = fullPath; part is not null; part = Path.GetDirectoryName(part))
            ancestors.Push(part);

        foreach (string part in ancestors)
            if ((File.GetAttributes(part) & FileAttributes.ReparsePoint) != 0)
                throw new IOException("Linked paths are excluded.");
    }
}

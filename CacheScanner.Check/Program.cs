using CodexCacheCare;

string root = Directory.CreateTempSubdirectory("CacheCareCheck-").FullName;
try
{
    // 1. Codex scanner checks
    string active = Put("profile/Cache/Cache_Data/entry");
    string backup = Put("profile/GPUCache.old-20261106-144620-984/entry");
    string model = Put("home/models_cache.json");
    string session = Put("home/sessions/chat.jsonl");
    string settings = Put("profile/Local Storage/entry");
    string unknown = Put("profile/GPUCache.old-unknown/entry");
    string profile = Path.Combine(root, "profile");
    string home = Path.Combine(root, "home");

    var scan = CacheScanner.Scan(home, profile);
    Assert(scan.Files.Count == 3 && scan.Skipped.Count == 0, "Only known Codex caches are scanned.");
    Assert(scan.Files.Single(file => file.Kind == CacheKind.Models).Path == model, "Model cache found.");
    Assert(scan.Files.Single(file => file.Kind == CacheKind.Backups).Path == backup, "Timestamped backup found.");

    File.AppendAllText(active, "changed");
    try
    {
        CacheScanner.Delete(scan.Files.Single(file => file.Kind == CacheKind.Desktop));
        throw new InvalidOperationException("Changed cache was deleted.");
    }
    catch (IOException) { }

    CacheScanner.Delete(scan.Files.Single(file => file.Kind == CacheKind.Backups));
    Assert(!File.Exists(backup), "Selected Codex backup was deleted.");
    Assert(new[] { model, active, session, settings, unknown }.All(File.Exists), "Other Codex files were preserved.");

    // 2. Antigravity expanded scanner checks (T011)
    string agyDesktop = Put("agy-profile/Cache/Cache_Data/entry");
    string agyDesktopBackup = Put("agy-profile/GPUCache.old-20261106-144620-984/entry");
    string agyGrShader = Put("agy-profile/GrShaderCache/shader.bin");
    string agyShader = Put("agy-profile/ShaderCache/shader2.bin");
    string agyPartCache = Put("agy-profile/Partitions/hub-1/Cache/item.bin");
    string agyPartCode = Put("agy-profile/Partitions/hub-1/Code Cache/js.bin");
    string agyPartGpu = Put("agy-profile/Partitions/hub-1/GPUCache/gpu.bin");
    string agyPartDawnWeb = Put("agy-profile/Partitions/hub-1/DawnWebGPUCache/d1.bin");
    string agyPartDawnGraph = Put("agy-profile/Partitions/hub-1/DawnGraphiteCache/d2.bin");
    string agyPartDict = Put("agy-profile/Partitions/hub-1/Shared Dictionary/dict.bin");
    string agyIndexedDb = Put("agy-profile/Partitions/hub-1/IndexedDB/db.sqlite");

    string agyCachedData = Put("agy-profile/CachedData/v8.bin");
    string agyVsix = Put("agy-profile/CachedExtensionVSIXs/ext.vsix");
    string agyLogs = Put("agy-profile/logs/main.log");
    string agyCrashpad = Put("agy-profile/Crashpad/report.dmp");

    string agyAgentCache = Put("agy-home/cache/item.bin");
    string agyCrashes = Put("agy-home/crashes/dump.dmp");
    string agyRecordings = Put("agy-home/browser_recordings/rec.bin");
    string agyAgentLog = Put("agy-home/log/agent.log");
    string agyWorktree = Put("agy-home/worktrees/demo-repo/file.cs");

    string[] agyProtected =
    [
        Put("agy-profile/User/settings.json"),
        Put("agy-profile/Local Storage/entry"),
        Put("agy-profile/Session Storage/entry"),
        Put("agy-profile/Network/Cookies"),
        Put("agy-profile/Partitions/hub-1/Local Storage/ls.bin"),
        Put("agy-profile/Partitions/hub-1/Session Storage/ss.bin"),
        Put("agy-profile/Partitions/hub-1/Cookies/cookie.bin"),
        Put("agy-profile/Partitions/hub-1/Service Worker/sw.bin"),
        Put("agy-home/conversations/conv.pb"),
        Put("agy-home/brain/plan.md"),
        Put("agy-home/knowledge/item.md"),
        Put("agy-home/plugin_data/data.bin"),
        Put("agy-home/mcp_config.json")
    ];

    string agyProfile = Path.Combine(root, "agy-profile");
    string agyHome = Path.Combine(root, "agy-home");

    // Add a directory junction/symlink inside Antigravity Cache pointing outside to protected data
    string linkTargetDir = PutDir("external-target");
    Put("external-target/secret.txt");
    string junctionPath = Path.Combine(agyProfile, "Cache", "linked-dir");
    bool junctionCreated = TryCreateJunction(junctionPath, linkTargetDir);

    var agyScan = CacheScanner.ScanAntigravity(agyProfile, agyHome);
    Assert(agyScan.Files.Count(f => f.Kind == CacheKind.AntigravityDesktop) == 10, "All 10 Antigravity desktop/webview/shader caches found.");
    Assert(agyScan.Files.Count(f => f.Kind == CacheKind.AntigravityApp) == 4, "All 4 Antigravity app/extension/crashpad caches found.");
    Assert(agyScan.Files.Count(f => f.Kind == CacheKind.AntigravityAgent) == 4, "All 4 Antigravity agent caches/logs found.");
    Assert(agyScan.Files.Count(f => f.Kind == CacheKind.AntigravityWorktrees) == 1 && agyScan.Files.Single(f => f.Kind == CacheKind.AntigravityWorktrees).Path == agyWorktree, "Worktree file categorized separately.");
    Assert(agyScan.Files.Count(f => f.Kind == CacheKind.AntigravityIndexedDb) == 1 && agyScan.Files.Single(f => f.Kind == CacheKind.AntigravityIndexedDb).Path == agyIndexedDb, "IndexedDB categorized separately.");
    Assert(!agyScan.Files.Any(f => agyProtected.Contains(f.Path, StringComparer.OrdinalIgnoreCase)), "Protected Antigravity files excluded.");
    if (junctionCreated)
    {
        Assert(agyScan.Skipped.Contains(junctionPath, StringComparer.OrdinalIgnoreCase), "Junction/reparse point was skipped during scan.");
        Assert(!agyScan.Files.Any(f => f.Path.Contains("external-target", StringComparison.OrdinalIgnoreCase) || f.Path.Contains("linked-dir", StringComparison.OrdinalIgnoreCase)), "Files behind junction were never scanned.");
    }

    File.AppendAllText(agyDesktop, "changed");
    try
    {
        CacheScanner.Delete(agyScan.Files.Single(f => f.Path == agyDesktop));
        throw new InvalidOperationException("Changed Antigravity cache was deleted.");
    }
    catch (IOException) { }

    CacheScanner.Delete(agyScan.Files.Single(f => f.Path == agyLogs));
    Assert(!File.Exists(agyLogs), "Selected Antigravity cache was deleted.");
    Assert(new[]
        {
            agyDesktop, agyDesktopBackup, agyGrShader, agyShader,
            agyPartCache, agyPartCode, agyPartGpu, agyPartDawnWeb, agyPartDawnGraph, agyPartDict,
            agyIndexedDb, agyCachedData, agyVsix, agyCrashpad,
            agyAgentCache, agyCrashes, agyRecordings, agyAgentLog, agyWorktree
        }.Concat(agyProtected).All(File.Exists),
        "All other Antigravity and protected files were preserved.");

    // 3. System & Temp + locked-file skip + bottom-up empty subdir pruning (T014)
    string sysTempRoot = PutDir("sys-temp");
    string tempNested = Put("sys-temp/a/b/c/file1.tmp");
    string tempLocked = Put("sys-temp/locked-dir/locked.tmp");
    string sysMissing = Path.Combine(root, "does-not-exist-sys");
    string sysCrash = Put("sys-crash/app.dmp");

    var sysScan = CacheScanner.ScanSystem(
    [
        (CacheKind.SystemUserTemp, sysTempRoot),
        (CacheKind.SystemWindowsTemp, sysMissing),
        (CacheKind.SystemCrashAndWer, Path.Combine(root, "sys-crash"))
    ], includeRecycleBin: false);
    Assert(sysScan.Files.Count == 3 && sysScan.Skipped.Count == 0, "System scan finds expected files and ignores missing folders.");

    using (var lockStream = new FileStream(tempLocked, FileMode.Open, FileAccess.Read, FileShare.None))
    {
        var outcome = CacheScanner.DeleteBatch(CacheTarget.System, sysScan.Files, emptyRecycleBin: false);
        Assert(!outcome.TargetRunning && !outcome.Cancelled, "System cleanup is not blocked by target process check.");
        Assert(outcome.RemovedFiles == 2 && outcome.SkippedFiles == 1, $"Expected 2 removed and 1 skipped, got {outcome.RemovedFiles} removed / {outcome.SkippedFiles} skipped.");
        Assert(outcome.PrunedDirectories >= 3, $"Expected empty subdirectories pruned (>=3), got {outcome.PrunedDirectories}.");
    }
    Assert(!File.Exists(tempNested) && !File.Exists(sysCrash), "Unlocked system temp and crash files removed.");
    Assert(File.Exists(tempLocked), "Locked file was preserved.");
    Assert(Directory.Exists(sysTempRoot), "Scan root directory itself was preserved.");
    Assert(!Directory.Exists(Path.Combine(sysTempRoot, "a")), "Empty nested directories were pruned bottom-up.");
    Assert(Directory.Exists(Path.Combine(sysTempRoot, "locked-dir")), "Directory containing locked file was preserved.");

    // 4. Dev Caches + cancellation check (T017)
    string nugetFile = Put("dev-nuget/pkg/1.0.0/pkg.nupkg");
    string npmFile = Put("dev-npm/content-v2/item");
    string gradleFile = Put("dev-gradle/modules-2/a.jar");
    string mavenFile = Put("dev-maven/org/demo/demo.jar");
    string pipFile = Put("dev-pip/http/wheel.whl");
    var devRoots = new[]
    {
        (CacheKind.DevNuGet, Path.Combine(root, "dev-nuget")),
        (CacheKind.DevNpm, Path.Combine(root, "dev-npm")),
        (CacheKind.DevGradle, Path.Combine(root, "dev-gradle")),
        (CacheKind.DevMaven, Path.Combine(root, "dev-maven")),
        (CacheKind.DevPip, Path.Combine(root, "dev-pip"))
    };
    var devScan = CacheScanner.ScanDeveloper(devRoots);
    Assert(devScan.Files.Count == 5, "All 5 dev cache categories discovered.");
    Assert(new[] { nugetFile, npmFile, gradleFile, mavenFile, pipFile }.All(p => devScan.Files.Any(f => f.Path == p)), "All dev cache files present.");

    using (var preCancelled = new CancellationTokenSource())
    {
        preCancelled.Cancel();
        bool threw = false;
        try { CacheScanner.ScanDeveloper(devRoots, cancellationToken: preCancelled.Token); }
        catch (OperationCanceledException) { threw = true; }
        Assert(threw, "Pre-cancelled scan throws OperationCanceledException.");

        var cancelOutcome = CacheScanner.DeleteBatch(CacheTarget.Developer, devScan.Files, cancellationToken: preCancelled.Token);
        Assert(cancelOutcome.Cancelled && cancelOutcome.RemovedFiles == 0, "Pre-cancelled delete stops with 0 files removed.");
    }
    Assert(File.Exists(nugetFile), "Cancelled delete preserves files.");

    // 5. Drive space info sanity check (T020)
    var cDrive = CacheScanner.GetDriveSpace("C");
    Assert(cDrive.TotalBytes > 0 && cDrive.FreeBytes >= 0 && cDrive.UsedBytes >= 0 && cDrive.UsedPercent >= 0 && cDrive.UsedPercent <= 100,
        "GetDriveSpace(\"C\") returns valid storage metrics.");

    Console.WriteLine($"Cache scanner checks passed. (junctionTest={junctionCreated}, C: {cDrive.FreeBytes / (1024.0 * 1024 * 1024):N1} GB free)");
}
finally
{
    // Remove junction first if present so recursive delete never touches external-target unexpectedly
    string junctionPath = Path.Combine(root, "agy-profile", "Cache", "linked-dir");
    if (Directory.Exists(junctionPath))
    {
        try { Directory.Delete(junctionPath, recursive: false); } catch { }
    }
    Directory.Delete(root, recursive: true);
}

string Put(string relative)
{
    string path = Path.Combine(root, relative.Replace('/', Path.DirectorySeparatorChar));
    Directory.CreateDirectory(Path.GetDirectoryName(path)!);
    File.WriteAllText(path, "fixture");
    return path;
}

string PutDir(string relative)
{
    string path = Path.Combine(root, relative.Replace('/', Path.DirectorySeparatorChar));
    Directory.CreateDirectory(path);
    return path;
}

static bool TryCreateJunction(string linkPath, string targetPath)
{
    try
    {
        Directory.CreateSymbolicLink(linkPath, targetPath);
        return true;
    }
    catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or PlatformNotSupportedException)
    {
        return false;
    }
}

static void Assert(bool condition, string message)
{
    if (!condition)
        throw new InvalidOperationException(message);
}

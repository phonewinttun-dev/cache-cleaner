using CodexCacheCare;

string root = Directory.CreateTempSubdirectory("CacheCareCheck-").FullName;
try
{
    string active = Put("profile/Cache/Cache_Data/entry");
    string backup = Put("profile/GPUCache.old-20261106-144620-984/entry");
    string model = Put("home/models_cache.json");
    string session = Put("home/sessions/chat.jsonl");
    string settings = Put("profile/Local Storage/entry");
    string unknown = Put("profile/GPUCache.old-unknown/entry");
    string profile = Path.Combine(root, "profile");
    string home = Path.Combine(root, "home");

    var scan = CacheScanner.Scan(home, profile);
    Assert(scan.Files.Count == 3 && scan.Skipped.Count == 0, "Only known caches are scanned.");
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
    Assert(!File.Exists(backup), "Selected backup was deleted.");
    Assert(new[] { model, active, session, settings, unknown }.All(File.Exists), "Other files were preserved.");

    // Antigravity scanner checks
    string agyDesktop = Put("agy-profile/Cache/Cache_Data/entry");
    string agyDesktopBackup = Put("agy-profile/GPUCache.old-20261106-144620-984/entry");
    string agyCachedData = Put("agy-profile/CachedData/v8.bin");
    string agyVsix = Put("agy-profile/CachedExtensionVSIXs/ext.vsix");
    string agyLogs = Put("agy-profile/logs/main.log");
    string agyAgentCache = Put("agy-home/cache/item.bin");
    string agyCrashes = Put("agy-home/crashes/dump.dmp");
    string agyRecordings = Put("agy-home/browser_recordings/rec.bin");

    string[] agyProtected =
    [
        Put("agy-profile/User/settings.json"),
        Put("agy-profile/Local Storage/entry"),
        Put("agy-home/conversations/conv.pb"),
        Put("agy-home/brain/plan.md"),
        Put("agy-home/knowledge/item.md"),
        Put("agy-home/mcp_config.json")
    ];

    string agyProfile = Path.Combine(root, "agy-profile");
    string agyHome = Path.Combine(root, "agy-home");

    var agyScan = CacheScanner.ScanAntigravity(agyProfile, agyHome);
    Assert(agyScan.Files.Count == 8 && agyScan.Skipped.Count == 0, "Only known Antigravity caches are scanned.");
    Assert(agyScan.Files.Count(file => file.Kind == CacheKind.AntigravityDesktop) == 2, "Antigravity desktop caches found.");
    Assert(agyScan.Files.Count(file => file.Kind == CacheKind.AntigravityApp) == 3, "Antigravity app caches found.");
    Assert(agyScan.Files.Count(file => file.Kind == CacheKind.AntigravityAgent) == 3, "Antigravity agent caches found.");

    File.AppendAllText(agyDesktop, "changed");
    try
    {
        CacheScanner.Delete(agyScan.Files.Single(file => file.Path == agyDesktop));
        throw new InvalidOperationException("Changed Antigravity cache was deleted.");
    }
    catch (IOException) { }

    CacheScanner.Delete(agyScan.Files.Single(file => file.Path == agyLogs));
    Assert(!File.Exists(agyLogs), "Selected Antigravity cache was deleted.");
    Assert(new[] { agyDesktop, agyDesktopBackup, agyCachedData, agyVsix, agyAgentCache, agyCrashes, agyRecordings }
        .Concat(agyProtected).All(File.Exists), "All other Antigravity and protected files were preserved.");

    Console.WriteLine("Cache scanner checks passed.");
}
finally { Directory.Delete(root, recursive: true); }

string Put(string relative)
{
    string path = Path.Combine(root, relative.Replace('/', Path.DirectorySeparatorChar));
    Directory.CreateDirectory(Path.GetDirectoryName(path)!);
    File.WriteAllText(path, "fixture");
    return path;
}

static void Assert(bool condition, string message)
{
    if (!condition)
        throw new InvalidOperationException(message);
}

using System.Diagnostics;
using CodexCacheCare;

string root = Directory.CreateTempSubdirectory("CacheCareCheck-").FullName;
var createdJunctions = new List<string>();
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
    if (junctionCreated) createdJunctions.Add(junctionPath);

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
    var liveEnv = CacheEnvironment.Discover();
    var sysDrive = CacheScanner.GetDriveSpace(liveEnv.SystemDriveRoot);
    Assert(sysDrive.TotalBytes > 0 && sysDrive.FreeBytes >= 0 && sysDrive.UsedBytes >= 0 && sysDrive.UsedPercent >= 0 && sysDrive.UsedPercent <= 100,
        $"GetDriveSpace(\"{liveEnv.SystemDriveRoot}\") returns valid storage metrics.");

    // 6. UpdateChecker offline checks (003-auto-update-checker T005 & T008)
    Assert(UpdateChecker.TryParseVersion("v1.1.1", out var v111) && v111 == new Version(1, 1, 1, 0), "Parses v1.1.1 tag.");
    Assert(UpdateChecker.TryParseVersion("1.2.0", out var v120) && v120 > v111, "Compares 1.2.0 > v1.1.1.");
    Assert(UpdateChecker.TryParseVersion("1.1.1.0", out var v1110) && v1110 == v111, "Normalizes 3-part and 4-part versions.");
    Assert(UpdateChecker.TryParseVersion("v2.0.0-beta.1", out var v200) && v200 == new Version(2, 0, 0, 0), "Strips prerelease suffix.");
    Assert(!UpdateChecker.TryParseVersion("not-a-version", out _), "Rejects invalid version strings.");

    Assert(UpdateChecker.IsTrustedReleaseUrl("https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v1.2.0/CacheCare-Setup-x64.exe"), "Allows github.com HTTPS.");
    Assert(UpdateChecker.IsTrustedReleaseUrl("https://objects.githubusercontent.com/some-asset"), "Allows objects.githubusercontent.com HTTPS.");
    Assert(UpdateChecker.IsTrustedReleaseUrl("https://release-assets.githubusercontent.com/some-asset"), "Allows release-assets.githubusercontent.com HTTPS.");
    Assert(!UpdateChecker.IsTrustedReleaseUrl("http://github.com/phonewinttun-dev/cache-cleaner/releases/latest"), "Rejects non-HTTPS URL.");
    Assert(!UpdateChecker.IsTrustedReleaseUrl("https://evil.example.com/CacheCare-Setup-x64.exe"), "Rejects untrusted host.");

    string validReleaseJson = """
        {
          "tag_name": "v1.2.0",
          "draft": false,
          "prerelease": false,
          "html_url": "https://github.com/phonewinttun-dev/cache-cleaner/releases/tag/v1.2.0",
          "assets": [
            {
              "name": "CacheCare-Setup-x64.exe",
              "browser_download_url": "https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v1.2.0/CacheCare-Setup-x64.exe"
            },
            {
              "name": "SHA256SUMS.txt",
              "browser_download_url": "https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v1.2.0/SHA256SUMS.txt"
            }
          ]
        }
        """;
    var parsedRelease = UpdateChecker.ParseLatestReleaseJson(validReleaseJson);
    Assert(parsedRelease is not null && parsedRelease.Version == new Version(1, 2, 0, 0) && parsedRelease.ChecksumUrl is not null, "Parses valid release JSON.");

    string draftJson = validReleaseJson.Replace("\"draft\": false", "\"draft\": true");
    Assert(UpdateChecker.ParseLatestReleaseJson(draftJson) is null, "Rejects draft release.");

    string preJson = validReleaseJson.Replace("\"prerelease\": false", "\"prerelease\": true");
    Assert(UpdateChecker.ParseLatestReleaseJson(preJson) is null, "Rejects prerelease.");

    string untrustedAssetJson = validReleaseJson.Replace("https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v1.2.0/CacheCare-Setup-x64.exe", "https://evil.example.com/CacheCare-Setup-x64.exe");
    Assert(UpdateChecker.ParseLatestReleaseJson(untrustedAssetJson) is null, "Rejects release with untrusted installer URL.");

    string sampleInstaller = Put("update/CacheCare-Setup-x64.exe");
    string realHash = Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(File.ReadAllBytes(sampleInstaller))).ToLowerInvariant();
    string goodManifest = $"# comment\n{realHash}  CacheCare-Setup-x64.exe\n{new string('0', 64)}  CacheCare-portable-x64.zip\n";
    Assert(UpdateChecker.VerifyFileSha256(sampleInstaller, goodManifest).IsValid, "Accepts matching SHA-256 checksum.");

    File.AppendAllText(sampleInstaller, "tampered");
    Assert(!UpdateChecker.VerifyFileSha256(sampleInstaller, goodManifest).IsValid, "Rejects tampered file checksum mismatch.");
    Assert(!UpdateChecker.VerifyFileSha256(sampleInstaller, $"{new string('0', 64)}  Other.exe").IsValid, "Rejects missing checksum entry.");
    Assert(!UpdateChecker.VerifyFileSha256(sampleInstaller, "not a valid manifest").IsValid, "Rejects malformed manifest.");

    // 7. Post-scan TOCTOU intermediate-directory junction swap security check (004 T007)
    string toctouRoot = PutDir("toctou-root");
    string toctouSubDir = PutDir("toctou-root/sub");
    string toctouNestedFile = Put("toctou-root/sub/target.tmp");
    string toctouSafeDir = PutDir("toctou-root/safe-dir");
    string toctouSafeFile = Put("toctou-root/safe-dir/ok.tmp");

    string toctouExternalDir = PutDir("toctou-external");
    string toctouExternalFile = Put("toctou-external/target.tmp");
    var origInfo = new FileInfo(toctouNestedFile);
    File.SetCreationTimeUtc(toctouExternalFile, origInfo.CreationTimeUtc);
    File.SetLastWriteTimeUtc(toctouExternalFile, origInfo.LastWriteTimeUtc);

    var toctouScan = CacheScanner.ScanSystem([(CacheKind.SystemUserTemp, toctouRoot)], includeRecycleBin: false);
    Assert(toctouScan.Files.Count == 2, "TOCTOU scan finds both nested and safe sibling files.");

    Directory.Delete(toctouSubDir, recursive: true);
    bool toctouJunctionCreated = TryCreateJunction(toctouSubDir, toctouExternalDir);
    if (toctouJunctionCreated) createdJunctions.Add(toctouSubDir);
    if (OperatingSystem.IsWindows())
        Assert(toctouJunctionCreated, "NTFS directory junction must be created on Windows for TOCTOU verification.");

    if (toctouJunctionCreated)
    {
        var toctouOutcome = CacheScanner.DeleteBatch(CacheTarget.System, toctouScan.Files, emptyRecycleBin: false);
        Assert(toctouOutcome.RemovedFiles == 1 && toctouOutcome.SkippedFiles == 1,
            $"TOCTOU batch delete expected 1 removed and 1 skipped, got {toctouOutcome.RemovedFiles} removed / {toctouOutcome.SkippedFiles} skipped.");
        Assert(File.Exists(toctouExternalFile), "External file behind swapped intermediate junction MUST remain untouched.");
        Assert(!File.Exists(toctouSafeFile), "Legitimate sibling file was deleted.");
        Assert(!Directory.Exists(toctouSafeDir), "Empty physical sibling directory was pruned.");
        Assert(Directory.Exists(toctouSubDir), "Swapped junction directory itself MUST be preserved and never pruned.");
    }

    // 8. Verified physical ReadOnly file & >260-char nested path deletion (004 T010)
    string roRoot = PutDir("ro-root");
    string roDir = PutDir("ro-root/git-objects");
    string roFile = Put("ro-root/git-objects/pack.idx");
    File.SetAttributes(roFile, File.GetAttributes(roFile) | FileAttributes.ReadOnly);
    File.SetAttributes(roDir, File.GetAttributes(roDir) | FileAttributes.ReadOnly);

    var roScan = CacheScanner.ScanSystem([(CacheKind.SystemUserTemp, roRoot)], includeRecycleBin: false);
    Assert(roScan.Files.Count == 1, "ReadOnly file discovered.");
    var roOutcome = CacheScanner.DeleteBatch(CacheTarget.System, roScan.Files, emptyRecycleBin: false);
    Assert(roOutcome.RemovedFiles == 1 && roOutcome.SkippedFiles == 0, "Verified physical ReadOnly file deleted cleanly without admin.");
    Assert(!File.Exists(roFile) && !Directory.Exists(roDir) && Directory.Exists(roRoot), "ReadOnly file and empty ReadOnly directory pruned while scan root preserved.");

    string longRoot = PutDir("long-root");
    string longCurrent = longRoot;
    for (int depth = 0; depth < 8; depth++)
        longCurrent = Path.Combine(longCurrent, $"nested_segment_{depth:D2}_abcdefghijklmnopqrstuvwxyz");
    Directory.CreateDirectory(longCurrent);
    string longFile = Path.Combine(longCurrent, "deep_cache_entry.tmp");
    File.WriteAllText(longFile, "long-path-fixture");
    Assert(longFile.Length > 260, $"Expected >260-char path, got length {longFile.Length}.");

    var longScan = CacheScanner.ScanSystem([(CacheKind.SystemUserTemp, longRoot)], includeRecycleBin: false);
    Assert(longScan.Files.Count == 1, "Long-path (>260 chars) file discovered.");
    var longOutcome = CacheScanner.DeleteBatch(CacheTarget.System, longScan.Files, emptyRecycleBin: false);
    Assert(longOutcome.RemovedFiles == 1 && longOutcome.SkippedFiles == 0 && longOutcome.PrunedDirectories >= 8,
        $"Long-path file delete/prune failed: removed={longOutcome.RemovedFiles}, skipped={longOutcome.SkippedFiles}, pruned={longOutcome.PrunedDirectories}.");
    Assert(!File.Exists(longFile) && Directory.Exists(longRoot), "Long-path file removed and scan root preserved.");

    // 9. Cross-device Windows discovery & environment-variable override checks (004 T010)
    Assert(!string.IsNullOrWhiteSpace(liveEnv.SystemDriveRoot) && !string.IsNullOrWhiteSpace(liveEnv.SystemDriveLabel), "Live DeviceEnvironment discovers system drive.");
    Assert(liveEnv.RecycleBinDrives.Count >= 1 && liveEnv.RecycleBinDrives[0].Equals(liveEnv.SystemDriveRoot, StringComparison.OrdinalIgnoreCase),
        "Live RecycleBinDrives includes system drive first.");

    Assert(CacheEnvironment.FormatDriveList(CacheEnvironment.OrderFixedDrives(["C:\\"], "C:\\")) == "C:", "Single-drive formatting.");
    Assert(CacheEnvironment.FormatDriveList(CacheEnvironment.OrderFixedDrives(["E:\\", "D:\\", "C:\\", "d:\\"], "C:\\")) == "C:, D:, E:", "Multi-drive dedup & ordering.");
    Assert(CacheEnvironment.FormatDriveList(CacheEnvironment.OrderFixedDrives(["C:\\", "D:\\", "E:\\"], "D:\\")) == "D:, C:, E:", "Non-C system drive prioritized first.");
    Assert(CacheEnvironment.OrderFixedDrives([], "D:\\").SequenceEqual(["D:\\"]), "Empty drive list falls back to system drive.");

    var nonCEnv = new DeviceEnvironment(
        SystemDriveRoot: @"D:\",
        WindowsDir: @"D:\Windows",
        ProgramDataDir: @"D:\ProgramData",
        UserProfileDir: @"D:\Users\Dev",
        RoamingAppDataDir: @"D:\Users\Dev\AppData\Roaming",
        LocalAppDataDir: @"D:\Users\Dev\AppData\Local",
        TempDir: @"E:\CustomTemp",
        RecycleBinDrives: [@"D:\", @"E:\"]);
    Assert(nonCEnv.SystemDriveLabel == "D:", "SystemDriveLabel derives from SystemDriveRoot.");

    var nonCSystemRoots = CacheEnvironment.ResolveSystemRoots(nonCEnv);
    Assert(!nonCSystemRoots.Any(entry => entry.Path.StartsWith(@"C:\", StringComparison.OrdinalIgnoreCase)), "Non-C Windows setup has zero hardcoded C:\\ paths.");
    Assert(nonCSystemRoots.Count(entry => entry.Kind == CacheKind.SystemUserTemp) == 2, "Custom TEMP and LocalAppData\\Temp both included when distinct.");
    Assert(nonCSystemRoots.Any(entry => entry.Kind == CacheKind.SystemWindowsTemp && entry.Path.Equals(@"D:\Windows\Temp", StringComparison.OrdinalIgnoreCase)), "Windows Temp uses dynamic WindowsDir.");
    Assert(nonCSystemRoots.Any(entry => entry.Kind == CacheKind.SystemCrashAndWer && entry.Path.Equals(@"D:\ProgramData\Microsoft\Windows\WER", StringComparison.OrdinalIgnoreCase)), "WER uses dynamic ProgramDataDir.");

    var sameTempEnv = nonCEnv with { TempDir = @"d:\users\dev\appdata\local\temp\" };
    Assert(CacheEnvironment.ResolveSystemRoots(sameTempEnv).Count(entry => entry.Kind == CacheKind.SystemUserTemp) == 1,
        "Identical TEMP and LocalAppData\\Temp deduplicated case-insensitively.");

    var customEnvMap = new Dictionary<string, string?>(StringComparer.OrdinalIgnoreCase)
    {
        ["CODEX_HOME"] = @"E:\CustomCodex",
        ["NUGET_PACKAGES"] = @"E:\Caches\NuGetPkgs",
        ["NUGET_HTTP_CACHE_PATH"] = @"E:\Caches\NuGetHttp",
        ["NUGET_SCRATCH"] = @"E:\Caches\NuGetScratch",
        ["NPM_CONFIG_CACHE"] = @"E:\Caches\NpmCache",
        ["GRADLE_USER_HOME"] = @"E:\Caches\GradleHome",
        ["PIP_CACHE_DIR"] = @"E:\Caches\PipCache"
    };
    var resolvedCodex = CacheEnvironment.ResolveCodexPaths(nonCEnv, key => customEnvMap.GetValueOrDefault(key));
    Assert(resolvedCodex.Homes.Length == 2 && resolvedCodex.Homes[0].Equals(@"E:\CustomCodex", StringComparison.OrdinalIgnoreCase),
        "CODEX_HOME override resolved alongside default .codex.");

    var resolvedDev = CacheEnvironment.ResolveDeveloperRoots(nonCEnv, key => customEnvMap.GetValueOrDefault(key));
    Assert(resolvedDev.Any(entry => entry.Kind == CacheKind.DevNuGet && entry.Path.Equals(@"E:\Caches\NuGetPkgs", StringComparison.OrdinalIgnoreCase)), "NUGET_PACKAGES override resolved.");
    Assert(resolvedDev.Any(entry => entry.Kind == CacheKind.DevNuGet && entry.Path.Equals(@"E:\Caches\NuGetHttp", StringComparison.OrdinalIgnoreCase)), "NUGET_HTTP_CACHE_PATH override resolved.");
    Assert(resolvedDev.Any(entry => entry.Kind == CacheKind.DevNuGet && entry.Path.Equals(@"E:\Caches\NuGetScratch", StringComparison.OrdinalIgnoreCase)), "NUGET_SCRATCH override resolved.");
    Assert(resolvedDev.Any(entry => entry.Kind == CacheKind.DevNpm && entry.Path.Equals(@"E:\Caches\NpmCache", StringComparison.OrdinalIgnoreCase)), "NPM_CONFIG_CACHE override resolved.");
    Assert(resolvedDev.Any(entry => entry.Kind == CacheKind.DevGradle && entry.Path.Equals(@"E:\Caches\GradleHome\caches", StringComparison.OrdinalIgnoreCase)), "GRADLE_USER_HOME scoped strictly to caches subfolder.");
    Assert(!resolvedDev.Any(entry => entry.Path.Equals(@"E:\Caches\GradleHome", StringComparison.OrdinalIgnoreCase)), "Bare GRADLE_USER_HOME root is never scanned.");
    Assert(resolvedDev.Any(entry => entry.Kind == CacheKind.DevPip && entry.Path.Equals(@"E:\Caches\PipCache", StringComparison.OrdinalIgnoreCase)), "PIP_CACHE_DIR override resolved.");

    var dupAndInvalidEnvMap = new Dictionary<string, string?>(StringComparer.OrdinalIgnoreCase)
    {
        ["CODEX_HOME"] = @"d:\users\dev\.codex\",
        ["NUGET_PACKAGES"] = @"d:\users\dev\.nuget\packages\",
        ["NUGET_HTTP_CACHE_PATH"] = "   ",
        ["NUGET_SCRATCH"] = @"relative\scratch",
        ["NPM_CONFIG_CACHE"] = @"C:\",
        ["GRADLE_USER_HOME"] = @"D:\bad|path",
        ["PIP_CACHE_DIR"] = @"D:\"
    };
    var dedupCodex = CacheEnvironment.ResolveCodexPaths(nonCEnv, key => dupAndInvalidEnvMap.GetValueOrDefault(key));
    Assert(dedupCodex.Homes.Length == 1, "Duplicate CODEX_HOME matching default deduplicated.");
    var safeDev = CacheEnvironment.ResolveDeveloperRoots(nonCEnv, key => dupAndInvalidEnvMap.GetValueOrDefault(key));
    Assert(safeDev.Length == 8, $"Expected 8 default dev roots with invalid/bare-root/duplicate overrides ignored, got {safeDev.Length}.");

    // Multi-home Codex scan test
    string extraCodexHome = PutDir("home-override");
    string extraCodexModel = Put("home-override/models_cache.json");
    var multiCodexScan = CacheScanner.ScanCodex([extraCodexHome, home, extraCodexHome], []);
    Assert(multiCodexScan.Files.Count == 2 && multiCodexScan.Files.Any(entry => entry.Path == extraCodexModel),
        "Multi-home ScanCodex discovers models_cache.json from both homes without duplicates.");

    Console.WriteLine($"Cache scanner & update checker checks passed. (junctionTest={junctionCreated}, toctouTest={toctouJunctionCreated}, {liveEnv.SystemDriveLabel} {sysDrive.FreeBytes / (1024.0 * 1024 * 1024):N1} GB free)");
}
finally
{
    // Remove junctions first so recursive delete never traverses external targets
    foreach (string jPath in createdJunctions)
    {
        if (Directory.Exists(jPath))
        {
            try { Directory.Delete(jPath, recursive: false); } catch { }
        }
    }
    ClearReadOnlyRecursive(root);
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
    if (OperatingSystem.IsWindows())
    {
        try
        {
            var psi = new ProcessStartInfo("cmd.exe", $"/c mklink /J \"{linkPath}\" \"{targetPath}\"")
            {
                CreateNoWindow = true,
                UseShellExecute = false,
                RedirectStandardOutput = true,
                RedirectStandardError = true
            };
            using var proc = Process.Start(psi);
            proc?.WaitForExit(5000);
            if (proc is { ExitCode: 0 } && Directory.Exists(linkPath) &&
                (File.GetAttributes(linkPath) & FileAttributes.ReparsePoint) != 0)
            {
                return true;
            }
        }
        catch { }
    }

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

static void ClearReadOnlyRecursive(string dirPath)
{
    if (!Directory.Exists(dirPath)) return;
    try
    {
        foreach (string entry in Directory.EnumerateFileSystemEntries(dirPath))
        {
            FileAttributes attrs = File.GetAttributes(entry);
            if ((attrs & FileAttributes.ReparsePoint) != 0) continue;
            if ((attrs & FileAttributes.ReadOnly) != 0)
                File.SetAttributes(entry, attrs & ~FileAttributes.ReadOnly);
            if ((attrs & FileAttributes.Directory) != 0)
                ClearReadOnlyRecursive(entry);
        }
    }
    catch { }
}

static void Assert(bool condition, string message)
{
    if (!condition)
        throw new InvalidOperationException(message);
}

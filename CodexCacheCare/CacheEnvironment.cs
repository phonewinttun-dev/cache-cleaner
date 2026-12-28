using System.Security;

namespace CodexCacheCare;

internal sealed record DeviceEnvironment(
    string SystemDriveRoot,
    string WindowsDir,
    string ProgramDataDir,
    string UserProfileDir,
    string RoamingAppDataDir,
    string LocalAppDataDir,
    string TempDir,
    IReadOnlyList<string> RecycleBinDrives)
{
    internal string SystemDriveLabel => TrimTrailingSeparators(SystemDriveRoot);

    private static string TrimTrailingSeparators(string path) =>
        path.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
}

internal static class CacheEnvironment
{
    internal static DeviceEnvironment Discover()
    {
        string windowsDir = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
        if (string.IsNullOrWhiteSpace(windowsDir))
            windowsDir = @"C:\Windows";

        string systemDriveRoot = ResolveSystemDriveRoot(windowsDir, Environment.GetEnvironmentVariable("SystemDrive"));
        string programDataDir = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
        if (string.IsNullOrWhiteSpace(programDataDir))
            programDataDir = Path.Combine(systemDriveRoot, "ProgramData");

        return new DeviceEnvironment(
            systemDriveRoot,
            TrimTrailingSeparators(windowsDir),
            TrimTrailingSeparators(programDataDir),
            TrimTrailingSeparators(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile)),
            TrimTrailingSeparators(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData)),
            TrimTrailingSeparators(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData)),
            TrimTrailingSeparators(Path.GetTempPath()),
            DiscoverFixedDrives(systemDriveRoot));
    }

    internal static string[] DiscoverFixedDrives(string? systemDriveRoot = null)
    {
        var candidates = new List<string>();
        try
        {
            foreach (DriveInfo drive in DriveInfo.GetDrives())
            {
                try
                {
                    if (drive.DriveType == DriveType.Fixed && drive.IsReady && !string.IsNullOrWhiteSpace(drive.Name))
                        candidates.Add(drive.Name);
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or DriveNotFoundException)
                {
                }
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
        }

        return OrderFixedDrives(candidates, systemDriveRoot);
    }

    internal static string[] OrderFixedDrives(IEnumerable<string> fixedReadyRoots, string? systemDriveRoot = null)
    {
        string? normalizedSystem = string.IsNullOrWhiteSpace(systemDriveRoot)
            ? null
            : NormalizeDriveRoot(systemDriveRoot);

        var distinct = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (string root in fixedReadyRoots)
        {
            if (!string.IsNullOrWhiteSpace(root))
                distinct.Add(NormalizeDriveRoot(root));
        }

        if (distinct.Count == 0)
            return [normalizedSystem ?? @"C:\"];

        return distinct
            .OrderBy(drive => normalizedSystem is not null && drive.Equals(normalizedSystem, StringComparison.OrdinalIgnoreCase) ? 0 : 1)
            .ThenBy(drive => drive, StringComparer.OrdinalIgnoreCase)
            .ToArray();
    }

    internal static string FormatDriveList(IReadOnlyList<string> drives)
    {
        string[] labels = drives
            .Where(drive => !string.IsNullOrWhiteSpace(drive))
            .Select(drive => TrimTrailingSeparators(drive.Trim()))
            .Where(label => !string.IsNullOrWhiteSpace(label))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToArray();

        return labels.Length == 0 ? "Local drives" : string.Join(", ", labels);
    }

    internal static (CacheKind Kind, string Path)[] ResolveSystemRoots(DeviceEnvironment env)
    {
        var results = new List<(CacheKind Kind, string Path)>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        AddRoot(results, seen, CacheKind.SystemUserTemp, env.TempDir);
        AddRoot(results, seen, CacheKind.SystemUserTemp, Join(env.LocalAppDataDir, "Temp"));
        AddRoot(results, seen, CacheKind.SystemWindowsTemp, Join(env.WindowsDir, "Temp"));
        AddRoot(results, seen, CacheKind.SystemWindowsUpdate, Join(env.WindowsDir, "SoftwareDistribution", "Download"));
        AddRoot(results, seen, CacheKind.SystemCrashAndWer, Join(env.LocalAppDataDir, "CrashDumps"));
        AddRoot(results, seen, CacheKind.SystemCrashAndWer, Join(env.WindowsDir, "Minidump"));
        AddRoot(results, seen, CacheKind.SystemCrashAndWer, Join(env.ProgramDataDir, "Microsoft", "Windows", "WER"));

        return results.ToArray();
    }

    internal static (string AgyProfile, string GeminiAgyHome) ResolveAntigravityPaths(DeviceEnvironment env) =>
    (
        Join(env.RoamingAppDataDir, "Antigravity") ?? string.Empty,
        Join(env.UserProfileDir, ".gemini", "antigravity") ?? string.Empty
    );

    internal static (string[] Homes, string[] Profiles) ResolveCodexPaths(DeviceEnvironment env, Func<string, string?>? getEnv = null)
    {
        Func<string, string?> lookup = getEnv ?? Environment.GetEnvironmentVariable;
        return
        (
            NormalizeDistinct(lookup("CODEX_HOME"), Join(env.UserProfileDir, ".codex")),
            NormalizeDistinct(
                Join(env.RoamingAppDataDir, "Codex"),
                Join(env.LocalAppDataDir, "Packages", "OpenAI.Codex_2p2nqsd0c76g0", "LocalCache", "Roaming", "Codex"))
        );
    }

    internal static (CacheKind Kind, string Path)[] ResolveDeveloperRoots(DeviceEnvironment env, Func<string, string?>? getEnv = null)
    {
        Func<string, string?> lookup = getEnv ?? Environment.GetEnvironmentVariable;
        var results = new List<(CacheKind Kind, string Path)>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        AddRoot(results, seen, CacheKind.DevNuGet, lookup("NUGET_PACKAGES"));
        AddRoot(results, seen, CacheKind.DevNuGet, Join(env.UserProfileDir, ".nuget", "packages"));
        AddRoot(results, seen, CacheKind.DevNuGet, lookup("NUGET_HTTP_CACHE_PATH"));
        AddRoot(results, seen, CacheKind.DevNuGet, Join(env.LocalAppDataDir, "NuGet", "v3-cache"));
        AddRoot(results, seen, CacheKind.DevNuGet, lookup("NUGET_SCRATCH"));
        AddRoot(results, seen, CacheKind.DevNuGet, Join(env.TempDir, "NuGetScratch"));

        AddRoot(results, seen, CacheKind.DevNpm, lookup("NPM_CONFIG_CACHE"));
        AddRoot(results, seen, CacheKind.DevNpm, Join(env.LocalAppDataDir, "npm-cache"));
        AddRoot(results, seen, CacheKind.DevNpm, Join(env.RoamingAppDataDir, "npm-cache"));

        if (TryNormalizeOverridePath(lookup("GRADLE_USER_HOME"), out string gradleHome))
            AddRoot(results, seen, CacheKind.DevGradle, Path.Combine(gradleHome, "caches"));
        AddRoot(results, seen, CacheKind.DevGradle, Join(env.UserProfileDir, ".gradle", "caches"));

        AddRoot(results, seen, CacheKind.DevMaven, Join(env.UserProfileDir, ".m2", "repository"));

        AddRoot(results, seen, CacheKind.DevPip, lookup("PIP_CACHE_DIR"));
        AddRoot(results, seen, CacheKind.DevPip, Join(env.LocalAppDataDir, "pip", "Cache"));

        return results.ToArray();
    }

    internal static string ResolveSystemDriveRoot(string? windowsDir, string? systemDriveEnv)
    {
        if (!string.IsNullOrWhiteSpace(windowsDir))
        {
            string? root = Path.GetPathRoot(windowsDir.Trim());
            if (!string.IsNullOrWhiteSpace(root))
                return NormalizeDriveRoot(root);
        }

        return !string.IsNullOrWhiteSpace(systemDriveEnv) ? NormalizeDriveRoot(systemDriveEnv) : @"C:\";
    }

    internal static bool TryNormalizeOverridePath(string? rawValue, out string normalized)
    {
        normalized = string.Empty;
        if (string.IsNullOrWhiteSpace(rawValue))
            return false;

        string candidate = rawValue.Trim();
        if (!Path.IsPathFullyQualified(candidate) || HasInvalidWindowsPathChars(candidate))
            return false;

        try
        {
            string full = TrimTrailingSeparators(Path.GetFullPath(candidate));
            string? root = Path.GetPathRoot(full);
            string normalizedRoot = root is null ? string.Empty : TrimTrailingSeparators(root);

            if (string.IsNullOrWhiteSpace(full) ||
                string.Equals(full, normalizedRoot, StringComparison.OrdinalIgnoreCase))
            {
                return false;
            }

            normalized = full;
            return true;
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException or SecurityException)
        {
            return false;
        }
    }

    private static string[] NormalizeDistinct(params string?[] rawPaths)
    {
        var results = new List<string>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (string? raw in rawPaths)
        {
            if (TryNormalizeOverridePath(raw, out string normalized) && seen.Add(normalized))
                results.Add(normalized);
        }
        return results.ToArray();
    }

    private static void AddRoot(List<(CacheKind Kind, string Path)> results, HashSet<string> seen, CacheKind kind, string? rawPath)
    {
        if (TryNormalizeOverridePath(rawPath, out string normalized) && seen.Add($"{(int)kind}|{normalized}"))
            results.Add((kind, normalized));
    }

    private static string? Join(string baseDir, params string[] parts) =>
        string.IsNullOrWhiteSpace(baseDir) ? null : Path.Combine([baseDir, .. parts]);

    private static string NormalizeDriveRoot(string drive)
    {
        string trimmed = TrimTrailingSeparators(drive.Trim());
        if (trimmed.Length == 1 && char.IsLetter(trimmed[0]))
            trimmed += ":";
        return trimmed + Path.DirectorySeparatorChar;
    }

    private static bool HasInvalidWindowsPathChars(string path)
    {
        for (int i = 0; i < path.Length; i++)
        {
            char ch = path[i];
            if (ch < 32 || ch is '<' or '>' or '"' or '|' or '?' or '*')
                return true;
            if (ch == ':' && i != 1)
                return true;
        }
        return false;
    }

    private static string TrimTrailingSeparators(string path) =>
        path.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
}

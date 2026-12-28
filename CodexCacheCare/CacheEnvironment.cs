using System.Security;

namespace CodexCacheCare;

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
    #region Discover Device Environment
    internal static DeviceEnvironment Discover()
    {
        string windowsDir = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
        if (string.IsNullOrWhiteSpace(windowsDir))
            windowsDir = @"C:\Windows";

        string systemDriveRoot = ResolveSystemDriveRoot(windowsDir, Environment.GetEnvironmentVariable("SystemDrive"));
        string systemDriveLabel = TrimTrailingSeparators(systemDriveRoot);

        string programDataDir = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
        if (string.IsNullOrWhiteSpace(programDataDir))
            programDataDir = Path.Combine(systemDriveRoot, "ProgramData");

        string userProfileDir = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        string roamingAppDataDir = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
        string localAppDataDir = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        string tempDir = Path.GetTempPath();
        string[] recycleBinDrives = DiscoverFixedDrives(systemDriveRoot);

        return new DeviceEnvironment(
            systemDriveRoot,
            systemDriveLabel,
            TrimTrailingSeparators(windowsDir),
            TrimTrailingSeparators(programDataDir),
            TrimTrailingSeparators(userProfileDir),
            TrimTrailingSeparators(roamingAppDataDir),
            TrimTrailingSeparators(localAppDataDir),
            TrimTrailingSeparators(tempDir),
            recycleBinDrives);
    }
    #endregion

    #region Discover Fixed Drives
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
            if (string.IsNullOrWhiteSpace(root))
                continue;
            string normalized = NormalizeDriveRoot(root);
            if (!string.IsNullOrWhiteSpace(normalized))
                distinct.Add(normalized);
        }

        if (distinct.Count == 0)
            return [normalizedSystem ?? @"C:\"];

        return distinct
            .OrderBy(drive => normalizedSystem is not null && drive.Equals(normalizedSystem, StringComparison.OrdinalIgnoreCase) ? 0 : 1)
            .ThenBy(drive => drive, StringComparer.OrdinalIgnoreCase)
            .ToArray();
    }
    #endregion

    #region Format Drive List
    internal static string FormatDriveList(IReadOnlyList<string> drives)
    {
        var labels = new List<string>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (string drive in drives)
        {
            if (string.IsNullOrWhiteSpace(drive))
                continue;
            string label = TrimTrailingSeparators(drive.Trim());
            if (!string.IsNullOrWhiteSpace(label) && seen.Add(label))
                labels.Add(label);
        }

        return labels.Count == 0 ? "Local drives" : string.Join(", ", labels);
    }
    #endregion

    #region Resolve System Roots
    internal static (CacheKind Kind, string Path)[] ResolveSystemRoots(DeviceEnvironment env)
    {
        var results = new List<(CacheKind Kind, string Path)>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        AddRoot(results, seen, CacheKind.SystemUserTemp, env.TempDir);
        if (!string.IsNullOrWhiteSpace(env.LocalAppDataDir))
            AddRoot(results, seen, CacheKind.SystemUserTemp, Path.Combine(env.LocalAppDataDir, "Temp"));

        if (!string.IsNullOrWhiteSpace(env.WindowsDir))
        {
            AddRoot(results, seen, CacheKind.SystemWindowsTemp, Path.Combine(env.WindowsDir, "Temp"));
            AddRoot(results, seen, CacheKind.SystemWindowsUpdate, Path.Combine(env.WindowsDir, "SoftwareDistribution", "Download"));
            AddRoot(results, seen, CacheKind.SystemCrashAndWer, Path.Combine(env.WindowsDir, "Minidump"));
        }

        if (!string.IsNullOrWhiteSpace(env.LocalAppDataDir))
            AddRoot(results, seen, CacheKind.SystemCrashAndWer, Path.Combine(env.LocalAppDataDir, "CrashDumps"));

        if (!string.IsNullOrWhiteSpace(env.ProgramDataDir))
            AddRoot(results, seen, CacheKind.SystemCrashAndWer, Path.Combine(env.ProgramDataDir, "Microsoft", "Windows", "WER"));

        return results.ToArray();
    }
    #endregion

    #region Resolve Antigravity Paths
    internal static (string AgyProfile, string GeminiAgyHome) ResolveAntigravityPaths(DeviceEnvironment env) =>
    (
        Path.Combine(env.RoamingAppDataDir, "Antigravity"),
        Path.Combine(env.UserProfileDir, ".gemini", "antigravity")
    );
    #endregion

    #region Resolve Codex Paths
    internal static CodexLocations ResolveCodexPaths(DeviceEnvironment env, Func<string, string?>? getEnv = null)
    {
        Func<string, string?> lookup = getEnv ?? Environment.GetEnvironmentVariable;
        var homes = new List<string>();
        var seenHomes = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        if (TryNormalizeOverridePath(lookup("CODEX_HOME"), out string configuredHome) && seenHomes.Add(configuredHome))
            homes.Add(configuredHome);

        if (!string.IsNullOrWhiteSpace(env.UserProfileDir) &&
            TryNormalizeOverridePath(Path.Combine(env.UserProfileDir, ".codex"), out string defaultHome) &&
            seenHomes.Add(defaultHome))
        {
            homes.Add(defaultHome);
        }

        var profiles = new List<string>();
        var seenProfiles = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        if (!string.IsNullOrWhiteSpace(env.RoamingAppDataDir) &&
            TryNormalizeOverridePath(Path.Combine(env.RoamingAppDataDir, "Codex"), out string roamingCodex) &&
            seenProfiles.Add(roamingCodex))
        {
            profiles.Add(roamingCodex);
        }

        if (!string.IsNullOrWhiteSpace(env.LocalAppDataDir) &&
            TryNormalizeOverridePath(
                Path.Combine(env.LocalAppDataDir, "Packages", "OpenAI.Codex_2p2nqsd0c76g0", "LocalCache", "Roaming", "Codex"),
                out string storeCodex) &&
            seenProfiles.Add(storeCodex))
        {
            profiles.Add(storeCodex);
        }

        return new CodexLocations(homes, profiles);
    }
    #endregion

    #region Resolve Developer Roots
    internal static (CacheKind Kind, string Path)[] ResolveDeveloperRoots(DeviceEnvironment env, Func<string, string?>? getEnv = null)
    {
        Func<string, string?> lookup = getEnv ?? Environment.GetEnvironmentVariable;
        var results = new List<(CacheKind Kind, string Path)>();
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        AddOverrideRoot(results, seen, CacheKind.DevNuGet, lookup("NUGET_PACKAGES"));
        if (!string.IsNullOrWhiteSpace(env.UserProfileDir))
            AddRoot(results, seen, CacheKind.DevNuGet, Path.Combine(env.UserProfileDir, ".nuget", "packages"));

        AddOverrideRoot(results, seen, CacheKind.DevNuGet, lookup("NUGET_HTTP_CACHE_PATH"));
        if (!string.IsNullOrWhiteSpace(env.LocalAppDataDir))
            AddRoot(results, seen, CacheKind.DevNuGet, Path.Combine(env.LocalAppDataDir, "NuGet", "v3-cache"));

        AddOverrideRoot(results, seen, CacheKind.DevNuGet, lookup("NUGET_SCRATCH"));
        if (!string.IsNullOrWhiteSpace(env.TempDir))
            AddRoot(results, seen, CacheKind.DevNuGet, Path.Combine(env.TempDir, "NuGetScratch"));

        AddOverrideRoot(results, seen, CacheKind.DevNpm, lookup("NPM_CONFIG_CACHE"));
        if (!string.IsNullOrWhiteSpace(env.LocalAppDataDir))
            AddRoot(results, seen, CacheKind.DevNpm, Path.Combine(env.LocalAppDataDir, "npm-cache"));
        if (!string.IsNullOrWhiteSpace(env.RoamingAppDataDir))
            AddRoot(results, seen, CacheKind.DevNpm, Path.Combine(env.RoamingAppDataDir, "npm-cache"));

        if (TryNormalizeOverridePath(lookup("GRADLE_USER_HOME"), out string gradleHome))
            AddRoot(results, seen, CacheKind.DevGradle, Path.Combine(gradleHome, "caches"));
        if (!string.IsNullOrWhiteSpace(env.UserProfileDir))
            AddRoot(results, seen, CacheKind.DevGradle, Path.Combine(env.UserProfileDir, ".gradle", "caches"));

        if (!string.IsNullOrWhiteSpace(env.UserProfileDir))
            AddRoot(results, seen, CacheKind.DevMaven, Path.Combine(env.UserProfileDir, ".m2", "repository"));

        AddOverrideRoot(results, seen, CacheKind.DevPip, lookup("PIP_CACHE_DIR"));
        if (!string.IsNullOrWhiteSpace(env.LocalAppDataDir))
            AddRoot(results, seen, CacheKind.DevPip, Path.Combine(env.LocalAppDataDir, "pip", "Cache"));

        return results.ToArray();
    }
    #endregion

    #region Path Helpers
    internal static string ResolveSystemDriveRoot(string? windowsDir, string? systemDriveEnv)
    {
        if (!string.IsNullOrWhiteSpace(windowsDir))
        {
            string? root = Path.GetPathRoot(windowsDir.Trim());
            if (!string.IsNullOrWhiteSpace(root))
                return NormalizeDriveRoot(root);
        }

        if (!string.IsNullOrWhiteSpace(systemDriveEnv))
            return NormalizeDriveRoot(systemDriveEnv);

        return @"C:\";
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

    private static void AddOverrideRoot(List<(CacheKind Kind, string Path)> results, HashSet<string> seen, CacheKind kind, string? rawPath)
    {
        if (TryNormalizeOverridePath(rawPath, out string normalized))
            AddNormalized(results, seen, kind, normalized);
    }

    private static void AddRoot(List<(CacheKind Kind, string Path)> results, HashSet<string> seen, CacheKind kind, string? rawPath)
    {
        if (TryNormalizeOverridePath(rawPath, out string normalized))
            AddNormalized(results, seen, kind, normalized);
    }

    private static void AddNormalized(List<(CacheKind Kind, string Path)> results, HashSet<string> seen, CacheKind kind, string normalizedPath)
    {
        string key = $"{(int)kind}|{normalizedPath}";
        if (seen.Add(key))
            results.Add((kind, normalizedPath));
    }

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
    #endregion
}

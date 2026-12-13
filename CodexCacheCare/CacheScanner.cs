using System.ComponentModel;
using System.Diagnostics;
using System.Text.RegularExpressions;

namespace CodexCacheCare;

internal enum CacheTarget { None = 0, Antigravity = 1, Codex = 2 }

internal enum CacheKind
{
    None = 0,
    Desktop = 1,
    Backups = 2,
    Models = 3,
    AntigravityDesktop = 4,
    AntigravityApp = 5,
    AntigravityAgent = 6
}

internal sealed record CacheFile(CacheKind Kind, string Path, long Bytes, DateTime Created, DateTime Modified);
internal sealed record ScanResult(List<CacheFile> Files, List<string> Skipped);

internal static class CacheScanner
{
    private static readonly string[] DesktopFolders =
        ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache"];

    private static readonly string[] AntigravityAppFolders =
        ["CachedData", "CachedExtensionVSIXs", "logs"];

    private static readonly string[] AntigravityAgentFolders =
        ["cache", "crashes", "browser_recordings"];

    internal static ScanResult Scan(string codexHome, params string[] profiles)
    {
        var result = new ScanResult([], []);
        foreach (string profile in profiles.Distinct(StringComparer.OrdinalIgnoreCase))
        {
            Inspect(result, profile, () =>
            {
                foreach (string folder in Directory.EnumerateDirectories(profile))
                {
                    string name = Path.GetFileName(folder);
                    if (DesktopFolders.Contains(name, StringComparer.OrdinalIgnoreCase))
                        ScanFolder(result, folder, CacheKind.Desktop);
                    else if (IsTimestampedBackup(name))
                        ScanFolder(result, folder, CacheKind.Backups);
                }
            });
        }

        AddFile(result, Path.Combine(codexHome, "models_cache.json"), CacheKind.Models);
        return result;
    }

    internal static ScanResult ScanAntigravity(string agyProfile, string geminiAgyHome)
    {
        var result = new ScanResult([], []);

        Inspect(result, agyProfile, () =>
        {
            foreach (string folder in Directory.EnumerateDirectories(agyProfile))
            {
                string name = Path.GetFileName(folder);
                if (DesktopFolders.Contains(name, StringComparer.OrdinalIgnoreCase) || IsTimestampedBackup(name))
                    ScanFolder(result, folder, CacheKind.AntigravityDesktop);
                else if (AntigravityAppFolders.Contains(name, StringComparer.OrdinalIgnoreCase))
                    ScanFolder(result, folder, CacheKind.AntigravityApp);
            }
        });

        Inspect(result, geminiAgyHome, () =>
        {
            foreach (string folder in Directory.EnumerateDirectories(geminiAgyHome))
            {
                string name = Path.GetFileName(folder);
                if (AntigravityAgentFolders.Contains(name, StringComparer.OrdinalIgnoreCase))
                    ScanFolder(result, folder, CacheKind.AntigravityAgent);
            }
        });

        return result;
    }

    private static bool IsTimestampedBackup(string name) =>
        DesktopFolders.Any(cache => Regex.IsMatch(name,
            "^" + Regex.Escape(cache) + @"\.old-[0-9]{8}-[0-9]{6}-[0-9]{3}$",
            RegexOptions.IgnoreCase | RegexOptions.CultureInvariant));

    private static void ScanFolder(ScanResult result, string path, CacheKind kind)
    {
        Inspect(result, path, () =>
        {
            foreach (string file in Directory.EnumerateFiles(path))
                AddFile(result, file, kind);
            foreach (string folder in Directory.EnumerateDirectories(path))
                ScanFolder(result, folder, kind);
        });
    }

    private static void AddFile(ScanResult result, string path, CacheKind kind) => Inspect(result, path, () =>
    {
        var file = new FileInfo(path);
        if ((file.Attributes & FileAttributes.Directory) == 0)
            result.Files.Add(new(kind, path, file.Length, file.CreationTimeUtc, file.LastWriteTimeUtc));
    });

    private static void Inspect(ScanResult result, string path, Action action)
    {
        try
        {
            EnsurePhysicalPath(path);
            action();
        }
        catch (Exception ex) when (ex is FileNotFoundException or DirectoryNotFoundException) { }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            result.Skipped.Add(path);
        }
    }

    internal static void Delete(CacheFile entry)
    {
        EnsurePhysicalPath(entry.Path);
        var file = new FileInfo(entry.Path);
        if (file.Length != entry.Bytes || file.CreationTimeUtc != entry.Created ||
            file.LastWriteTimeUtc != entry.Modified)
            throw new IOException("The file changed after scanning.");
        file.Delete();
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
        var ancestors = new Stack<string>();
        for (string? part = path; part is not null; part = Path.GetDirectoryName(part))
            ancestors.Push(part);

        foreach (string part in ancestors)
            if ((File.GetAttributes(part) & FileAttributes.ReparsePoint) != 0)
                throw new IOException("Linked paths are excluded.");
    }
}

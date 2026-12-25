using System.Diagnostics;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace CodexCacheCare;

internal sealed record ReleaseInfo(
    Version Version,
    string TagName,
    string ReleaseNotesUrl,
    string InstallerUrl,
    string? ChecksumUrl);

internal sealed record UpdateCheckResult(
    bool IsUpdateAvailable,
    Version CurrentVersion,
    ReleaseInfo? LatestRelease);

internal sealed record ChecksumVerificationResult(
    bool IsValid,
    string? ExpectedHash,
    string? ActualHash,
    string? ErrorMessage);

internal sealed record DownloadProgress(
    long BytesDownloaded,
    long? TotalBytes,
    double? Percent);

internal sealed record InstallerDownloadResult(
    bool Success,
    string? InstallerPath,
    string? ErrorMessage);

internal static class UpdateChecker
{
    internal const string RepoOwner = "phonewinttun-dev";
    internal const string RepoName = "cache-cleaner";
    internal const string InstallerAssetName = "CacheCare-Setup-x64.exe";
    internal const string ChecksumAssetName = "SHA256SUMS.txt";
    internal const string LatestReleaseApiUrl = $"https://api.github.com/repos/{RepoOwner}/{RepoName}/releases/latest";
    internal const string LatestReleasePageUrl = $"https://github.com/{RepoOwner}/{RepoName}/releases/latest";

    private const int MaxManifestBytes = 1024 * 1024;
    private const long ProgressThrottleMs = 100;
    private static readonly TimeSpan CheckTimeout = TimeSpan.FromSeconds(10);

    private static readonly HashSet<string> AllowedHosts = new(StringComparer.OrdinalIgnoreCase)
    {
        "github.com",
        "objects.githubusercontent.com",
        "release-assets.githubusercontent.com"
    };

    private static readonly Regex ChecksumLineRegex = new(
        @"^([0-9a-fA-F]{64})\s+\*?(.+)$",
        RegexOptions.CultureInvariant);

    internal static Version GetCurrentVersion()
    {
        var raw = typeof(UpdateChecker).Assembly.GetName().Version;
        return raw is null ? new Version(1, 0, 0, 0) : NormalizeVersion(raw);
    }

    internal static bool TryParseVersion(string? raw, out Version version)
    {
        version = new Version(0, 0, 0, 0);
        if (string.IsNullOrWhiteSpace(raw))
            return false;

        string cleaned = raw.Trim();
        if (cleaned.StartsWith('v') || cleaned.StartsWith('V'))
            cleaned = cleaned[1..];

        int suffixIndex = cleaned.IndexOfAny(['-', '+']);
        if (suffixIndex >= 0)
            cleaned = cleaned[..suffixIndex];

        if (!Version.TryParse(cleaned, out var parsed))
            return false;

        version = NormalizeVersion(parsed);
        return true;
    }

    private static Version NormalizeVersion(Version v) =>
        new(v.Major, v.Minor, v.Build < 0 ? 0 : v.Build, v.Revision < 0 ? 0 : v.Revision);

    internal static bool IsTrustedReleaseUrl(string? url)
    {
        if (string.IsNullOrWhiteSpace(url))
            return false;

        if (!Uri.TryCreate(url, UriKind.Absolute, out var uri))
            return false;

        return uri.Scheme.Equals(Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase) &&
               AllowedHosts.Contains(uri.Host);
    }

    internal static ReleaseInfo? ParseLatestReleaseJson(string json)
    {
        if (string.IsNullOrWhiteSpace(json))
            return null;

        try
        {
            using var doc = JsonDocument.Parse(json);
            var root = doc.RootElement;
            if (root.ValueKind != JsonValueKind.Object)
                return null;

            if (root.TryGetProperty("draft", out var draftProp) && draftProp.ValueKind == JsonValueKind.True)
                return null;
            if (root.TryGetProperty("prerelease", out var preProp) && preProp.ValueKind == JsonValueKind.True)
                return null;

            if (!root.TryGetProperty("tag_name", out var tagProp) || tagProp.ValueKind != JsonValueKind.String)
                return null;
            string? tagName = tagProp.GetString();
            if (!TryParseVersion(tagName, out var version) || string.IsNullOrWhiteSpace(tagName))
                return null;

            string releaseNotesUrl = LatestReleasePageUrl;
            if (root.TryGetProperty("html_url", out var htmlProp) && htmlProp.ValueKind == JsonValueKind.String)
            {
                string? candidate = htmlProp.GetString();
                if (IsTrustedReleaseUrl(candidate))
                    releaseNotesUrl = candidate!;
            }

            if (!root.TryGetProperty("assets", out var assetsProp) || assetsProp.ValueKind != JsonValueKind.Array)
                return null;

            string? installerUrl = null;
            string? checksumUrl = null;

            foreach (var asset in assetsProp.EnumerateArray())
            {
                if (asset.ValueKind != JsonValueKind.Object)
                    continue;
                if (!asset.TryGetProperty("name", out var nameProp) || nameProp.ValueKind != JsonValueKind.String)
                    continue;
                if (!asset.TryGetProperty("browser_download_url", out var urlProp) || urlProp.ValueKind != JsonValueKind.String)
                    continue;

                string? name = nameProp.GetString();
                string? downloadUrl = urlProp.GetString();
                if (string.IsNullOrWhiteSpace(name) || !IsTrustedReleaseUrl(downloadUrl))
                    continue;

                if (name.Equals(InstallerAssetName, StringComparison.OrdinalIgnoreCase))
                    installerUrl = downloadUrl;
                else if (name.Equals(ChecksumAssetName, StringComparison.OrdinalIgnoreCase))
                    checksumUrl = downloadUrl;
            }

            if (string.IsNullOrWhiteSpace(installerUrl))
                return null;

            return new ReleaseInfo(version, tagName, releaseNotesUrl, installerUrl, checksumUrl);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    internal static bool TryParseChecksumManifest(string? manifest, string fileName, out string? expectedHash)
    {
        expectedHash = null;
        if (string.IsNullOrWhiteSpace(manifest) || string.IsNullOrWhiteSpace(fileName))
            return false;

        foreach (string rawLine in manifest.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries))
        {
            string line = rawLine.Trim();
            if (line.Length == 0 || line.StartsWith('#'))
                continue;

            var match = ChecksumLineRegex.Match(line);
            if (!match.Success)
                continue;

            string hash = match.Groups[1].Value.ToLowerInvariant();
            string entryFile = Path.GetFileName(match.Groups[2].Value.Trim());
            if (entryFile.Equals(fileName, StringComparison.OrdinalIgnoreCase))
            {
                expectedHash = hash;
                return true;
            }
        }

        return false;
    }

    internal static ChecksumVerificationResult VerifyFileSha256(
        string filePath,
        string? manifestContent,
        string expectedFileName = InstallerAssetName)
    {
        if (!TryParseChecksumManifest(manifestContent, expectedFileName, out string? expectedHash) || expectedHash is null)
            return new ChecksumVerificationResult(false, null, null, $"Checksum entry for {expectedFileName} was not found in {ChecksumAssetName}.");

        if (!File.Exists(filePath))
            return new ChecksumVerificationResult(false, expectedHash, null, "Downloaded installer file was not found.");

        byte[] actualBytes;
        using (var stream = File.OpenRead(filePath))
            actualBytes = SHA256.HashData(stream);

        string actualHash = Convert.ToHexString(actualBytes).ToLowerInvariant();
        byte[] expectedBytes = Convert.FromHexString(expectedHash);
        bool matches = CryptographicOperations.FixedTimeEquals(expectedBytes, actualBytes);

        return matches
            ? new ChecksumVerificationResult(true, expectedHash, actualHash, null)
            : new ChecksumVerificationResult(false, expectedHash, actualHash, "Downloaded installer failed SHA-256 checksum verification.");
    }

    internal static async Task<UpdateCheckResult> CheckForUpdateAsync(
        Version? currentVersion = null,
        HttpClient? httpClient = null,
        CancellationToken cancellationToken = default)
    {
        var current = NormalizeVersion(currentVersion ?? GetCurrentVersion());
        bool ownsClient = httpClient is null;
        var client = httpClient ?? new HttpClient();
        using var timeoutCts = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        timeoutCts.CancelAfter(CheckTimeout);

        try
        {
            using var request = new HttpRequestMessage(HttpMethod.Get, LatestReleaseApiUrl);
            request.Headers.UserAgent.ParseAdd($"CacheCare/{current}");
            request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("application/vnd.github+json"));

            using var response = await client.SendAsync(request, HttpCompletionOption.ResponseContentRead, timeoutCts.Token).ConfigureAwait(false);
            if (!response.IsSuccessStatusCode)
                return new UpdateCheckResult(false, current, null);

            string json = await response.Content.ReadAsStringAsync(timeoutCts.Token).ConfigureAwait(false);
            var release = ParseLatestReleaseJson(json);
            if (release is null || release.Version <= current)
                return new UpdateCheckResult(false, current, release);

            return new UpdateCheckResult(true, current, release);
        }
        catch (Exception ex) when (ex is HttpRequestException or TaskCanceledException or OperationCanceledException or IOException or InvalidOperationException)
        {
            return new UpdateCheckResult(false, current, null);
        }
        finally
        {
            if (ownsClient)
                client.Dispose();
        }
    }

    internal static async Task<InstallerDownloadResult> DownloadAndVerifyInstallerAsync(
        ReleaseInfo release,
        IProgress<DownloadProgress>? progress = null,
        HttpClient? httpClient = null,
        CancellationToken cancellationToken = default)
    {
        if (!IsTrustedReleaseUrl(release.InstallerUrl))
            return new InstallerDownloadResult(false, null, "Update download URL is not from a trusted GitHub HTTPS host.");

        if (string.IsNullOrWhiteSpace(release.ChecksumUrl) || !IsTrustedReleaseUrl(release.ChecksumUrl))
            return new InstallerDownloadResult(false, null, $"This release does not include a trusted {ChecksumAssetName} checksum file. Please download manually.");

        bool ownsClient = httpClient is null;
        var client = httpClient ?? new HttpClient();
        string tempPath = Path.Combine(Path.GetTempPath(), $"CacheCare-Update-{release.Version}-{Guid.NewGuid():N}.exe");

        try
        {
            string manifest;
            using (var manifestReq = new HttpRequestMessage(HttpMethod.Get, release.ChecksumUrl))
            {
                manifestReq.Headers.UserAgent.ParseAdd($"CacheCare/{GetCurrentVersion()}");
                using var manifestResp = await client.SendAsync(manifestReq, HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false);
                manifestResp.EnsureSuccessStatusCode();

                if (!IsTrustedReleaseUrl(manifestResp.RequestMessage?.RequestUri?.ToString()))
                    return new InstallerDownloadResult(false, null, "Checksum redirect pointed to an untrusted host.");

                if (manifestResp.Content.Headers.ContentLength > MaxManifestBytes)
                    return new InstallerDownloadResult(false, null, $"{ChecksumAssetName} exceeded the maximum allowed size.");

                manifest = await manifestResp.Content.ReadAsStringAsync(cancellationToken).ConfigureAwait(false);
            }

            if (!TryParseChecksumManifest(manifest, InstallerAssetName, out _))
                return new InstallerDownloadResult(false, null, $"Checksum entry for {InstallerAssetName} was not found in {ChecksumAssetName}.");

            using (var installerReq = new HttpRequestMessage(HttpMethod.Get, release.InstallerUrl))
            {
                installerReq.Headers.UserAgent.ParseAdd($"CacheCare/{GetCurrentVersion()}");
                using var installerResp = await client.SendAsync(installerReq, HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false);
                installerResp.EnsureSuccessStatusCode();

                if (!IsTrustedReleaseUrl(installerResp.RequestMessage?.RequestUri?.ToString()))
                    return new InstallerDownloadResult(false, null, "Installer redirect pointed to an untrusted host.");

                long? totalBytes = installerResp.Content.Headers.ContentLength;
                long downloaded = 0;
                long lastReportMs = Environment.TickCount64;
                byte[] buffer = new byte[81920];

                await using (var remoteStream = await installerResp.Content.ReadAsStreamAsync(cancellationToken).ConfigureAwait(false))
                await using (var localStream = new FileStream(tempPath, FileMode.CreateNew, FileAccess.Write, FileShare.None, buffer.Length, useAsync: true))
                {
                    int read;
                    while ((read = await remoteStream.ReadAsync(buffer, cancellationToken).ConfigureAwait(false)) > 0)
                    {
                        await localStream.WriteAsync(buffer.AsMemory(0, read), cancellationToken).ConfigureAwait(false);
                        downloaded += read;

                        if (progress is not null)
                        {
                            long now = Environment.TickCount64;
                            if (now - lastReportMs >= ProgressThrottleMs)
                            {
                                lastReportMs = now;
                                double? percent = totalBytes is > 0 ? Math.Min(100.0, downloaded * 100.0 / totalBytes.Value) : null;
                                progress.Report(new DownloadProgress(downloaded, totalBytes, percent));
                            }
                        }
                    }
                }

                progress?.Report(new DownloadProgress(downloaded, totalBytes, totalBytes is > 0 ? 100.0 : null));
            }

            var verification = VerifyFileSha256(tempPath, manifest, InstallerAssetName);
            if (!verification.IsValid)
            {
                TryDeleteFile(tempPath);
                return new InstallerDownloadResult(false, null, verification.ErrorMessage ?? "Checksum verification failed.");
            }

            return new InstallerDownloadResult(true, tempPath, null);
        }
        catch (Exception ex) when (ex is HttpRequestException or TaskCanceledException or OperationCanceledException or IOException or UnauthorizedAccessException or InvalidOperationException)
        {
            TryDeleteFile(tempPath);
            return new InstallerDownloadResult(false, null, $"Update download failed: {ex.Message}");
        }
        finally
        {
            if (ownsClient)
                client.Dispose();
        }
    }

    internal static void LaunchInstaller(string installerPath)
    {
        var startInfo = new ProcessStartInfo(installerPath, "/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS")
        {
            UseShellExecute = true
        };
        Process.Start(startInfo);
    }

    private static void TryDeleteFile(string path)
    {
        try
        {
            if (File.Exists(path))
                File.Delete(path);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
    }
}

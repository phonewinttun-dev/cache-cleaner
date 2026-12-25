using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.UI;

namespace CodexCacheCare;

public sealed partial class MainWindow : Window
{
    private sealed record CategoryDescriptor(
        CacheTarget Target,
        CacheKind Kind,
        string Title,
        string Description,
        string Warning,
        bool IsCaution = false);

    public sealed record ReviewRow(string DisplayPath, string SizeText, string ModifiedText, long Bytes);

    private readonly CategoryDescriptor[] groups =
    [
        new(CacheTarget.Antigravity, CacheKind.AntigravityDesktop,
            "Desktop & webview cache",
            "Cached web content, GPU/shader caches, timestamped backups, and embedded webview partition caches.",
            "Desktop and webview caches will be rebuilt on next launch."),
        new(CacheTarget.Antigravity, CacheKind.AntigravityApp,
            "App, extension & crash cache",
            "Cached V8 code data, extension packages, application logs, and Crashpad dumps.",
            "Crash dumps and extension caches will be removed permanently."),
        new(CacheTarget.Antigravity, CacheKind.AntigravityAgent,
            "Agent runtime cache",
            "Rebuildable Antigravity runtime cache, crashes, browser recordings, and agent logs.",
            "Runtime cache, recordings, and agent logs will be removed permanently."),
        new(CacheTarget.Antigravity, CacheKind.AntigravityWorktrees,
            "Agent worktrees",
            "Git worktrees created by agent tasks under .gemini\\antigravity\\worktrees.",
            "CAUTION: Deletes ALL folders inside worktrees. Any uncommitted or unmerged code changes inside those worktrees will be permanently lost.",
            IsCaution: true),
        new(CacheTarget.Antigravity, CacheKind.AntigravityIndexedDb,
            "Webview IndexedDB",
            "IndexedDB databases inside embedded webview Partitions folders.",
            "CAUTION: Clears local app state, cached drafts, and possibly sign-in state inside Antigravity embedded webviews.",
            IsCaution: true),

        new(CacheTarget.Codex, CacheKind.Desktop,
            "Desktop cache",
            "Cached web content, scripts, and graphics.",
            "Desktop caches will be rebuilt on next launch."),
        new(CacheTarget.Codex, CacheKind.Backups,
            "Previous cache copies",
            "Timestamped backups of desktop cache folders.",
            "Old cache backup folders will be removed permanently."),
        new(CacheTarget.Codex, CacheKind.Models,
            "Model catalog",
            "Cached model metadata from Codex home.",
            "Model catalog metadata will be re-fetched on next launch."),

        new(CacheTarget.System, CacheKind.SystemUserTemp,
            "User temp files",
            "Temporary files under %TEMP%.",
            "Files currently locked by running apps will be skipped automatically."),
        new(CacheTarget.System, CacheKind.SystemWindowsTemp,
            "Windows temp files",
            "System temporary files under C:\\Windows\\Temp (best-effort without admin).",
            "Locked or administrator-protected files will be skipped automatically."),
        new(CacheTarget.System, CacheKind.SystemWindowsUpdate,
            "Windows Update download cache",
            "Downloaded update files under SoftwareDistribution\\Download (best-effort).",
            "Active or administrator-protected update files will be skipped automatically."),
        new(CacheTarget.System, CacheKind.SystemCrashAndWer,
            "Crash dumps & error reports",
            "Local CrashDumps, Windows Minidump, and Windows Error Reporting files.",
            "Saved crash dumps and error reports will be deleted permanently."),
        new(CacheTarget.System, CacheKind.SystemRecycleBin,
            "Recycle Bin (C: & D:)",
            "Items currently in the Windows Recycle Bin on C: and D: drives.",
            "CAUTION: Permanently empties the Recycle Bin on both C: and D: drives (when present). Deleted items cannot be restored.",
            IsCaution: true),

        new(CacheTarget.Developer, CacheKind.DevNuGet,
            "NuGet package caches",
            "Global packages, HTTP v3-cache, and NuGetScratch temp folders.",
            "Future .NET builds and restores will re-download NuGet packages from the internet."),
        new(CacheTarget.Developer, CacheKind.DevNpm,
            "npm cache",
            "Local and roaming npm download caches.",
            "Future npm installs will re-download packages from the internet."),
        new(CacheTarget.Developer, CacheKind.DevGradle,
            "Gradle caches",
            "Downloaded dependencies and build caches under .gradle\\caches.",
            "Future Gradle/Android builds will re-download dependencies from the internet."),
        new(CacheTarget.Developer, CacheKind.DevMaven,
            "Maven repository",
            "Cached Maven artifacts under .m2\\repository.",
            "Future Maven builds will re-download dependencies from the internet."),
        new(CacheTarget.Developer, CacheKind.DevPip,
            "pip cache",
            "Python wheel and HTTP download cache under AppData\\Local\\pip\\Cache.",
            "Future pip installs will re-download packages from the internet.")
    ];

    private readonly Dictionary<CacheKind, CheckBox> choices = [];
    private CacheTarget activeTarget = CacheTarget.Antigravity;
    private ScanResult scan = new([], []);
    private bool hasScan;
    private bool isBusy;
    private bool isUpdating;
    private bool updateCheckStarted;
    private ReleaseInfo? availableUpdate;
    private CancellationTokenSource? activeCts;

    public MainWindow()
    {
        InitializeComponent();
        if (AppWindow.Presenter is OverlappedPresenter presenter)
            presenter.Maximize();
        RefreshDriveSpace();
        ApplyTargetCopy();
        RenderScan();
        Root.Loaded += (_, _) =>
        {
            if (updateCheckStarted) return;
            updateCheckStarted = true;
            _ = CheckForUpdatesOnStartupAsync();
        };
    }

    private async Task CheckForUpdatesOnStartupAsync()
    {
        var result = await UpdateChecker.CheckForUpdateAsync();
        if (!result.IsUpdateAvailable || result.LatestRelease is null)
            return;

        availableUpdate = result.LatestRelease;
        UpdateBanner.Severity = InfoBarSeverity.Informational;
        UpdateBanner.Title = $"CacheCare {result.LatestRelease.TagName} is available";
        UpdateBanner.Message = $"You are running v{result.CurrentVersion.ToString(3)}. Update to get the latest fixes and features.";
        if (Uri.TryCreate(result.LatestRelease.ReleaseNotesUrl, UriKind.Absolute, out var notesUri))
            ReleaseNotesLink.NavigateUri = notesUri;
        UpdateProgressBar.Visibility = Visibility.Collapsed;
        UpdateNowButton.IsEnabled = !isBusy && !isUpdating;
        UpdateBanner.IsOpen = true;
    }

    private async void UpdateNowClicked(object sender, RoutedEventArgs e)
    {
        if (availableUpdate is null || isBusy || isUpdating)
            return;

        isUpdating = true;
        UpdateNowButton.IsEnabled = false;
        UpdateBanner.IsClosable = false;
        UpdateBanner.Severity = InfoBarSeverity.Informational;
        UpdateBanner.Title = $"Downloading {availableUpdate.TagName}...";
        UpdateBanner.Message = "Verifying release checksum and downloading installer.";
        UpdateProgressBar.Visibility = Visibility.Visible;
        UpdateProgressBar.IsIndeterminate = true;

        var progress = new Progress<DownloadProgress>(p =>
        {
            if (p.Percent.HasValue)
            {
                UpdateProgressBar.IsIndeterminate = false;
                UpdateProgressBar.Value = p.Percent.Value;
                UpdateBanner.Message = $"Downloaded {FormatSize(p.BytesDownloaded)} of {FormatSize(p.TotalBytes ?? 0)} ({p.Percent.Value:0}%)";
            }
            else
            {
                UpdateProgressBar.IsIndeterminate = true;
                UpdateBanner.Message = $"Downloaded {FormatSize(p.BytesDownloaded)}...";
            }
        });

        try
        {
            var download = await UpdateChecker.DownloadAndVerifyInstallerAsync(availableUpdate, progress);
            if (!download.Success || string.IsNullOrEmpty(download.InstallerPath))
            {
                UpdateProgressBar.Visibility = Visibility.Collapsed;
                UpdateBanner.Severity = InfoBarSeverity.Error;
                UpdateBanner.Title = "Update failed";
                UpdateBanner.Message = download.ErrorMessage ?? "Could not verify the update. Please download manually from GitHub Releases.";
                UpdateBanner.IsClosable = true;
                isUpdating = false;
                UpdateNowButton.IsEnabled = !isBusy;
                return;
            }

            UpdateProgressBar.IsIndeterminate = false;
            UpdateProgressBar.Value = 100;
            UpdateBanner.Title = "Launching installer...";
            UpdateBanner.Message = "Checksum verified. CacheCare will close to finish upgrading.";
            UpdateChecker.LaunchInstaller(download.InstallerPath);
            Application.Current.Exit();
        }
        catch (Exception ex) when (ex is InvalidOperationException or System.ComponentModel.Win32Exception or IOException)
        {
            UpdateProgressBar.Visibility = Visibility.Collapsed;
            UpdateBanner.Severity = InfoBarSeverity.Error;
            UpdateBanner.Title = "Could not launch installer";
            UpdateBanner.Message = $"{ex.Message} Please download manually from GitHub Releases.";
            UpdateBanner.IsClosable = true;
            isUpdating = false;
            UpdateNowButton.IsEnabled = !isBusy;
        }
    }

    private void RefreshDriveSpace(long? freedBytesDelta = null)
    {
        try
        {
            var info = CacheScanner.GetDriveSpace("C");
            DriveFreeText.Text = $"{FormatSize(info.FreeBytes)} free";
            DriveSpaceBar.Value = info.UsedPercent;
            DriveSpaceSummary.Text = $"{FormatSize(info.UsedBytes)} used of {FormatSize(info.TotalBytes)} ({info.UsedPercent:0.#}%)";

            if (freedBytesDelta.HasValue)
            {
                DriveSpaceFreed.Visibility = Visibility.Visible;
                DriveSpaceFreed.Text = freedBytesDelta.Value > 0
                    ? $"+{FormatSize(freedBytesDelta.Value)} freed in last cleanup"
                    : "Drive free space refreshed";
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        {
            DriveFreeText.Text = "—";
            DriveSpaceSummary.Text = "Unable to read C: drive space.";
        }
    }

    private void TargetChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (sender.SelectedItem is null)
            return;

        CacheTarget nextTarget = sender.SelectedItem == CodexTab ? CacheTarget.Codex
            : sender.SelectedItem == SystemTab ? CacheTarget.System
            : sender.SelectedItem == DeveloperTab ? CacheTarget.Developer
            : CacheTarget.Antigravity;

        if (nextTarget == activeTarget)
            return;

        activeTarget = nextTarget;
        ResetScanState($"Scan {TargetName(activeTarget)} cache to see available files and sizes.");
        ApplyTargetCopy();
        RenderScan();
        ShowStatus("Ready to scan", $"Scan {TargetName(activeTarget)} cache to see available files and sizes.");
    }

    private void ResetScanState(string fileCountText)
    {
        scan = new([], []);
        hasScan = false;
        ScanButton.Content = "Scan cache";
        Total.Text = "—";
        FileCount.Text = fileCountText;
    }

    private void ApplyTargetCopy()
    {
        switch (activeTarget)
        {
            case CacheTarget.Antigravity:
                HeaderTitle.Text = "Antigravity Cache Care";
                Subtitle.Text = "Find rebuildable Antigravity caches and optional caution items to clear.";
                ProtectedData.Text = "Conversations, brain artifacts, knowledge, plugin data, plugin binaries, User settings, Local Storage, Session Storage, Network, Cookies, Service Worker, and MCP configuration are outside cleanup scope.";
                break;
            case CacheTarget.Codex:
                HeaderTitle.Text = "Codex Cache Care";
                Subtitle.Text = "Find rebuildable Codex files and choose what to clear.";
                ProtectedData.Text = "Chats, credentials, settings, browser storage, plugins, and project files are outside cleanup scope.";
                break;
            case CacheTarget.System:
                HeaderTitle.Text = "System & Temp Care";
                Subtitle.Text = "Clean Windows temporary files, crash dumps, error reports, and C:/D: Recycle Bin.";
                ProtectedData.Text = "Docker / WSL images, Downloads, personal folders, and locked in-use system files are never deleted. System locations requiring admin run on a best-effort basis.";
                break;
            case CacheTarget.Developer:
                HeaderTitle.Text = "Dev Caches Care";
                Subtitle.Text = "Inspect and clear rebuildable NuGet, npm, Gradle, Maven, and pip package caches.";
                ProtectedData.Text = "Project source code, installed SDKs, Docker / WSL volumes, and Downloads are outside cleanup scope. Cleared packages re-download on next build.";
                break;
        }
    }

    private static string TargetName(CacheTarget target) => target switch
    {
        CacheTarget.Antigravity => "Antigravity",
        CacheTarget.Codex => "Codex",
        CacheTarget.System => "System & Temp",
        CacheTarget.Developer => "Dev Caches",
        _ => "Cache"
    };

    private void LayoutChanged(object sender, SizeChangedEventArgs e)
    {
        bool wide = e.NewSize.Width >= 960;
        SideColumn.Width = new GridLength(wide ? 340 : 0);
        Dashboard.ColumnSpacing = wide ? 24 : 0;
        Dashboard.RowSpacing = wide ? 0 : 16;
        Grid.SetRow(Overview, wide ? 0 : 1);
        Grid.SetColumn(Overview, wide ? 1 : 0);
    }

    private static ScanResult ScanCache(
        CacheTarget target,
        IProgress<OperationProgress> progress,
        CancellationToken cancellationToken)
    {
        string roaming = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
        string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        string userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        string temp = Path.GetTempPath();

        switch (target)
        {
            case CacheTarget.Antigravity:
                return CacheScanner.ScanAntigravity(
                    Path.Combine(roaming, "Antigravity"),
                    Path.Combine(userProfile, ".gemini", "antigravity"),
                    progress, cancellationToken);

            case CacheTarget.Codex:
                string? configuredHome = Environment.GetEnvironmentVariable("CODEX_HOME");
                string home = string.IsNullOrWhiteSpace(configuredHome)
                    ? Path.Combine(userProfile, ".codex")
                    : Path.GetFullPath(configuredHome);
                return CacheScanner.ScanCodex(home,
                    [
                        Path.Combine(roaming, "Codex"),
                        Path.Combine(local, "Packages", "OpenAI.Codex_2p2nqsd0c76g0",
                            "LocalCache", "Roaming", "Codex")
                    ],
                    progress, cancellationToken);

            case CacheTarget.System:
                return CacheScanner.ScanSystem(
                    [
                        (CacheKind.SystemUserTemp, temp),
                        (CacheKind.SystemWindowsTemp, @"C:\Windows\Temp"),
                        (CacheKind.SystemWindowsUpdate, @"C:\Windows\SoftwareDistribution\Download"),
                        (CacheKind.SystemCrashAndWer, Path.Combine(local, "CrashDumps")),
                        (CacheKind.SystemCrashAndWer, @"C:\Windows\Minidump"),
                        (CacheKind.SystemCrashAndWer, @"C:\ProgramData\Microsoft\Windows\WER")
                    ],
                    includeRecycleBin: true, progress, cancellationToken);

            case CacheTarget.Developer:
                return CacheScanner.ScanDeveloper(
                    [
                        (CacheKind.DevNuGet, Path.Combine(userProfile, ".nuget", "packages")),
                        (CacheKind.DevNuGet, Path.Combine(local, "NuGet", "v3-cache")),
                        (CacheKind.DevNuGet, Path.Combine(temp, "NuGetScratch")),
                        (CacheKind.DevNpm, Path.Combine(local, "npm-cache")),
                        (CacheKind.DevNpm, Path.Combine(roaming, "npm-cache")),
                        (CacheKind.DevGradle, Path.Combine(userProfile, ".gradle", "caches")),
                        (CacheKind.DevMaven, Path.Combine(userProfile, ".m2", "repository")),
                        (CacheKind.DevPip, Path.Combine(local, "pip", "Cache"))
                    ],
                    progress, cancellationToken);

            default:
                return new ScanResult([], []);
        }
    }

    private Progress<OperationProgress> CreateProgressReporter() => new(p =>
    {
        if (p.TotalItems > 0)
        {
            OperationBar.IsIndeterminate = false;
            OperationBar.Maximum = p.TotalItems;
            OperationBar.Value = Math.Min(p.ProcessedItems, p.TotalItems);
            ProgressText.Text = $"{p.Phase}... {p.ProcessedItems:N0} / {p.TotalItems:N0} files · {FormatSize(p.BytesProcessed)}";
        }
        else
        {
            OperationBar.IsIndeterminate = true;
            ProgressText.Text = $"{p.Phase}... {p.ProcessedItems:N0} files found · {FormatSize(p.BytesProcessed)}";
        }
    });

    private async void ScanClicked(object sender, RoutedEventArgs e)
    {
        var target = activeTarget;
        using var cts = new CancellationTokenSource();
        activeCts = cts;
        var progress = CreateProgressReporter();

        SetBusy(true, $"Scanning {TargetName(target)}...");
        ShowStatus("Scanning cache", $"Reading file metadata in known {TargetName(target)} locations.");
        try
        {
            scan = await Task.Run(() => ScanCache(target, progress, cts.Token), cts.Token);
            hasScan = true;
            ScanButton.Content = "Scan again";
            long totalBytes = scan.Files.Sum(file => file.Bytes) + (scan.RecycleBin?.Bytes ?? 0);
            long totalCount = scan.Files.Count + (scan.RecycleBin?.ItemCount ?? 0);
            Total.Text = FormatSize(totalBytes);
            FileCount.Text = $"{totalCount:N0} items available for review";
            RenderScan();
            ShowStatus(scan.Skipped.Count == 0 ? "Scan complete" : "Scan completed with skips",
                scan.Skipped.Count == 0 ? "Select categories to clear or click View files to inspect items."
                    : $"{scan.Skipped.Count:N0} linked or inaccessible paths were skipped.",
                scan.Skipped.Count == 0 ? InfoBarSeverity.Success : InfoBarSeverity.Warning);
        }
        catch (OperationCanceledException)
        {
            ResetScanState("Scan cancelled. Run a scan again to calculate cache size.");
            RenderScan();
            ShowStatus("Scan cancelled", "No files were modified.", InfoBarSeverity.Informational);
        }
        catch (Exception ex) when (ex is ArgumentException or IOException or UnauthorizedAccessException or NotSupportedException)
        {
            ResetScanState("Scan unavailable");
            RenderScan();
            ShowStatus("Scan failed", ex.Message, InfoBarSeverity.Error);
        }
        finally
        {
            activeCts = null;
            SetBusy(false);
        }
    }

    private void CancelClicked(object sender, RoutedEventArgs e)
    {
        CancelButton.IsEnabled = false;
        ProgressText.Text = "Cancelling...";
        activeCts?.Cancel();
    }

    private (long Count, long Bytes) CategoryStats(CacheKind kind)
    {
        if (kind == CacheKind.SystemRecycleBin)
            return scan.RecycleBin is { } rb ? (rb.ItemCount, rb.Bytes) : (0, 0);

        long count = 0;
        long bytes = 0;
        foreach (var f in scan.Files)
        {
            if (f.Kind == kind)
            {
                count++;
                bytes += f.Bytes;
            }
        }
        return (count, bytes);
    }

    private void RenderScan()
    {
        Categories.Children.Clear();
        choices.Clear();

        foreach (var group in groups.Where(g => g.Target == activeTarget))
        {
            var (count, bytes) = CategoryStats(group.Kind);
            string size = FormatSize(bytes);

            var titleRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            titleRow.Children.Add(new TextBlock
            {
                Text = group.Title,
                FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                VerticalAlignment = VerticalAlignment.Center
            });
            if (group.IsCaution)
            {
                titleRow.Children.Add(new Border
                {
                    CornerRadius = new CornerRadius(4),
                    Padding = new Thickness(6, 1, 6, 2),
                    Background = new SolidColorBrush(Color.FromArgb(40, 217, 119, 6)),
                    Child = new TextBlock
                    {
                        Text = "Caution",
                        FontSize = 11,
                        FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                        Foreground = new SolidColorBrush(Color.FromArgb(255, 180, 83, 9))
                    }
                });
            }

            var description = new TextBlock
            {
                Text = group.Description,
                TextWrapping = TextWrapping.Wrap,
                Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"]
            };
            var label = new StackPanel { Spacing = 3 };
            label.Children.Add(titleRow);
            label.Children.Add(description);

            var check = new CheckBox
            {
                Content = label,
                IsEnabled = count > 0,
                IsChecked = false,
                Padding = new Thickness(12, 6, 0, 6)
            };
            AutomationProperties.SetName(check, $"{group.Title}{(group.IsCaution ? " (caution)" : "")}, {count} items, {size}");
            AutomationProperties.SetHelpText(check, group.Description);
            check.Checked += (_, _) => UpdateSelection();
            check.Unchecked += (_, _) => UpdateSelection();
            choices.Add(group.Kind, check);

            var inspectButton = new Button
            {
                Content = "View files",
                IsEnabled = hasScan && count > 0,
                VerticalAlignment = VerticalAlignment.Center
            };
            AutomationProperties.SetName(inspectButton, $"View files in {group.Title}");
            var capturedGroup = group;
            inspectButton.Click += async (_, _) => await ShowCategoryFilesAsync(capturedGroup);

            var amount = new TextBlock
            {
                Text = hasScan ? size : "—",
                HorizontalAlignment = HorizontalAlignment.Right,
                Style = (Style)Root.Resources["CategorySizeStyle"]
            };
            var countText = new TextBlock
            {
                Text = hasScan ? $"{count:N0} {(count == 1 ? "item" : "items")}" : "",
                HorizontalAlignment = HorizontalAlignment.Right,
                Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"]
            };
            var metrics = new StackPanel
            {
                VerticalAlignment = VerticalAlignment.Center,
                Spacing = 2,
                MinWidth = 88
            };
            metrics.Children.Add(amount);
            metrics.Children.Add(countText);

            var row = new Grid { ColumnSpacing = 12 };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.Children.Add(check);
            Grid.SetColumn(inspectButton, 1);
            row.Children.Add(inspectButton);
            Grid.SetColumn(metrics, 2);
            row.Children.Add(metrics);

            Categories.Children.Add(new Border
            {
                Style = (Style)Root.Resources["CategoryRowStyle"],
                Child = row
            });
        }

        UpdateSelection();
    }

    private async Task ShowCategoryFilesAsync(CategoryDescriptor group)
    {
        if (isBusy) return;

        var content = new StackPanel { Spacing = 10, MinWidth = 620 };
        if (group.IsCaution)
        {
            content.Children.Add(new InfoBar
            {
                IsOpen = true,
                IsClosable = false,
                Severity = InfoBarSeverity.Warning,
                Title = "Caution",
                Message = group.Warning
            });
        }

        if (group.Kind == CacheKind.SystemRecycleBin)
        {
            var rb = scan.RecycleBin ?? new RecycleBinStats(0, 0);
            content.Children.Add(new TextBlock
            {
                Text = $"{rb.ItemCount:N0} items · {FormatSize(rb.Bytes)} across C: and D: drives.",
                Style = (Style)Root.Resources["CategorySizeStyle"]
            });
            content.Children.Add(new TextBlock
            {
                Text = "Recycle Bin items are managed by Windows Shell. Open Recycle Bin in File Explorer if you want to inspect or restore individual items before emptying.",
                TextWrapping = TextWrapping.Wrap
            });
        }
        else
        {
            var rows = await Task.Run(() => scan.Files
                .Where(f => f.Kind == group.Kind)
                .OrderByDescending(f => f.Bytes)
                .Select(f => new ReviewRow(
                    f.Path,
                    FormatSize(f.Bytes),
                    f.Modified.ToLocalTime().ToString("yyyy-MM-dd HH:mm"),
                    f.Bytes))
                .ToList());

            long totalBytes = rows.Sum(r => r.Bytes);
            var summaryText = new TextBlock
            {
                Text = $"{rows.Count:N0} files · {FormatSize(totalBytes)} (read-only, sorted largest first)",
                Style = (Style)Root.Resources["CategorySizeStyle"]
            };
            content.Children.Add(summaryText);

            var searchBox = new TextBox
            {
                PlaceholderText = "Filter by file path or name..."
            };
            AutomationProperties.SetName(searchBox, "Filter files by path or name");
            content.Children.Add(searchBox);

            var listView = new ListView
            {
                Height = 380,
                SelectionMode = ListViewSelectionMode.None,
                ItemsSource = rows,
                ItemTemplate = CreateReviewItemTemplate()
            };
            content.Children.Add(listView);

            searchBox.TextChanged += (_, _) =>
            {
                string query = searchBox.Text.Trim();
                if (string.IsNullOrEmpty(query))
                {
                    listView.ItemsSource = rows;
                    summaryText.Text = $"{rows.Count:N0} files · {FormatSize(totalBytes)} (read-only, sorted largest first)";
                    return;
                }

                var filtered = rows.Where(r => r.DisplayPath.Contains(query, StringComparison.OrdinalIgnoreCase)).ToList();
                listView.ItemsSource = filtered;
                summaryText.Text = $"Showing {filtered.Count:N0} of {rows.Count:N0} files · {FormatSize(filtered.Sum(r => r.Bytes))}";
            };
        }

        var dialog = new ContentDialog
        {
            XamlRoot = Root.XamlRoot,
            Title = $"{group.Title} — Files",
            Content = content,
            CloseButtonText = "Close",
            DefaultButton = ContentDialogButton.Close
        };
        await dialog.ShowAsync();
    }

    private static DataTemplate CreateReviewItemTemplate()
    {
        const string xaml = """
            <DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
                <Grid ColumnDefinitions="*,Auto,Auto" ColumnSpacing="12" Padding="0,4">
                    <TextBlock Text="{Binding DisplayPath}" TextTrimming="CharacterEllipsis"
                               ToolTipService.ToolTip="{Binding DisplayPath}" />
                    <TextBlock Grid.Column="1" Text="{Binding ModifiedText}"
                               Opacity="0.7" FontSize="12" VerticalAlignment="Center" />
                    <TextBlock Grid.Column="2" Text="{Binding SizeText}"
                               FontWeight="SemiBold" MinWidth="74" TextAlignment="Right" VerticalAlignment="Center" />
                </Grid>
            </DataTemplate>
            """;
        return (DataTemplate)Microsoft.UI.Xaml.Markup.XamlReader.Load(xaml);
    }

    private CacheFile[] SelectedFiles() =>
        scan.Files.Where(file => choices.TryGetValue(file.Kind, out var check) && check.IsChecked == true).ToArray();

    private bool IsRecycleBinSelected() =>
        choices.TryGetValue(CacheKind.SystemRecycleBin, out var check) && check.IsChecked == true &&
        (scan.RecycleBin?.ItemCount ?? 0) > 0;

    private void UpdateSelection()
    {
        var selectedFiles = SelectedFiles();
        bool recycleSelected = IsRecycleBinSelected();
        long count = selectedFiles.Length + (recycleSelected ? scan.RecycleBin!.ItemCount : 0);
        long bytes = selectedFiles.Sum(f => f.Bytes) + (recycleSelected ? scan.RecycleBin!.Bytes : 0);

        Selection.Text = count == 0 && !recycleSelected
            ? "No items selected"
            : $"{count:N0} items selected · {FormatSize(bytes)}";
        ReviewButton.IsEnabled = !isBusy && (selectedFiles.Length > 0 || recycleSelected);
    }

    private async void ReviewClicked(object sender, RoutedEventArgs e)
    {
        var files = SelectedFiles();
        bool emptyRecycleBin = IsRecycleBinSelected();
        if (files.Length == 0 && !emptyRecycleBin)
            return;

        var target = activeTarget;
        var selectedGroups = groups
            .Where(g => g.Target == target && choices.TryGetValue(g.Kind, out var cb) && cb.IsChecked == true)
            .ToArray();

        SetBusy(true);
        try
        {
            var summary = new StackPanel { Spacing = 10, MaxWidth = 520 };
            var logo = new Image
            {
                Width = 40, Height = 40, HorizontalAlignment = HorizontalAlignment.Left,
                Source = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri("ms-appx:///Assets/CacheCare.png"))
            };
            AutomationProperties.SetName(logo, "CacheCare logo");
            summary.Children.Add(logo);

            foreach (var group in selectedGroups)
            {
                var (count, bytes) = CategoryStats(group.Kind);
                if (count == 0) continue;

                var itemPanel = new StackPanel { Spacing = 2 };
                itemPanel.Children.Add(new TextBlock
                {
                    Text = $"{(group.IsCaution ? "[CAUTION] " : "")}{group.Title} · {count:N0} items · {FormatSize(bytes)}",
                    FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                    TextWrapping = TextWrapping.Wrap
                });
                itemPanel.Children.Add(new TextBlock
                {
                    Text = group.Warning,
                    TextWrapping = TextWrapping.Wrap,
                    Foreground = group.IsCaution
                        ? new SolidColorBrush(Color.FromArgb(255, 180, 83, 9))
                        : (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"]
                });
                summary.Children.Add(itemPanel);
            }

            string targetNote = target switch
            {
                CacheTarget.Antigravity => "This permanently deletes the selected items. Close Antigravity before clearing.",
                CacheTarget.Codex => "This permanently deletes the selected items. Close Codex and any Codex CLI sessions before clearing.",
                CacheTarget.System => "This permanently deletes the selected items. Locked or protected system files will be skipped safely.",
                CacheTarget.Developer => "This permanently deletes the selected package caches. Locked files will be skipped safely.",
                _ => "This permanently deletes the selected items."
            };
            summary.Children.Add(new InfoBar
            {
                IsOpen = true,
                IsClosable = false,
                Severity = selectedGroups.Any(g => g.IsCaution) ? InfoBarSeverity.Warning : InfoBarSeverity.Informational,
                Message = targetNote
            });

            var dialog = new ContentDialog
            {
                XamlRoot = Root.XamlRoot,
                Title = $"Clear selected {TargetName(target)} items?",
                Content = new ScrollViewer { MaxHeight = 420, Content = summary },
                PrimaryButtonText = "Clear selected",
                CloseButtonText = "Cancel",
                DefaultButton = ContentDialogButton.Close
            };
            if (await dialog.ShowAsync() != ContentDialogResult.Primary)
                return;

            long freeBefore = 0;
            try { freeBefore = CacheScanner.GetDriveSpace("C").FreeBytes; } catch { }

            using var cts = new CancellationTokenSource();
            activeCts = cts;
            var progress = CreateProgressReporter();
            ProgressPanel.Visibility = Visibility.Visible;
            OperationBar.IsIndeterminate = true;
            CancelButton.IsEnabled = true;
            ProgressText.Text = $"Cleaning {TargetName(target)}...";
            ShowStatus("Clearing cache", $"Removing selected {TargetName(target)} items.");

            var outcome = await Task.Run(
                () => CacheScanner.DeleteBatch(target, files, emptyRecycleBin, progress, cts.Token));

            if (outcome.TargetRunning)
            {
                ShowStatus($"{TargetName(target)} is still running",
                    target == CacheTarget.Antigravity
                        ? "Exit Antigravity, then try again."
                        : "Exit Codex and any Codex CLI sessions, then try again.",
                    InfoBarSeverity.Warning);
                return;
            }

            long? delta = null;
            try
            {
                long freeAfter = CacheScanner.GetDriveSpace("C").FreeBytes;
                delta = freeAfter - freeBefore;
            }
            catch { }
            RefreshDriveSpace(delta);

            ResetScanState("Scan again to check remaining cache.");
            RenderScan();

            string title = outcome.Cancelled
                ? $"Cancelled · {outcome.RemovedFiles:N0} files removed ({FormatSize(outcome.RemovedBytes)})"
                : $"{outcome.RemovedFiles:N0} files removed · {FormatSize(outcome.RemovedBytes)}";
            var details = new List<string>();
            if (outcome.RecycleBinEmptied) details.Add("Recycle Bin (C: & D:) emptied");
            if (outcome.PrunedDirectories > 0) details.Add($"{outcome.PrunedDirectories:N0} empty folders removed");
            if (outcome.SkippedFiles > 0) details.Add($"{outcome.SkippedFiles:N0} files ({FormatSize(outcome.SkippedBytes)}) skipped (locked, changed, or protected)");
            if (details.Count == 0) details.Add("Cleanup finished.");

            ShowStatus(title, string.Join(" · ", details),
                outcome.SkippedFiles > 0 || outcome.Cancelled ? InfoBarSeverity.Warning : InfoBarSeverity.Success);
        }
        finally
        {
            activeCts = null;
            SetBusy(false);
        }
    }

    private void SetBusy(bool busy, string? progressLabel = null)
    {
        isBusy = busy;
        ScanButton.IsEnabled = !busy;
        TargetSelector.IsEnabled = !busy;
        Categories.IsHitTestVisible = !busy;
        UpdateNowButton.IsEnabled = !busy && !isUpdating && availableUpdate is not null;
        if (busy && progressLabel is not null)
        {
            ProgressPanel.Visibility = Visibility.Visible;
            ProgressText.Text = progressLabel;
            OperationBar.IsIndeterminate = true;
            CancelButton.IsEnabled = activeCts is not null;
        }
        else if (!busy)
        {
            ProgressPanel.Visibility = Visibility.Collapsed;
            CancelButton.IsEnabled = false;
        }
        UpdateSelection();
    }

    private void ShowStatus(string title, string message, InfoBarSeverity severity = InfoBarSeverity.Informational)
    {
        Status.Title = title;
        Status.Message = message;
        Status.Severity = severity;
    }

    private static string FormatSize(long bytes)
    {
        if (bytes < 1024) return $"{bytes:N0} B";
        if (bytes < 1024L * 1024) return $"{bytes / 1024d:0.#} KB";
        if (bytes < 1024L * 1024 * 1024) return $"{bytes / (1024d * 1024):0.#} MB";
        return $"{bytes / (1024d * 1024 * 1024):0.#} GB";
    }
}

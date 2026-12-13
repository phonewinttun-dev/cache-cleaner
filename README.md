# CacheCare

A WinUI 3 utility focused on inspecting and clearing selected rebuildable Antigravity and Codex caches on Windows. This is an alternative fork of **Ko Sann Lynn Htun**'s [codex-cache-cleaner](https://github.com/sannlynnhtun-coding/codex-cache-cleaner).

## Run

Download **CacheCare-Setup-x64.exe** from the [latest release](https://github.com/phonewinttun-dev/cache-cleaner/releases/latest). The installer is for Windows 10 22H2 or later on x64 and installs for the current user. It includes the .NET and Windows App SDK runtimes and adds a Start menu shortcut (with an optional Desktop shortcut). The app opens maximized on **Antigravity** by default, lets you switch to **Codex**, and stacks the dashboard into one column in a narrow window.

1. Choose **Antigravity** (default) or **Codex**, then select **Scan cache** to see the file count and size by category.
2. Select the categories to clear and choose **Review cleanup**.
3. Exit the selected application (Antigravity, or Codex Desktop and any Codex CLI sessions), then confirm **Clear cache**. Cleanup permanently deletes the selected files. Run another scan to see what remains.

## Cleanup scope

### Antigravity (Primary)

- **Desktop cache** looks for `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache`, `DawnWebGPUCache`, and `.old-YYYYMMDD-HHmmss-fff` backups under `%APPDATA%\Antigravity`.
- **App & extension cache** looks for `CachedData`, `CachedExtensionVSIXs`, and `logs` under `%APPDATA%\Antigravity`.
- **Agent runtime cache** looks for `cache`, `crashes`, and `browser_recordings` under `%USERPROFILE%\.gemini\antigravity`.

Conversations, brain artifacts, knowledge, settings, browser storage, and MCP configuration (`mcp_config.json`) are outside this scope.

### Codex (Secondary)

- **Desktop cache** looks for `Cache`, `Code Cache`, `GPUCache`, `DawnGraphiteCache` and `DawnWebGPUCache` under the Codex roaming profile, including the observed Microsoft Store profile.
- **Previous cache copies** looks for those same directories with the timestamp suffix `.old-YYYYMMDD-HHmmss-fff`.
- **Model catalog** looks for `models_cache.json` under `CODEX_HOME` or the default `.codex` directory.

Chats, credentials, settings, browser storage, plugins and project files are outside this scope. The cleaner skips linked paths, checks file metadata again before deletion, and reports files it could not remove. Reported sizes are logical file sizes.

## Build from source

From the repository root, use the .NET 10 SDK on Windows.

```powershell
dotnet run --project CacheScanner.Check
dotnet publish CodexCacheCare -c Release -o portable
```

To build the installer, run the Inno Setup 6 compiler (6.3 or later) after publishing.

```powershell
ISCC.exe scripts\installer.iss
```

The project uses the reference Markdown Viewer app's Windows App SDK version, Mica backdrop and native WinUI control styling.

Originally created by **Ko Sann Lynn Htun** ([codex-cache-cleaner](https://github.com/sannlynnhtun-coding/codex-cache-cleaner)). CacheCare is an independent utility.

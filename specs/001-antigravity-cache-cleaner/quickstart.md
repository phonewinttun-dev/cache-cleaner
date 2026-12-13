# Quickstart & Validation Guide: Antigravity-Focused Dual-Target Cache Cleaner

## Prerequisites
- Windows 10 22H2+ (x64)
- .NET 10 SDK (`10.0.100` per `global.json`)

## Automated Verification
Run the standalone scanner verification suite (uses isolated temp directories, safe to run anytime):

```powershell
dotnet run --project CacheScanner.Check
```

Expected outcome:
- Outputs `Cache scanner checks passed.` with exit code `0`.
- Verifies Antigravity desktop, app/extension, and agent runtime cache scanning.
- Verifies protected Antigravity paths (`conversations`, `brain`, `knowledge`, `User`, `Local Storage`, `mcp_config.json`) are excluded.
- Verifies Codex scanning, TOCTOU modified-file rejection, and safe deletion remain intact.

Build the WinUI 3 application:

```powershell
dotnet build CodexCacheCare
```

Expected outcome:
- Build succeeds with 0 errors.

## Manual End-to-End Validation
1. **Default Antigravity Focus**: Launch `CodexCacheCare`. Verify **Antigravity** is selected by default in the target selector and its 3 cache categories are shown.
2. **Antigravity Scan & Process Guard**: Click **Scan cache** while Antigravity is running, select a category, click **Review cleanup** → **Clear cache**. Verify cleanup is blocked with a warning that Antigravity is still running.
3. **Dual-Target Switch**: Switch the target selector to **Codex**, click **Scan cache**, and verify Codex's 3 categories (`Desktop cache`, `Previous cache copies`, `Model catalog`) appear cleanly without mixing Antigravity results.

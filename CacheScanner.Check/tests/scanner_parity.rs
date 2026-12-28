use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use codex_cache_care::models::{
    filter_sorted_indices, sort_category_files_largest_first, CacheFile, CacheKind,
};
use codex_cache_care::scanner::{scan_antigravity, scan_codex, scan_developer, scan_system};

struct TempFixture {
    root: PathBuf,
}

impl TempFixture {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "CacheCareTest-{prefix}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create temp fixture root");
        Self { root }
    }

    fn put(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, "fixture-content").expect("write fixture file");
        path
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn codex_scan_matches_only_known_caches_and_excludes_protected_data() {
    let fx = TempFixture::new("codex");
    let active = fx.put("profile/Cache/Cache_Data/entry");
    let backup = fx.put("profile/GPUCache.old-20261106-144620-984/entry");
    let model = fx.put("home/models_cache.json");
    let _session = fx.put("home/sessions/chat.jsonl");
    let _settings = fx.put("profile/Local Storage/entry");
    let _unknown = fx.put("profile/GPUCache.old-unknown/entry");

    let scan = scan_codex(
        &[fx.root.join("home")],
        &[fx.root.join("profile")],
        None,
        None,
    )
    .expect("codex scan succeeds");

    assert_eq!(scan.files.len(), 3);
    assert!(scan.skipped.is_empty());
    assert!(scan
        .files
        .iter()
        .any(|f| f.kind == CacheKind::Desktop && f.path == active));
    assert!(scan
        .files
        .iter()
        .any(|f| f.kind == CacheKind::Backups && f.path == backup));
    assert!(scan
        .files
        .iter()
        .any(|f| f.kind == CacheKind::Models && f.path == model));
}

#[test]
fn antigravity_scan_discovers_all_categories_and_excludes_protected_files() {
    let fx = TempFixture::new("agy");
    let _ = fx.put("agy-profile/Cache/Cache_Data/entry");
    let _ = fx.put("agy-profile/GPUCache.old-20261106-144620-984/entry");
    let _ = fx.put("agy-profile/GrShaderCache/shader.bin");
    let _ = fx.put("agy-profile/ShaderCache/shader2.bin");
    let _ = fx.put("agy-profile/Partitions/hub-1/Cache/item.bin");
    let _ = fx.put("agy-profile/Partitions/hub-1/Code Cache/js.bin");
    let _ = fx.put("agy-profile/Partitions/hub-1/GPUCache/gpu.bin");
    let _ = fx.put("agy-profile/Partitions/hub-1/DawnWebGPUCache/d1.bin");
    let _ = fx.put("agy-profile/Partitions/hub-1/DawnGraphiteCache/d2.bin");
    let _ = fx.put("agy-profile/Partitions/hub-1/Shared Dictionary/dict.bin");
    let indexed_db = fx.put("agy-profile/Partitions/hub-1/IndexedDB/db.sqlite");

    let _ = fx.put("agy-profile/CachedData/v8.bin");
    let _ = fx.put("agy-profile/CachedExtensionVSIXs/ext.vsix");
    let _ = fx.put("agy-profile/logs/main.log");
    let _ = fx.put("agy-profile/Crashpad/report.dmp");

    let _ = fx.put("agy-home/cache/item.bin");
    let _ = fx.put("agy-home/crashes/dump.dmp");
    let _ = fx.put("agy-home/browser_recordings/rec.bin");
    let _ = fx.put("agy-home/log/agent.log");
    let worktree = fx.put("agy-home/worktrees/demo-repo/file.rs");

    let protected = vec![
        fx.put("agy-profile/User/settings.json"),
        fx.put("agy-profile/Local Storage/entry"),
        fx.put("agy-profile/Session Storage/entry"),
        fx.put("agy-profile/Network/Cookies"),
        fx.put("agy-profile/Partitions/hub-1/Local Storage/ls.bin"),
        fx.put("agy-profile/Partitions/hub-1/Session Storage/ss.bin"),
        fx.put("agy-profile/Partitions/hub-1/Cookies/cookie.bin"),
        fx.put("agy-profile/Partitions/hub-1/Service Worker/sw.bin"),
        fx.put("agy-home/conversations/conv.pb"),
        fx.put("agy-home/brain/plan.md"),
        fx.put("agy-home/knowledge/item.md"),
        fx.put("agy-home/plugin_data/data.bin"),
        fx.put("agy-home/mcp_config.json"),
    ];

    let scan = scan_antigravity(
        &fx.root.join("agy-profile"),
        &fx.root.join("agy-home"),
        None,
        None,
    )
    .expect("antigravity scan succeeds");

    assert_eq!(
        scan.files
            .iter()
            .filter(|f| f.kind == CacheKind::AntigravityDesktop)
            .count(),
        10
    );
    assert_eq!(
        scan.files
            .iter()
            .filter(|f| f.kind == CacheKind::AntigravityApp)
            .count(),
        4
    );
    assert_eq!(
        scan.files
            .iter()
            .filter(|f| f.kind == CacheKind::AntigravityAgent)
            .count(),
        4
    );
    assert_eq!(
        scan.files
            .iter()
            .filter(|f| f.kind == CacheKind::AntigravityWorktrees)
            .map(|f| &f.path)
            .collect::<Vec<_>>(),
        vec![&worktree]
    );
    assert_eq!(
        scan.files
            .iter()
            .filter(|f| f.kind == CacheKind::AntigravityIndexedDb)
            .map(|f| &f.path)
            .collect::<Vec<_>>(),
        vec![&indexed_db]
    );
    for p in &protected {
        assert!(
            !scan.files.iter().any(|f| &f.path == p),
            "Protected path leaked into scan: {}",
            p.display()
        );
    }
}

#[test]
fn system_and_developer_scans_handle_missing_roots_and_all_categories() {
    let fx = TempFixture::new("sysdev");
    let sys_temp = fx.put("sys-temp/a/file.tmp");
    let sys_crash = fx.put("sys-crash/app.dmp");
    let sys_scan = scan_system(
        &[
            (CacheKind::SystemUserTemp, fx.root.join("sys-temp")),
            (CacheKind::SystemWindowsTemp, fx.root.join("missing-dir")),
            (CacheKind::SystemCrashAndWer, fx.root.join("sys-crash")),
        ],
        false,
        None,
        None,
        None,
    )
    .expect("system scan succeeds");
    assert_eq!(sys_scan.files.len(), 2);
    assert!(sys_scan.files.iter().any(|f| f.path == sys_temp));
    assert!(sys_scan.files.iter().any(|f| f.path == sys_crash));

    let nuget = fx.put("dev-nuget/pkg.nupkg");
    let npm = fx.put("dev-npm/item");
    let gradle = fx.put("dev-gradle/a.jar");
    let maven = fx.put("dev-maven/demo.jar");
    let pip = fx.put("dev-pip/wheel.whl");
    let dev_scan = scan_developer(
        &[
            (CacheKind::DevNuGet, fx.root.join("dev-nuget")),
            (CacheKind::DevNpm, fx.root.join("dev-npm")),
            (CacheKind::DevGradle, fx.root.join("dev-gradle")),
            (CacheKind::DevMaven, fx.root.join("dev-maven")),
            (CacheKind::DevPip, fx.root.join("dev-pip")),
        ],
        None,
        None,
    )
    .expect("dev scan succeeds");
    assert_eq!(dev_scan.files.len(), 5);
    for expected in [nuget, npm, gradle, maven, pip] {
        assert!(dev_scan.files.iter().any(|f| f.path == expected));
    }
}

#[test]
fn view_files_sort_and_filter_25000_items_under_two_seconds() {
    let mut files = Vec::with_capacity(25_000);
    for i in 0..25_000u64 {
        files.push(CacheFile {
            kind: CacheKind::DevNuGet,
            path: Path::new(r"C:\Users\Dev\.nuget\packages")
                .join(format!("pkg-{}/lib/net8/item-{i}.dll", i % 500)),
            root_path: PathBuf::from(r"C:\Users\Dev\.nuget\packages"),
            bytes: (i * 131) % 10_000_000,
            created_filetime: 100,
            modified_filetime: 200,
        });
    }

    let start = Instant::now();
    let sorted = sort_category_files_largest_first(&files, CacheKind::DevNuGet);
    let filtered = filter_sorted_indices(&files, &sorted, "pkg-42");
    let elapsed = start.elapsed();

    assert_eq!(sorted.len(), 25_000);
    assert!(files[sorted[0]].bytes >= files[sorted[1]].bytes);
    assert!(!filtered.is_empty());
    assert!(
        elapsed.as_secs_f64() < 2.0,
        "25,000-file sort+filter took {:.3}s (>2.0s budget)",
        elapsed.as_secs_f64()
    );
}

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_cache_care::cleaner::{
    delete_batch, delete_verified_file, is_process_name_matching_target,
};
use codex_cache_care::models::{CacheKind, CacheTarget};
use codex_cache_care::scanner::{scan_developer, scan_system, ScanError};
use codex_cache_care::win_api;

struct TempFixture {
    root: PathBuf,
    junctions: Vec<PathBuf>,
}

impl TempFixture {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "CacheCareSafety-{prefix}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create temp safety root");
        Self {
            root,
            junctions: Vec::new(),
        }
    }

    fn put(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel.replace('/', "\\"));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, "safety-fixture").expect("write fixture");
        path
    }

    fn put_dir(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel.replace('/', "\\"));
        fs::create_dir_all(&path).expect("create dir");
        path
    }

    fn create_junction(&mut self, link: &Path, target: &Path) -> bool {
        let link_str = link.to_string_lossy().replace('/', "\\");
        let target_str = target.to_string_lossy().replace('/', "\\");
        let status = Command::new("cmd.exe")
            .args(["/C", "mklink", "/J", &link_str, &target_str])
            .output();
        if let Ok(out) = status {
            if out.status.success() {
                self.junctions.push(link.to_path_buf());
                return true;
            }
        }
        false
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        for j in &self.junctions {
            let _ = win_api::remove_dir_extended(j);
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn toctou_intermediate_directory_junction_swap_is_blocked() {
    let mut fx = TempFixture::new("toctou");
    let toctou_root = fx.put_dir("toctou-root");
    let sub_dir = fx.put_dir("toctou-root/sub");
    let _nested_file = fx.put("toctou-root/sub/target.tmp");
    let safe_dir = fx.put_dir("toctou-root/safe-dir");
    let safe_file = fx.put("toctou-root/safe-dir/ok.tmp");

    let external_dir = fx.put_dir("toctou-external");
    let external_file = fx.put("toctou-external/target.tmp");

    let scan = scan_system(
        &[(CacheKind::SystemUserTemp, toctou_root.clone())],
        false,
        None,
        None,
        None,
    )
    .expect("scan succeeds");
    assert_eq!(scan.files.len(), 2);

    fs::remove_dir_all(&sub_dir).expect("remove original sub dir");
    assert!(
        fx.create_junction(&sub_dir, &external_dir),
        "NTFS junction creation must succeed on Windows"
    );

    let outcome = delete_batch(CacheTarget::System, &scan.files, false, None, None, None);
    assert_eq!(outcome.removed_files, 1);
    assert_eq!(outcome.skipped_files, 1);
    assert!(
        external_file.exists(),
        "External file behind swapped junction MUST remain untouched"
    );
    assert!(!safe_file.exists(), "Legitimate sibling file should be deleted");
    assert!(!safe_dir.exists(), "Empty sibling dir should be pruned");
    assert!(sub_dir.exists(), "Swapped junction directory must never be pruned");
}

#[test]
fn snapshot_mismatch_skips_modified_file() {
    let fx = TempFixture::new("snapshot");
    let root = fx.put_dir("root");
    let file = fx.put("root/cache.bin");

    let scan = scan_system(&[(CacheKind::SystemUserTemp, root)], false, None, None, None)
        .expect("scan succeeds");
    assert_eq!(scan.files.len(), 1);

    fs::write(&file, "modified-after-scan-longer-content").expect("modify file");
    assert!(delete_verified_file(&scan.files[0]).is_err());
    assert!(file.exists());
}

#[test]
fn locked_file_is_skipped_and_bottom_up_pruning_preserves_roots() {
    let fx = TempFixture::new("locked");
    let root = fx.put_dir("sys-temp");
    let nested = fx.put("sys-temp/a/b/c/file1.tmp");
    let locked = fx.put("sys-temp/locked-dir/locked.tmp");

    let scan = scan_system(
        &[(CacheKind::SystemUserTemp, root.clone())],
        false,
        None,
        None,
        None,
    )
    .expect("scan succeeds");
    assert_eq!(scan.files.len(), 2);

    let _lock = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&locked)
        .expect("open exclusive lock");

    let outcome = delete_batch(CacheTarget::System, &scan.files, false, None, None, None);
    assert!(!outcome.target_running && !outcome.cancelled);
    assert_eq!(outcome.removed_files, 1);
    assert_eq!(outcome.skipped_files, 1);
    assert!(outcome.pruned_directories >= 3);
    assert!(!nested.exists());
    assert!(locked.exists());
    assert!(root.exists());
    assert!(!root.join("a").exists());
    assert!(root.join("locked-dir").exists());
}

#[test]
fn readonly_files_and_long_paths_over_260_chars_delete_and_prune_cleanly() {
    let fx = TempFixture::new("ro-long");
    let ro_root = fx.put_dir("ro-root");
    let ro_dir = fx.put_dir("ro-root/git-objects");
    let ro_file = fx.put("ro-root/git-objects/pack.idx");

    let file_attrs = win_api::get_file_attributes(&ro_file).expect("file attrs");
    win_api::set_file_attributes(&ro_file, file_attrs | 0x1).expect("set file readonly");
    let dir_attrs = win_api::get_file_attributes(&ro_dir).expect("dir attrs");
    win_api::set_file_attributes(&ro_dir, dir_attrs | 0x1).expect("set dir readonly");

    let ro_scan = scan_system(
        &[(CacheKind::SystemUserTemp, ro_root.clone())],
        false,
        None,
        None,
        None,
    )
    .expect("ro scan succeeds");
    assert_eq!(ro_scan.files.len(), 1);
    let ro_outcome = delete_batch(CacheTarget::System, &ro_scan.files, false, None, None, None);
    assert_eq!(ro_outcome.removed_files, 1);
    assert_eq!(ro_outcome.skipped_files, 0);
    assert!(!ro_file.exists());
    assert!(!ro_dir.exists());
    assert!(ro_root.exists());

    // >260-char deeply nested path
    let long_root = fx.put_dir("long-root");
    let mut current = long_root.clone();
    for depth in 0..8 {
        current = current.join(format!(
            "nested_segment_{depth:02}_abcdefghijklmnopqrstuvwxyz"
        ));
    }
    let ext_dir = win_api::to_extended_path(&current);
    fs::create_dir_all(&ext_dir).expect("create long nested dir");
    let long_file = current.join("deep_cache_entry.tmp");
    assert!(
        long_file.to_string_lossy().len() > 260,
        "expected path > 260 chars"
    );
    fs::write(win_api::to_extended_path(&long_file), "long-path-fixture")
        .expect("write long path file");

    let long_scan = scan_system(
        &[(CacheKind::SystemUserTemp, long_root.clone())],
        false,
        None,
        None,
        None,
    )
    .expect("long scan succeeds");
    assert_eq!(long_scan.files.len(), 1);
    let long_outcome =
        delete_batch(CacheTarget::System, &long_scan.files, false, None, None, None);
    assert_eq!(long_outcome.removed_files, 1);
    assert_eq!(long_outcome.skipped_files, 0);
    assert!(long_outcome.pruned_directories >= 8);
    assert!(win_api::get_file_attributes(&long_file).is_err());
    assert!(long_root.exists());
}

#[test]
fn cooperative_cancellation_halts_scan_and_delete() {
    let fx = TempFixture::new("cancel");
    let file = fx.put("dev-nuget/pkg.nupkg");
    let roots = vec![(CacheKind::DevNuGet, fx.root.join("dev-nuget"))];

    let cancelled = AtomicBool::new(true);
    let scan_res = scan_developer(&roots, Some(&cancelled), None);
    assert!(matches!(scan_res, Err(ScanError::Cancelled)));

    let scan = scan_developer(&roots, None, None).expect("uncancelled scan succeeds");
    let outcome = delete_batch(
        CacheTarget::Developer,
        &scan.files,
        false,
        None,
        Some(&cancelled),
        None,
    );
    assert!(outcome.cancelled);
    assert_eq!(outcome.removed_files, 0);
    assert!(file.exists());
}

#[test]
fn process_guard_matches_antigravity_and_codex_executables() {
    assert!(is_process_name_matching_target(
        CacheTarget::Antigravity,
        "Antigravity.exe"
    ));
    assert!(is_process_name_matching_target(
        CacheTarget::Antigravity,
        "language_server.exe"
    ));
    assert!(!is_process_name_matching_target(
        CacheTarget::Antigravity,
        "notepad.exe"
    ));

    assert!(is_process_name_matching_target(
        CacheTarget::Codex,
        "codex.exe"
    ));
    assert!(is_process_name_matching_target(
        CacheTarget::Codex,
        "codex-app-server.exe"
    ));
    assert!(is_process_name_matching_target(
        CacheTarget::Codex,
        "codex-cli.exe"
    ));
    assert!(!is_process_name_matching_target(
        CacheTarget::System,
        "Antigravity.exe"
    ));
}

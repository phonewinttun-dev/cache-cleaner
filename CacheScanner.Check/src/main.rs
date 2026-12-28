use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_cache_care::cleaner::delete_batch;
use codex_cache_care::env::{normalize_override_path, DeviceEnvironment};
use codex_cache_care::models::{CacheKind, CacheTarget};
use codex_cache_care::scanner::scan_system;
use codex_cache_care::updater::{is_trusted_release_url, AppVersion};
use codex_cache_care::win_api;

fn main() -> ExitCode {
    match run_checks() {
        Ok(()) => {
            println!("CacheCare offline checks passed.");
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("CacheCare offline check failed: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run_checks() -> Result<(), String> {
    let env = DeviceEnvironment::discover();
    if env.system_drive_root.trim().is_empty() || env.recycle_bin_drives.is_empty() {
        return Err("DeviceEnvironment discovery returned empty drive metadata.".to_string());
    }

    let drive = win_api::get_drive_space(&env.system_drive_root)
        .map_err(|e| format!("Failed reading system drive space: {e}"))?;
    if drive.total_bytes == 0 {
        return Err("System drive reported 0 total bytes.".to_string());
    }

    if normalize_override_path(Some(r"C:\")).is_some()
        || normalize_override_path(Some(r".\rel")).is_some()
        || normalize_override_path(Some(r"C:\CacheCare\Custom")).is_none()
    {
        return Err("Environment override path normalization failed.".to_string());
    }

    if AppVersion::parse("v2.0.0") <= AppVersion::parse("1.3.0")
        || !is_trusted_release_url(
            "https://github.com/phonewinttun-dev/cache-cleaner/releases/latest",
        )
        || is_trusted_release_url("http://github.com/phonewinttun-dev/cache-cleaner/releases/latest")
    {
        return Err("Updater version or trusted-host verification failed.".to_string());
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "CacheCareCliCheck-{}-{nanos}",
        std::process::id()
    ));
    let nested = root.join("a").join("b").join("sample.tmp");
    fs::create_dir_all(nested.parent().unwrap_or(&root))
        .map_err(|e| format!("Failed creating fixture dir: {e}"))?;
    fs::write(&nested, "ok").map_err(|e| format!("Failed writing fixture file: {e}"))?;

    let scan = scan_system(
        &[(CacheKind::SystemUserTemp, root.clone())],
        false,
        None,
        None,
        None,
    )
    .map_err(|_| "Unexpected scan cancellation.".to_string())?;
    if scan.files.len() != 1 {
        let _ = fs::remove_dir_all(&root);
        return Err(format!("Expected 1 scanned file, found {}", scan.files.len()));
    }

    let outcome = delete_batch(CacheTarget::System, &scan.files, false, None, None, None);
    let root_still_exists = root.exists();
    let nested_removed = !nested.exists();
    let _ = fs::remove_dir_all(&root);

    if outcome.removed_files != 1 || outcome.pruned_directories < 2 || !root_still_exists || !nested_removed {
        return Err(format!(
            "Cleanup self-check failed: removed={}, pruned={}, root_exists={}, nested_removed={}",
            outcome.removed_files, outcome.pruned_directories, root_still_exists, nested_removed
        ));
    }

    let _ = PathBuf::new();
    Ok(())
}

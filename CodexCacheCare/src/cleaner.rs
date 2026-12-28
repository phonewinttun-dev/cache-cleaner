use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::env;
use crate::models::{CacheFile, CacheTarget, CleanupOutcome, OperationProgress};
use crate::win_api;

const PROGRESS_THROTTLE: Duration = Duration::from_millis(100);

pub fn ensure_physical_path(path: &Path) -> io::Result<()> {
    let clean = win_api::strip_extended_prefix(path);
    let mut ancestors = Vec::new();
    let mut current = Some(clean.as_path());
    while let Some(part) = current {
        if !part.as_os_str().is_empty() {
            ancestors.push(part.to_path_buf());
        }
        current = part.parent();
    }
    ancestors.reverse();

    for part in ancestors {
        let attrs = win_api::get_file_attributes(&part)?;
        if win_api::is_reparse_point(attrs) {
            return Err(io::Error::other("Linked paths are excluded."));
        }
    }
    Ok(())
}

pub fn delete_verified_file(entry: &CacheFile) -> io::Result<()> {
    ensure_physical_path(&entry.path)?;

    let attrs = win_api::get_file_attributes(&entry.path)?;
    if win_api::is_reparse_point(attrs) {
        return Err(io::Error::other("Linked paths are excluded."));
    }

    let ext = win_api::to_extended_path(&entry.path);
    let meta = fs::symlink_metadata(&ext)?;
    if !meta.is_file() {
        return Err(io::Error::other("Target path is not a regular file."));
    }

    if meta.len() != entry.bytes
        || meta.creation_time() != entry.created_filetime
        || meta.last_write_time() != entry.modified_filetime
    {
        return Err(io::Error::other("The file changed after scanning."));
    }

    if win_api::is_readonly(attrs) {
        win_api::set_file_attributes(&entry.path, win_api::clear_readonly_flag(attrs))?;
    }

    win_api::delete_file_extended(&entry.path)
}

pub fn delete_batch(
    target: CacheTarget,
    files: &[CacheFile],
    empty_recycle_bin: bool,
    recycle_bin_drives: Option<&[String]>,
    cancel: Option<&AtomicBool>,
    mut progress: Option<&mut dyn FnMut(OperationProgress)>,
) -> CleanupOutcome {
    if matches!(target, CacheTarget::Antigravity | CacheTarget::Codex) && is_target_running(target)
    {
        return CleanupOutcome {
            target_running: true,
            ..CleanupOutcome::default()
        };
    }

    let mut removed_files = 0usize;
    let mut removed_bytes = 0u64;
    let mut skipped_files = 0usize;
    let mut skipped_bytes = 0u64;
    let mut pruned_directories = 0usize;
    let mut cancelled = false;
    let mut recycle_bin_emptied = false;
    let mut last_report = Instant::now();

    let mut dirs_to_prune: HashMap<String, (PathBuf, PathBuf)> = HashMap::new();

    for (idx, entry) in files.iter().enumerate() {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            cancelled = true;
            break;
        }

        match delete_verified_file(entry) {
            Ok(()) => {
                removed_files += 1;
                removed_bytes = removed_bytes.saturating_add(entry.bytes);
                if let Some(parent) = entry.path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let key = parent.to_string_lossy().to_ascii_lowercase();
                        dirs_to_prune
                            .entry(key)
                            .or_insert_with(|| (parent.to_path_buf(), entry.root_path.clone()));
                    }
                }
            }
            Err(_) => {
                skipped_files += 1;
                skipped_bytes = skipped_bytes.saturating_add(entry.bytes);
            }
        }

        if let Some(cb) = progress.as_deref_mut() {
            let now = Instant::now();
            if now.duration_since(last_report) >= PROGRESS_THROTTLE {
                last_report = now;
                cb(OperationProgress {
                    phase: "Deleting".to_string(),
                    processed_items: idx + 1,
                    total_items: files.len(),
                    bytes_processed: removed_bytes,
                });
            }
        }
    }

    if !cancelled && empty_recycle_bin {
        if let Some(cb) = progress.as_deref_mut() {
            cb(OperationProgress {
                phase: "Emptying Recycle Bin".to_string(),
                processed_items: files.len(),
                total_items: files.len(),
                bytes_processed: removed_bytes,
            });
        }
        let drives_owned;
        let drives = match recycle_bin_drives {
            Some(d) => d,
            None => {
                drives_owned = env::discover_fixed_drives(None);
                &drives_owned
            }
        };
        recycle_bin_emptied = win_api::empty_recycle_bin(drives);
    }

    if !cancelled && !dirs_to_prune.is_empty() {
        if let Some(cb) = progress.as_deref_mut() {
            cb(OperationProgress {
                phase: "Pruning empty folders".to_string(),
                processed_items: files.len(),
                total_items: files.len(),
                bytes_processed: removed_bytes,
            });
        }
        pruned_directories = prune_empty_directories(&dirs_to_prune, cancel);
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            cancelled = true;
        }
    }

    if let Some(cb) = progress.as_deref_mut() {
        cb(OperationProgress {
            phase: if cancelled {
                "Cancelled".to_string()
            } else {
                "Cleanup complete".to_string()
            },
            processed_items: removed_files + skipped_files,
            total_items: files.len(),
            bytes_processed: removed_bytes,
        });
    }

    CleanupOutcome {
        target_running: false,
        cancelled,
        removed_files,
        removed_bytes,
        skipped_files,
        skipped_bytes,
        pruned_directories,
        recycle_bin_emptied,
    }
}

fn prune_empty_directories(
    seed_dirs: &HashMap<String, (PathBuf, PathBuf)>,
    cancel: Option<&AtomicBool>,
) -> usize {
    let mut all_candidates: HashMap<String, PathBuf> = HashMap::new();

    for (start_dir, root_path) in seed_dirs.values() {
        let norm_root = trim_path_end(&win_api::strip_extended_prefix(root_path));
        let norm_root_lower = norm_root.to_ascii_lowercase();
        let root_prefix_lower = format!("{norm_root_lower}\\");

        let mut current = Some(trim_path_end(&win_api::strip_extended_prefix(start_dir)));
        while let Some(dir_str) = current {
            let dir_lower = dir_str.to_ascii_lowercase();
            if dir_str.len() <= norm_root.len() || !dir_lower.starts_with(&root_prefix_lower) {
                break;
            }
            if all_candidates.contains_key(&dir_lower) {
                break;
            }
            all_candidates.insert(dir_lower, PathBuf::from(&dir_str));
            let parent = Path::new(&dir_str).parent().map(trim_path_end);
            current = parent.filter(|p| !p.is_empty());
        }
    }

    let mut ordered: Vec<PathBuf> = all_candidates.into_values().collect();
    ordered.sort_by(|a, b| b.as_os_str().len().cmp(&a.as_os_str().len()));

    let mut pruned = 0usize;
    for dir in ordered {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            break;
        }
        let Ok(attrs) = win_api::get_file_attributes(&dir) else {
            continue;
        };
        if ensure_physical_path(&dir).is_err() {
            continue;
        }
        if win_api::is_reparse_point(attrs) {
            continue;
        }
        if win_api::is_readonly(attrs)
            && win_api::set_file_attributes(&dir, win_api::clear_readonly_flag(attrs)).is_err()
        {
            continue;
        }
        if win_api::remove_dir_extended(&dir).is_ok() {
            pruned += 1;
        }
    }

    pruned
}

fn trim_path_end(path: &Path) -> String {
    env::trim_trailing_separators(&path.to_string_lossy()).to_string()
}

pub fn is_target_running(target: CacheTarget) -> bool {
    if !matches!(target, CacheTarget::Antigravity | CacheTarget::Codex) {
        return false;
    }
    let names = win_api::list_process_names();
    names
        .iter()
        .any(|name| is_process_name_matching_target(target, name))
}

pub fn is_process_name_matching_target(target: CacheTarget, raw_name: &str) -> bool {
    let trimmed = raw_name.trim();
    let base = trimmed
        .strip_suffix(".exe")
        .or_else(|| trimmed.strip_suffix(".EXE"))
        .unwrap_or(trimmed);

    match target {
        CacheTarget::Antigravity => {
            base.eq_ignore_ascii_case("Antigravity")
                || base.eq_ignore_ascii_case("language_server")
        }
        CacheTarget::Codex => {
            base.eq_ignore_ascii_case("codex")
                || base.eq_ignore_ascii_case("codex-app-server")
                || base.eq_ignore_ascii_case("codex-cli")
        }
        _ => false,
    }
}

use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::cleaner::ensure_physical_path;
use crate::env::{self, DeviceEnvironment};
use crate::models::{CacheFile, CacheKind, CacheTarget, OperationProgress, ScanResult};
use crate::win_api;

const PROGRESS_THROTTLE: Duration = Duration::from_millis(100);

const DESKTOP_FOLDERS: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
];

const ANTIGRAVITY_EXTRA_DESKTOP_FOLDERS: &[&str] = &["GrShaderCache", "ShaderCache"];

const ANTIGRAVITY_PARTITION_CACHE_FOLDERS: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "Shared Dictionary",
];

const ANTIGRAVITY_APP_FOLDERS: &[&str] = &[
    "CachedData",
    "CachedExtensionVSIXs",
    "logs",
    "Crashpad",
];

const ANTIGRAVITY_AGENT_FOLDERS: &[&str] = &["cache", "crashes", "browser_recordings", "log"];

#[derive(Debug)]
pub enum ScanError {
    Cancelled,
}

struct ScanContext<'a, 'b> {
    result: ScanResult,
    bytes_found: u64,
    cancel: Option<&'a AtomicBool>,
    progress: Option<&'b mut dyn FnMut(OperationProgress)>,
    last_report: Instant,
}

impl<'a, 'b> ScanContext<'a, 'b> {
    fn new(
        cancel: Option<&'a AtomicBool>,
        progress: Option<&'b mut dyn FnMut(OperationProgress)>,
    ) -> Self {
        Self {
            result: ScanResult::default(),
            bytes_found: 0,
            cancel,
            progress,
            last_report: Instant::now()
                .checked_sub(PROGRESS_THROTTLE)
                .unwrap_or_else(Instant::now),
        }
    }

    fn check_cancelled(&self) -> Result<(), ScanError> {
        if self.cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            Err(ScanError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn report(&mut self, phase: &str, force: bool) {
        let Some(cb) = self.progress.as_deref_mut() else {
            return;
        };
        let now = Instant::now();
        if !force && now.duration_since(self.last_report) < PROGRESS_THROTTLE {
            return;
        }
        self.last_report = now;
        cb(OperationProgress {
            phase: phase.to_string(),
            processed_items: self.result.files.len(),
            total_items: 0,
            bytes_processed: self.bytes_found,
        });
    }
}

pub fn scan_target(
    device: &DeviceEnvironment,
    target: CacheTarget,
    cancel: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(OperationProgress)>,
) -> Result<ScanResult, ScanError> {
    match target {
        CacheTarget::System => {
            let roots = env::resolve_system_roots(device);
            scan_system(
                &roots,
                true,
                Some(&device.recycle_bin_drives),
                cancel,
                progress,
            )
        }
        CacheTarget::Antigravity => {
            let (agy_profile, gemini_agy_home) = env::resolve_antigravity_paths(device);
            scan_antigravity(&agy_profile, &gemini_agy_home, cancel, progress)
        }
        CacheTarget::Codex => {
            let (homes, profiles) = env::resolve_codex_paths(device);
            scan_codex(&homes, &profiles, cancel, progress)
        }
        CacheTarget::Developer => {
            let roots = env::resolve_developer_roots(device);
            scan_developer(&roots, cancel, progress)
        }
    }
}

pub fn scan_codex(
    codex_homes: &[PathBuf],
    profiles: &[PathBuf],
    cancel: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(OperationProgress)>,
) -> Result<ScanResult, ScanError> {
    let mut ctx = ScanContext::new(cancel, progress);

    let mut seen_profiles = HashSet::new();
    for profile in profiles {
        ctx.check_cancelled()?;
        let key = profile.to_string_lossy().to_ascii_lowercase();
        if !seen_profiles.insert(key) {
            continue;
        }
        inspect_root(&mut ctx, profile, |ctx| {
            for entry in read_dir_entries(profile)? {
                ctx.check_cancelled()?;
                let path = win_api::strip_extended_prefix(&entry.path());
                let Ok(attrs) = win_api::get_file_attributes(&path) else {
                    ctx.result.skipped.push(path.to_string_lossy().into_owned());
                    continue;
                };
                if win_api::is_reparse_point(attrs) {
                    ctx.result.skipped.push(path.to_string_lossy().into_owned());
                    continue;
                }
                if !is_directory_attr(attrs) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if matches_any_ignore_case(&name, DESKTOP_FOLDERS) {
                    scan_folder(ctx, &path, &path, CacheKind::Desktop)?;
                } else if is_timestamped_backup(&name) {
                    scan_folder(ctx, &path, &path, CacheKind::Backups)?;
                }
            }
            Ok(())
        })?;
    }

    let mut seen_homes = HashSet::new();
    for home in codex_homes {
        ctx.check_cancelled()?;
        let home_str = home.to_string_lossy();
        if home_str.trim().is_empty() {
            continue;
        }
        if !seen_homes.insert(home_str.to_ascii_lowercase()) {
            continue;
        }
        let model_path = home.join("models_cache.json");
        add_single_file(&mut ctx, &model_path, home, CacheKind::Models)?;
    }

    ctx.report("Scan complete", true);
    Ok(ctx.result)
}

pub fn scan_antigravity(
    agy_profile: &Path,
    gemini_agy_home: &Path,
    cancel: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(OperationProgress)>,
) -> Result<ScanResult, ScanError> {
    let mut ctx = ScanContext::new(cancel, progress);

    inspect_root(&mut ctx, agy_profile, |ctx| {
        for entry in read_dir_entries(agy_profile)? {
            ctx.check_cancelled()?;
            let path = win_api::strip_extended_prefix(&entry.path());
            let Ok(attrs) = win_api::get_file_attributes(&path) else {
                ctx.result.skipped.push(path.to_string_lossy().into_owned());
                continue;
            };
            if win_api::is_reparse_point(attrs) {
                ctx.result.skipped.push(path.to_string_lossy().into_owned());
                continue;
            }
            if !is_directory_attr(attrs) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if matches_any_ignore_case(&name, DESKTOP_FOLDERS)
                || matches_any_ignore_case(&name, ANTIGRAVITY_EXTRA_DESKTOP_FOLDERS)
                || is_timestamped_backup(&name)
            {
                scan_folder(ctx, &path, &path, CacheKind::AntigravityDesktop)?;
            } else if matches_any_ignore_case(&name, ANTIGRAVITY_APP_FOLDERS) {
                scan_folder(ctx, &path, &path, CacheKind::AntigravityApp)?;
            } else if name.eq_ignore_ascii_case("Partitions") {
                scan_antigravity_partitions(ctx, &path)?;
            }
        }
        Ok(())
    })?;

    inspect_root(&mut ctx, gemini_agy_home, |ctx| {
        for entry in read_dir_entries(gemini_agy_home)? {
            ctx.check_cancelled()?;
            let path = win_api::strip_extended_prefix(&entry.path());
            let Ok(attrs) = win_api::get_file_attributes(&path) else {
                ctx.result.skipped.push(path.to_string_lossy().into_owned());
                continue;
            };
            if win_api::is_reparse_point(attrs) {
                ctx.result.skipped.push(path.to_string_lossy().into_owned());
                continue;
            }
            if !is_directory_attr(attrs) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if matches_any_ignore_case(&name, ANTIGRAVITY_AGENT_FOLDERS) {
                scan_folder(ctx, &path, &path, CacheKind::AntigravityAgent)?;
            } else if name.eq_ignore_ascii_case("worktrees") {
                scan_folder(ctx, &path, &path, CacheKind::AntigravityWorktrees)?;
            }
        }
        Ok(())
    })?;

    ctx.report("Scan complete", true);
    Ok(ctx.result)
}

fn scan_antigravity_partitions(
    ctx: &mut ScanContext<'_, '_>,
    partitions_dir: &Path,
) -> Result<(), ScanError> {
    let Ok(entries) = read_dir_entries(partitions_dir) else {
        return Ok(());
    };
    for partition in entries {
        ctx.check_cancelled()?;
        let part_path = win_api::strip_extended_prefix(&partition.path());
        let Ok(attrs) = win_api::get_file_attributes(&part_path) else {
            ctx.result
                .skipped
                .push(part_path.to_string_lossy().into_owned());
            continue;
        };
        if win_api::is_reparse_point(attrs) {
            ctx.result
                .skipped
                .push(part_path.to_string_lossy().into_owned());
            continue;
        }
        if !is_directory_attr(attrs) {
            continue;
        }

        inspect_root(ctx, &part_path, |ctx| {
            for sub in read_dir_entries(&part_path)? {
                ctx.check_cancelled()?;
                let sub_path = win_api::strip_extended_prefix(&sub.path());
                let Ok(sub_attrs) = win_api::get_file_attributes(&sub_path) else {
                    ctx.result
                        .skipped
                        .push(sub_path.to_string_lossy().into_owned());
                    continue;
                };
                if win_api::is_reparse_point(sub_attrs) {
                    ctx.result
                        .skipped
                        .push(sub_path.to_string_lossy().into_owned());
                    continue;
                }
                if !is_directory_attr(sub_attrs) {
                    continue;
                }
                let name = sub.file_name().to_string_lossy().into_owned();
                if matches_any_ignore_case(&name, ANTIGRAVITY_PARTITION_CACHE_FOLDERS) {
                    scan_folder(ctx, &sub_path, &sub_path, CacheKind::AntigravityDesktop)?;
                } else if name.eq_ignore_ascii_case("IndexedDB") {
                    scan_folder(ctx, &sub_path, &sub_path, CacheKind::AntigravityIndexedDb)?;
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

pub fn scan_system(
    roots: &[(CacheKind, PathBuf)],
    include_recycle_bin: bool,
    recycle_bin_drives: Option<&[String]>,
    cancel: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(OperationProgress)>,
) -> Result<ScanResult, ScanError> {
    let mut ctx = ScanContext::new(cancel, progress);

    for (kind, path) in roots {
        ctx.check_cancelled()?;
        inspect_root(&mut ctx, path, |ctx| {
            scan_folder(ctx, path, path, *kind)?;
            Ok(())
        })?;
    }

    if include_recycle_bin {
        ctx.check_cancelled()?;
        let drives_owned;
        let drives = match recycle_bin_drives {
            Some(d) => d,
            None => {
                drives_owned = env::discover_fixed_drives(None);
                &drives_owned
            }
        };
        ctx.result.recycle_bin = Some(win_api::query_recycle_bin(drives));
    }

    ctx.report("Scan complete", true);
    Ok(ctx.result)
}

pub fn scan_developer(
    roots: &[(CacheKind, PathBuf)],
    cancel: Option<&AtomicBool>,
    progress: Option<&mut dyn FnMut(OperationProgress)>,
) -> Result<ScanResult, ScanError> {
    let mut ctx = ScanContext::new(cancel, progress);

    for (kind, path) in roots {
        ctx.check_cancelled()?;
        inspect_root(&mut ctx, path, |ctx| {
            scan_folder(ctx, path, path, *kind)?;
            Ok(())
        })?;
    }

    ctx.report("Scan complete", true);
    Ok(ctx.result)
}

pub fn is_timestamped_backup(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    for folder in DESKTOP_FOLDERS {
        let prefix = format!("{}.old-", folder.to_ascii_lowercase());
        if let Some(suffix) = lower.strip_prefix(&prefix) {
            if is_valid_backup_timestamp(suffix) {
                return true;
            }
        }
    }
    false
}

fn is_valid_backup_timestamp(s: &str) -> bool {
    // Format: YYYYMMDD-HHmmss-fff (19 bytes)
    let b = s.as_bytes();
    if b.len() != 19 {
        return false;
    }
    b[0..8].iter().all(u8::is_ascii_digit)
        && b[8] == b'-'
        && b[9..15].iter().all(u8::is_ascii_digit)
        && b[15] == b'-'
        && b[16..19].iter().all(u8::is_ascii_digit)
}

fn scan_folder(
    ctx: &mut ScanContext<'_, '_>,
    start_path: &Path,
    root_path: &Path,
    kind: CacheKind,
) -> Result<(), ScanError> {
    let mut stack = vec![start_path.to_path_buf()];

    while let Some(current) = stack.pop() {
        ctx.check_cancelled()?;
        let entries = match read_dir_entries(&current) {
            Ok(e) => e,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                ctx.result
                    .skipped
                    .push(current.to_string_lossy().into_owned());
                continue;
            }
        };

        for entry in entries {
            ctx.check_cancelled()?;
            let entry_path = win_api::strip_extended_prefix(&entry.path());
            let attrs = match win_api::get_file_attributes(&entry_path) {
                Ok(a) => a,
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => {
                    ctx.result
                        .skipped
                        .push(entry_path.to_string_lossy().into_owned());
                    continue;
                }
            };

            if win_api::is_reparse_point(attrs) {
                ctx.result
                    .skipped
                    .push(entry_path.to_string_lossy().into_owned());
                continue;
            }

            if is_directory_attr(attrs) {
                stack.push(entry_path);
            } else {
                let ext = win_api::to_extended_path(&entry_path);
                match fs::symlink_metadata(&ext) {
                    Ok(meta) if meta.is_file() => {
                        let bytes = meta.len();
                        ctx.result.files.push(CacheFile {
                            kind,
                            path: entry_path,
                            root_path: root_path.to_path_buf(),
                            bytes,
                            created_filetime: meta.creation_time(),
                            modified_filetime: meta.last_write_time(),
                        });
                        ctx.bytes_found = ctx.bytes_found.saturating_add(bytes);
                        ctx.report("Scanning", false);
                    }
                    Ok(_) => {}
                    Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                    Err(_) => {
                        ctx.result
                            .skipped
                            .push(entry_path.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    Ok(())
}

fn add_single_file(
    ctx: &mut ScanContext<'_, '_>,
    path: &Path,
    root_path: &Path,
    kind: CacheKind,
) -> Result<(), ScanError> {
    inspect_root(ctx, path, |ctx| {
        let ext = win_api::to_extended_path(path);
        let meta = fs::symlink_metadata(&ext)?;
        if meta.is_file() {
            let bytes = meta.len();
            ctx.result.files.push(CacheFile {
                kind,
                path: path.to_path_buf(),
                root_path: root_path.to_path_buf(),
                bytes,
                created_filetime: meta.creation_time(),
                modified_filetime: meta.last_write_time(),
            });
            ctx.bytes_found = ctx.bytes_found.saturating_add(bytes);
        }
        Ok(())
    })
}

fn inspect_root<F>(ctx: &mut ScanContext<'_, '_>, path: &Path, action: F) -> Result<(), ScanError>
where
    F: FnOnce(&mut ScanContext<'_, '_>) -> Result<(), InspectError>,
{
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    if win_api::get_file_attributes(path).is_err() {
        return Ok(());
    }
    if let Err(err) = ensure_physical_path(path) {
        if err.kind() != io::ErrorKind::NotFound {
            ctx.result.skipped.push(path.to_string_lossy().into_owned());
        }
        return Ok(());
    }

    match action(ctx) {
        Ok(()) => Ok(()),
        Err(InspectError::Cancelled) => Err(ScanError::Cancelled),
        Err(InspectError::Io(err)) => {
            if err.kind() != io::ErrorKind::NotFound {
                ctx.result.skipped.push(path.to_string_lossy().into_owned());
            }
            Ok(())
        }
    }
}

enum InspectError {
    Cancelled,
    Io(io::Error),
}

impl From<ScanError> for InspectError {
    fn from(value: ScanError) -> Self {
        match value {
            ScanError::Cancelled => InspectError::Cancelled,
        }
    }
}

impl From<io::Error> for InspectError {
    fn from(value: io::Error) -> Self {
        InspectError::Io(value)
    }
}

fn read_dir_entries(path: &Path) -> io::Result<Vec<fs::DirEntry>> {
    let ext = win_api::to_extended_path(path);
    let mut entries = Vec::new();
    for entry in fs::read_dir(&ext)? {
        if let Ok(e) = entry {
            entries.push(e);
        }
    }
    Ok(entries)
}

fn is_directory_attr(attrs: u32) -> bool {
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0
}

fn matches_any_ignore_case(name: &str, list: &[&str]) -> bool {
    list.iter().any(|item| item.eq_ignore_ascii_case(name))
}

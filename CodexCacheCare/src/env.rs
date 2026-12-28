use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::models::CacheKind;
use crate::win_api::{self, KnownFolder};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceEnvironment {
    pub system_drive_root: String,
    pub windows_dir: String,
    pub program_data_dir: String,
    pub user_profile_dir: String,
    pub roaming_app_data_dir: String,
    pub local_app_data_dir: String,
    pub temp_dir: String,
    pub recycle_bin_drives: Vec<String>,
}

impl DeviceEnvironment {
    pub fn discover() -> Self {
        let windows_dir = win_api::known_folder_path(KnownFolder::Windows)
            .or_else(|| std::env::var("SystemRoot").ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| r"C:\Windows".to_string());

        let system_drive_env = std::env::var("SystemDrive").ok();
        let system_drive_root =
            resolve_system_drive_root(Some(&windows_dir), system_drive_env.as_deref());

        let program_data_dir = win_api::known_folder_path(KnownFolder::ProgramData)
            .or_else(|| std::env::var("ProgramData").ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("{system_drive_root}ProgramData"));

        let user_profile_dir = win_api::known_folder_path(KnownFolder::Profile)
            .or_else(|| std::env::var("USERPROFILE").ok())
            .unwrap_or_default();

        let roaming_app_data_dir = win_api::known_folder_path(KnownFolder::RoamingAppData)
            .or_else(|| std::env::var("APPDATA").ok())
            .unwrap_or_default();

        let local_app_data_dir = win_api::known_folder_path(KnownFolder::LocalAppData)
            .or_else(|| std::env::var("LOCALAPPDATA").ok())
            .unwrap_or_default();

        let temp_dir = std::env::temp_dir().to_string_lossy().into_owned();
        let recycle_bin_drives = discover_fixed_drives(Some(&system_drive_root));

        Self {
            system_drive_root,
            windows_dir: trim_trailing_separators(&windows_dir).to_string(),
            program_data_dir: trim_trailing_separators(&program_data_dir).to_string(),
            user_profile_dir: trim_trailing_separators(&user_profile_dir).to_string(),
            roaming_app_data_dir: trim_trailing_separators(&roaming_app_data_dir).to_string(),
            local_app_data_dir: trim_trailing_separators(&local_app_data_dir).to_string(),
            temp_dir: trim_trailing_separators(&temp_dir).to_string(),
            recycle_bin_drives,
        }
    }

    pub fn system_drive_label(&self) -> String {
        trim_trailing_separators(&self.system_drive_root).to_string()
    }
}

pub fn discover_fixed_drives(system_drive_root: Option<&str>) -> Vec<String> {
    let candidates = win_api::list_fixed_ready_drives();
    order_fixed_drives(&candidates, system_drive_root)
}

pub fn order_fixed_drives<S: AsRef<str>>(
    fixed_ready_roots: &[S],
    system_drive_root: Option<&str>,
) -> Vec<String> {
    let normalized_system = system_drive_root
        .filter(|s| !s.trim().is_empty())
        .map(normalize_drive_root);

    let mut seen = HashSet::new();
    let mut distinct = Vec::new();
    for root in fixed_ready_roots {
        let s = root.as_ref();
        if s.trim().is_empty() {
            continue;
        }
        let norm = normalize_drive_root(s);
        let key = norm.to_ascii_lowercase();
        if seen.insert(key) {
            distinct.push(norm);
        }
    }

    if distinct.is_empty() {
        return vec![normalized_system.unwrap_or_else(|| r"C:\".to_string())];
    }

    distinct.sort_by(|a, b| {
        let a_is_sys = normalized_system
            .as_deref()
            .is_some_and(|sys| a.eq_ignore_ascii_case(sys));
        let b_is_sys = normalized_system
            .as_deref()
            .is_some_and(|sys| b.eq_ignore_ascii_case(sys));
        b_is_sys
            .cmp(&a_is_sys)
            .then_with(|| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()))
    });

    distinct
}

pub fn format_drive_list<S: AsRef<str>>(drives: &[S]) -> String {
    let mut seen = HashSet::new();
    let mut labels = Vec::new();
    for drive in drives {
        let trimmed = trim_trailing_separators(drive.as_ref().trim());
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_ascii_lowercase()) {
            labels.push(trimmed.to_string());
        }
    }
    if labels.is_empty() {
        "Local drives".to_string()
    } else {
        labels.join(", ")
    }
}

pub fn resolve_system_drive_root(
    windows_dir: Option<&str>,
    system_drive_env: Option<&str>,
) -> String {
    if let Some(dir) = windows_dir.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(root) = extract_drive_root(dir) {
            return normalize_drive_root(&root);
        }
    }
    if let Some(env_drive) = system_drive_env.map(str::trim).filter(|s| !s.is_empty()) {
        return normalize_drive_root(env_drive);
    }
    r"C:\".to_string()
}

pub fn resolve_system_roots(env: &DeviceEnvironment) -> Vec<(CacheKind, PathBuf)> {
    let mut results = Vec::new();
    let mut seen = HashSet::new();

    add_root(&mut results, &mut seen, CacheKind::SystemUserTemp, Some(&env.temp_dir));
    add_root(
        &mut results,
        &mut seen,
        CacheKind::SystemUserTemp,
        join_if_non_empty(&env.local_app_data_dir, &["Temp"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::SystemWindowsTemp,
        join_if_non_empty(&env.windows_dir, &["Temp"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::SystemWindowsUpdate,
        join_if_non_empty(&env.windows_dir, &["SoftwareDistribution", "Download"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::SystemCrashAndWer,
        join_if_non_empty(&env.local_app_data_dir, &["CrashDumps"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::SystemCrashAndWer,
        join_if_non_empty(&env.windows_dir, &["Minidump"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::SystemCrashAndWer,
        join_if_non_empty(&env.program_data_dir, &["Microsoft", "Windows", "WER"]).as_deref(),
    );

    results
}

pub fn resolve_antigravity_paths(env: &DeviceEnvironment) -> (PathBuf, PathBuf) {
    let agy_profile = join_if_non_empty(&env.roaming_app_data_dir, &["Antigravity"])
        .map(PathBuf::from)
        .unwrap_or_default();
    let gemini_agy_home = join_if_non_empty(&env.user_profile_dir, &[".gemini", "antigravity"])
        .map(PathBuf::from)
        .unwrap_or_default();
    (agy_profile, gemini_agy_home)
}

pub fn resolve_codex_paths(env: &DeviceEnvironment) -> (Vec<PathBuf>, Vec<PathBuf>) {
    resolve_codex_paths_with(env, |k| std::env::var(k).ok())
}

pub fn resolve_codex_paths_with<F>(env: &DeviceEnvironment, get_env: F) -> (Vec<PathBuf>, Vec<PathBuf>)
where
    F: Fn(&str) -> Option<String>,
{
    let codex_home_env = get_env("CODEX_HOME");
    let default_codex_home = join_if_non_empty(&env.user_profile_dir, &[".codex"]);
    let homes = normalize_distinct(&[codex_home_env.as_deref(), default_codex_home.as_deref()]);

    let roaming_codex = join_if_non_empty(&env.roaming_app_data_dir, &["Codex"]);
    let store_codex = join_if_non_empty(
        &env.local_app_data_dir,
        &[
            "Packages",
            "OpenAI.Codex_2p2nqsd0c76g0",
            "LocalCache",
            "Roaming",
            "Codex",
        ],
    );
    let profiles = normalize_distinct(&[roaming_codex.as_deref(), store_codex.as_deref()]);

    (homes, profiles)
}

pub fn resolve_developer_roots(env: &DeviceEnvironment) -> Vec<(CacheKind, PathBuf)> {
    resolve_developer_roots_with(env, |k| std::env::var(k).ok())
}

pub fn resolve_developer_roots_with<F>(
    env: &DeviceEnvironment,
    get_env: F,
) -> Vec<(CacheKind, PathBuf)>
where
    F: Fn(&str) -> Option<String>,
{
    let mut results = Vec::new();
    let mut seen = HashSet::new();

    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNuGet,
        get_env("NUGET_PACKAGES").as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNuGet,
        join_if_non_empty(&env.user_profile_dir, &[".nuget", "packages"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNuGet,
        get_env("NUGET_HTTP_CACHE_PATH").as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNuGet,
        join_if_non_empty(&env.local_app_data_dir, &["NuGet", "v3-cache"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNuGet,
        get_env("NUGET_SCRATCH").as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNuGet,
        join_if_non_empty(&env.temp_dir, &["NuGetScratch"]).as_deref(),
    );

    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNpm,
        get_env("NPM_CONFIG_CACHE").as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNpm,
        join_if_non_empty(&env.local_app_data_dir, &["npm-cache"]).as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevNpm,
        join_if_non_empty(&env.roaming_app_data_dir, &["npm-cache"]).as_deref(),
    );

    if let Some(gradle_home) = normalize_override_path(get_env("GRADLE_USER_HOME").as_deref()) {
        let gradle_caches = gradle_home.join("caches");
        let gradle_caches_str = gradle_caches.to_string_lossy().into_owned();
        add_root(
            &mut results,
            &mut seen,
            CacheKind::DevGradle,
            Some(&gradle_caches_str),
        );
    }
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevGradle,
        join_if_non_empty(&env.user_profile_dir, &[".gradle", "caches"]).as_deref(),
    );

    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevMaven,
        join_if_non_empty(&env.user_profile_dir, &[".m2", "repository"]).as_deref(),
    );

    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevPip,
        get_env("PIP_CACHE_DIR").as_deref(),
    );
    add_root(
        &mut results,
        &mut seen,
        CacheKind::DevPip,
        join_if_non_empty(&env.local_app_data_dir, &["pip", "Cache"]).as_deref(),
    );

    results
}

pub fn normalize_override_path(raw_value: Option<&str>) -> Option<PathBuf> {
    let raw = raw_value?.trim();
    if raw.is_empty() || has_invalid_windows_path_chars(raw) {
        return None;
    }

    let replaced = raw.replace('/', "\\");
    if is_drive_qualified(&replaced) {
        let drive_prefix = format!("{}:", replaced.as_bytes()[0].to_ascii_uppercase() as char);
        let rest = &replaced[2..];
        let components = normalize_lexical_components(rest);
        if components.is_empty() {
            return None;
        }
        let mut full = drive_prefix;
        for part in components {
            full.push('\\');
            full.push_str(&part);
        }
        return Some(PathBuf::from(full));
    }

    if let Some(unc_body) = replaced.strip_prefix(r"\\") {
        let parts: Vec<&str> = unc_body.split('\\').filter(|s| !s.is_empty()).collect();
        if parts.len() < 3 {
            // Bare \\server or \\server\share root without subdirectory is rejected.
            return None;
        }
        let server = parts[0];
        let share = parts[1];
        let tail_joined = parts[2..].join("\\");
        let components = normalize_lexical_components(&tail_joined);
        if components.is_empty() {
            return None;
        }
        let mut full = format!(r"\\{server}\{share}");
        for part in components {
            full.push('\\');
            full.push_str(&part);
        }
        return Some(PathBuf::from(full));
    }

    None
}

fn normalize_lexical_components(rest: &str) -> Vec<String> {
    let mut stack: Vec<String> = Vec::new();
    for seg in rest.split('\\') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            stack.pop();
        } else {
            stack.push(seg.to_string());
        }
    }
    stack
}

fn is_drive_qualified(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

fn has_invalid_windows_path_chars(path: &str) -> bool {
    for (i, ch) in path.chars().enumerate() {
        if (ch as u32) < 32 || matches!(ch, '<' | '>' | '"' | '|' | '?' | '*') {
            return true;
        }
        if ch == ':' && i != 1 {
            return true;
        }
    }
    false
}

fn normalize_distinct(raw_paths: &[Option<&str>]) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let mut seen = HashSet::new();
    for raw in raw_paths {
        if let Some(norm) = normalize_override_path(*raw) {
            let key = norm.to_string_lossy().to_ascii_lowercase();
            if seen.insert(key) {
                results.push(norm);
            }
        }
    }
    results
}

fn add_root(
    results: &mut Vec<(CacheKind, PathBuf)>,
    seen: &mut HashSet<String>,
    kind: CacheKind,
    raw_path: Option<&str>,
) {
    if let Some(norm) = normalize_override_path(raw_path) {
        let key = format!("{}|{}", kind as u8, norm.to_string_lossy().to_ascii_lowercase());
        if seen.insert(key) {
            results.push((kind, norm));
        }
    }
}

fn join_if_non_empty(base_dir: &str, parts: &[&str]) -> Option<String> {
    let base = trim_trailing_separators(base_dir.trim());
    if base.is_empty() {
        return None;
    }
    let mut path = PathBuf::from(base);
    for part in parts {
        path.push(part);
    }
    Some(path.to_string_lossy().into_owned())
}

fn extract_drive_root(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some(format!("{}:\\", bytes[0].to_ascii_uppercase() as char));
    }
    None
}

fn normalize_drive_root(drive: &str) -> String {
    let mut trimmed = trim_trailing_separators(drive.trim()).to_string();
    if trimmed.len() == 1 && trimmed.as_bytes()[0].is_ascii_alphabetic() {
        trimmed.push(':');
    }
    if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        trimmed = format!("{}:", trimmed.as_bytes()[0].to_ascii_uppercase() as char);
    }
    format!("{trimmed}\\")
}

pub fn trim_trailing_separators(path: &str) -> &str {
    path.trim_end_matches(['\\', '/'])
}

pub fn path_exists_extended(path: &Path) -> bool {
    win_api::get_file_attributes(path).is_ok()
}

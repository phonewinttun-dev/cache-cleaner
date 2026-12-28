use std::collections::HashMap;
use std::path::PathBuf;

use codex_cache_care::env::{
    format_drive_list, normalize_override_path, order_fixed_drives, resolve_codex_paths_with,
    resolve_developer_roots_with, resolve_system_drive_root, resolve_system_roots,
    DeviceEnvironment,
};
use codex_cache_care::models::CacheKind;
use codex_cache_care::win_api;

fn sample_env() -> DeviceEnvironment {
    DeviceEnvironment {
        system_drive_root: r"E:\".to_string(),
        windows_dir: r"E:\Windows".to_string(),
        program_data_dir: r"E:\ProgramData".to_string(),
        user_profile_dir: r"E:\Users\Dev".to_string(),
        roaming_app_data_dir: r"E:\Users\Dev\AppData\Roaming".to_string(),
        local_app_data_dir: r"E:\Users\Dev\AppData\Local".to_string(),
        temp_dir: r"D:\CustomTemp".to_string(),
        recycle_bin_drives: vec![r"E:\".to_string(), r"D:\".to_string()],
    }
}

#[test]
fn live_device_environment_discovers_system_drive_and_space() {
    let live = DeviceEnvironment::discover();
    assert!(!live.system_drive_root.trim().is_empty());
    assert!(!live.system_drive_label().trim().is_empty());
    assert!(!live.recycle_bin_drives.is_empty());
    assert!(live.recycle_bin_drives[0].eq_ignore_ascii_case(&live.system_drive_root));

    let space = win_api::get_drive_space(&live.system_drive_root).expect("drive space readable");
    assert!(space.total_bytes > 0);
    assert!(space.used_percent >= 0.0 && space.used_percent <= 100.0);
}

#[test]
fn order_fixed_drives_places_system_drive_first_and_deduplicates() {
    let ordered = order_fixed_drives(&["D:\\", "e:\\", "C:\\", "D:\\"], Some("E:\\"));
    assert_eq!(ordered, vec![r"E:\", r"C:\", r"D:\"]);

    let fallback = order_fixed_drives::<&str>(&[], Some("F:"));
    assert_eq!(fallback, vec![r"F:\"]);

    assert_eq!(format_drive_list(&ordered), "E:, C:, D:");
    assert_eq!(format_drive_list::<&str>(&[]), "Local drives");
}

#[test]
fn resolve_system_drive_root_adapts_to_non_c_windows() {
    assert_eq!(
        resolve_system_drive_root(Some(r"E:\Windows"), Some("C:")),
        r"E:\"
    );
    assert_eq!(resolve_system_drive_root(None, Some("D:")), r"D:\");
    assert_eq!(resolve_system_drive_root(None, None), r"C:\");
}

#[test]
fn resolve_system_roots_deduplicates_temp_and_uses_detected_os_dirs() {
    let env = sample_env();
    let roots = resolve_system_roots(&env);
    let user_temps: Vec<&PathBuf> = roots
        .iter()
        .filter(|(k, _)| *k == CacheKind::SystemUserTemp)
        .map(|(_, p)| p)
        .collect();
    assert_eq!(user_temps.len(), 2);
    assert!(roots
        .iter()
        .any(|(k, p)| *k == CacheKind::SystemWindowsTemp && p == &PathBuf::from(r"E:\Windows\Temp")));
    assert!(roots.iter().any(|(k, p)| *k == CacheKind::SystemWindowsUpdate
        && p == &PathBuf::from(r"E:\Windows\SoftwareDistribution\Download")));

    let mut same_temp_env = env;
    same_temp_env.temp_dir = r"e:\users\dev\appdata\local\temp\".to_string();
    let dedup_roots = resolve_system_roots(&same_temp_env);
    let dedup_count = dedup_roots
        .iter()
        .filter(|(k, _)| *k == CacheKind::SystemUserTemp)
        .count();
    assert_eq!(dedup_count, 1);
}

#[test]
fn normalize_override_path_rejects_invalid_and_bare_roots() {
    assert_eq!(normalize_override_path(None), None);
    assert_eq!(normalize_override_path(Some("")), None);
    assert_eq!(normalize_override_path(Some("   ")), None);
    assert_eq!(normalize_override_path(Some(r".\relative")), None);
    assert_eq!(normalize_override_path(Some(r"C:\")), None);
    assert_eq!(normalize_override_path(Some(r"D:")), None);
    assert_eq!(normalize_override_path(Some(r"C:\bad|path")), None);
    assert_eq!(normalize_override_path(Some(r"C:\bad:colon")), None);
    assert_eq!(normalize_override_path(Some(r"\\server\share")), None);

    assert_eq!(
        normalize_override_path(Some(r"  d:/caches/nuget/  ")),
        Some(PathBuf::from(r"D:\caches\nuget"))
    );
    assert_eq!(
        normalize_override_path(Some(r"C:\a\b\..\c\")),
        Some(PathBuf::from(r"C:\a\c"))
    );
}

#[test]
fn all_seven_env_var_overrides_resolve_and_deduplicate() {
    let env = sample_env();
    let mut vars = HashMap::new();
    vars.insert("CODEX_HOME", r"D:\CustomCodex\");
    vars.insert("NUGET_PACKAGES", r"D:\NuGet\pkgs");
    vars.insert("NUGET_HTTP_CACHE_PATH", r"D:\NuGet\http");
    vars.insert("NUGET_SCRATCH", r"D:\NuGet\scratch");
    vars.insert("NPM_CONFIG_CACHE", r"e:\users\dev\appdata\local\npm-cache\");
    vars.insert("GRADLE_USER_HOME", r"D:\GradleHome");
    vars.insert("PIP_CACHE_DIR", r"D:\PipCache");

    let lookup = |k: &str| vars.get(k).map(|v| (*v).to_string());

    let (homes, profiles) = resolve_codex_paths_with(&env, lookup);
    assert_eq!(
        homes,
        vec![
            PathBuf::from(r"D:\CustomCodex"),
            PathBuf::from(r"E:\Users\Dev\.codex")
        ]
    );
    assert_eq!(profiles.len(), 2);

    let dev_roots = resolve_developer_roots_with(&env, lookup);
    assert!(dev_roots
        .iter()
        .any(|(k, p)| *k == CacheKind::DevNuGet && p == &PathBuf::from(r"D:\NuGet\pkgs")));
    assert!(dev_roots
        .iter()
        .any(|(k, p)| *k == CacheKind::DevNuGet && p == &PathBuf::from(r"D:\NuGet\http")));
    assert!(dev_roots
        .iter()
        .any(|(k, p)| *k == CacheKind::DevNuGet && p == &PathBuf::from(r"D:\NuGet\scratch")));
    assert!(dev_roots
        .iter()
        .any(|(k, p)| *k == CacheKind::DevGradle && p == &PathBuf::from(r"D:\GradleHome\caches")));
    assert!(dev_roots
        .iter()
        .any(|(k, p)| *k == CacheKind::DevPip && p == &PathBuf::from(r"D:\PipCache")));

    // NPM_CONFIG_CACHE matches LocalAppData\npm-cache case-insensitively -> only 2 npm roots total
    let npm_count = dev_roots
        .iter()
        .filter(|(k, _)| *k == CacheKind::DevNpm)
        .count();
    assert_eq!(npm_count, 2);
}

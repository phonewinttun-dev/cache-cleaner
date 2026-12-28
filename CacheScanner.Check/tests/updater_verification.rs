use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_cache_care::updater::{
    is_trusted_release_url, parse_checksum_manifest, parse_latest_release_json, verify_file_sha256,
    AppVersion, INSTALLER_ASSET_NAME,
};
use sha2::{Digest, Sha256};

#[test]
fn version_parsing_and_comparison_match_semver_rules() {
    let v111 = AppVersion::parse("v1.1.1").expect("parse v1.1.1");
    let v120 = AppVersion::parse("1.2.0").expect("parse 1.2.0");
    let v1110 = AppVersion::parse("1.1.1.0").expect("parse 1.1.1.0");
    let v200 = AppVersion::parse("v2.0.0-beta.1").expect("parse prerelease");

    assert_eq!(v111, AppVersion::new(1, 1, 1, 0));
    assert!(v120 > v111);
    assert_eq!(v1110, v111);
    assert_eq!(v200, AppVersion::new(2, 0, 0, 0));
    assert!(AppVersion::parse("not-a-version").is_none());
    assert!(AppVersion::parse("").is_none());
}

#[test]
fn trusted_release_url_enforces_https_and_github_allowlist() {
    assert!(is_trusted_release_url(
        "https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v2.0.0/CacheCare-Setup-x64.exe"
    ));
    assert!(is_trusted_release_url(
        "https://objects.githubusercontent.com/some-asset"
    ));
    assert!(is_trusted_release_url(
        "https://release-assets.githubusercontent.com/some-asset"
    ));
    assert!(!is_trusted_release_url(
        "http://github.com/phonewinttun-dev/cache-cleaner/releases/latest"
    ));
    assert!(!is_trusted_release_url(
        "https://evil.example.com/CacheCare-Setup-x64.exe"
    ));
    assert!(!is_trusted_release_url(
        "https://github.com@evil.example.com/CacheCare-Setup-x64.exe"
    ));
}

#[test]
fn release_json_parsing_rejects_draft_prerelease_and_untrusted_assets() {
    let valid_json = r#"{
      "tag_name": "v2.0.0",
      "draft": false,
      "prerelease": false,
      "html_url": "https://github.com/phonewinttun-dev/cache-cleaner/releases/tag/v2.0.0",
      "assets": [
        {
          "name": "CacheCare-Setup-x64.exe",
          "browser_download_url": "https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v2.0.0/CacheCare-Setup-x64.exe"
        },
        {
          "name": "SHA256SUMS.txt",
          "browser_download_url": "https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v2.0.0/SHA256SUMS.txt"
        }
      ]
    }"#;

    let parsed = parse_latest_release_json(valid_json).expect("valid release JSON");
    assert_eq!(parsed.version, AppVersion::new(2, 0, 0, 0));
    assert!(parsed.checksum_url.is_some());

    let draft_json = valid_json.replace("\"draft\": false", "\"draft\": true");
    assert!(parse_latest_release_json(&draft_json).is_none());

    let pre_json = valid_json.replace("\"prerelease\": false", "\"prerelease\": true");
    assert!(parse_latest_release_json(&pre_json).is_none());

    let untrusted = valid_json.replace(
        "https://github.com/phonewinttun-dev/cache-cleaner/releases/download/v2.0.0/CacheCare-Setup-x64.exe",
        "https://evil.example.com/CacheCare-Setup-x64.exe",
    );
    assert!(parse_latest_release_json(&untrusted).is_none());
}

#[test]
fn sha256_manifest_verification_accepts_match_and_rejects_tampering() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temp_file = std::env::temp_dir().join(format!(
        "CacheCareShaTest-{}-{nanos}.exe",
        std::process::id()
    ));
    let payload = b"sample-cachecare-installer-bytes";
    fs::write(&temp_file, payload).expect("write temp installer");

    let digest = Sha256::digest(payload);
    let real_hash: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let zeros = "0".repeat(64);
    let manifest = format!(
        "# comment\n{real_hash}  CacheCare-Setup-x64.exe\n{zeros}  CacheCare-portable-x64.zip\n"
    );

    assert_eq!(
        parse_checksum_manifest(&manifest, INSTALLER_ASSET_NAME).as_deref(),
        Some(real_hash.as_str())
    );
    assert!(verify_file_sha256(&temp_file, &manifest, INSTALLER_ASSET_NAME).is_valid);

    fs::write(&temp_file, b"tampered-installer-bytes").expect("tamper file");
    assert!(!verify_file_sha256(&temp_file, &manifest, INSTALLER_ASSET_NAME).is_valid);
    assert!(
        !verify_file_sha256(
            &temp_file,
            &format!("{zeros}  Other.exe"),
            INSTALLER_ASSET_NAME
        )
        .is_valid
    );
    assert!(!verify_file_sha256(&temp_file, "not a valid manifest", INSTALLER_ASSET_NAME).is_valid);

    let _ = fs::remove_file(&temp_file);
}

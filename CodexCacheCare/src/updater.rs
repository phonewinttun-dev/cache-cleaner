use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::win_api;

pub const REPO_OWNER: &str = "phonewinttun-dev";
pub const REPO_NAME: &str = "cache-cleaner";
pub const INSTALLER_ASSET_NAME: &str = "CacheCare-Setup-x64.exe";
pub const CHECKSUM_ASSET_NAME: &str = "SHA256SUMS.txt";
pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/phonewinttun-dev/cache-cleaner/releases/latest";
pub const LATEST_RELEASE_PAGE_URL: &str =
    "https://github.com/phonewinttun-dev/cache-cleaner/releases/latest";

const MAX_MANIFEST_BYTES: usize = 1024 * 1024;
const PROGRESS_THROTTLE: Duration = Duration::from_millis(100);
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

const ALLOWED_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub revision: u32,
}

impl AppVersion {
    pub const fn new(major: u32, minor: u32, patch: u32, revision: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            revision,
        }
    }

    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self::new(2, 0, 0, 0))
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let mut cleaned = raw.trim();
        if cleaned.is_empty() {
            return None;
        }
        if let Some(rest) = cleaned.strip_prefix('v').or_else(|| cleaned.strip_prefix('V')) {
            cleaned = rest;
        }
        if let Some(idx) = cleaned.find(['-', '+']) {
            cleaned = &cleaned[..idx];
        }

        let parts: Vec<&str> = cleaned.split('.').collect();
        if !(2..=4).contains(&parts.len()) {
            return None;
        }
        let major = parts[0].parse::<u32>().ok()?;
        let minor = parts[1].parse::<u32>().ok()?;
        let patch = if parts.len() >= 3 {
            parts[2].parse::<u32>().ok()?
        } else {
            0
        };
        let revision = if parts.len() == 4 {
            parts[3].parse::<u32>().ok()?
        } else {
            0
        };
        Some(Self::new(major, minor, patch, revision))
    }

    pub fn display_three_part(self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl fmt::Display for AppVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: AppVersion,
    pub tag_name: String,
    pub release_notes_url: String,
    pub installer_url: String,
    pub checksum_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub is_update_available: bool,
    pub current_version: AppVersion,
    pub latest_release: Option<ReleaseInfo>,
}

#[derive(Debug, Clone)]
pub struct ChecksumVerificationResult {
    pub is_valid: bool,
    pub expected_hash: Option<String>,
    pub actual_hash: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct InstallerDownloadResult {
    pub success: bool,
    pub installer_path: Option<PathBuf>,
    pub error_message: Option<String>,
}

pub fn is_trusted_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(rest) = strip_https_prefix(trimmed) else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = match authority.split_once(':') {
        Some((h, port)) if port == "443" => h,
        Some(_) => return false,
        None => authority,
    };
    ALLOWED_HOSTS
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(host))
}

fn strip_https_prefix(url: &str) -> Option<&str> {
    if url.len() < 8 {
        return None;
    }
    if url[..8].eq_ignore_ascii_case("https://") {
        Some(&url[8..])
    } else {
        None
    }
}

pub fn parse_latest_release_json(json: &str) -> Option<ReleaseInfo> {
    if json.trim().is_empty() {
        return None;
    }
    let root: Value = serde_json::from_str(json).ok()?;
    let obj = root.as_object()?;

    if obj.get("draft").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    if obj.get("prerelease").and_then(Value::as_bool) == Some(true) {
        return None;
    }

    let tag_name = obj.get("tag_name").and_then(Value::as_str)?.trim();
    if tag_name.is_empty() {
        return None;
    }
    let version = AppVersion::parse(tag_name)?;

    let release_notes_url = obj
        .get("html_url")
        .and_then(Value::as_str)
        .filter(|u| is_trusted_release_url(u))
        .unwrap_or(LATEST_RELEASE_PAGE_URL)
        .to_string();

    let assets = obj.get("assets").and_then(Value::as_array)?;
    let mut installer_url: Option<String> = None;
    let mut checksum_url: Option<String> = None;

    for asset in assets {
        let Some(a) = asset.as_object() else {
            continue;
        };
        let Some(name) = a.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(download_url) = a.get("browser_download_url").and_then(Value::as_str) else {
            continue;
        };
        if name.trim().is_empty() || !is_trusted_release_url(download_url) {
            continue;
        }
        if name.eq_ignore_ascii_case(INSTALLER_ASSET_NAME) {
            installer_url = Some(download_url.to_string());
        } else if name.eq_ignore_ascii_case(CHECKSUM_ASSET_NAME) {
            checksum_url = Some(download_url.to_string());
        }
    }

    let installer_url = installer_url?;
    Some(ReleaseInfo {
        version,
        tag_name: tag_name.to_string(),
        release_notes_url,
        installer_url,
        checksum_url,
    })
}

pub fn parse_checksum_manifest(manifest: &str, file_name: &str) -> Option<String> {
    if manifest.trim().is_empty() || file_name.trim().is_empty() {
        return None;
    }

    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let rest_start = line.find(hash).map_or(0, |i| i + hash.len());
        let entry_raw = line[rest_start..].trim().trim_start_matches('*').trim();
        if entry_raw.is_empty() {
            continue;
        }
        let entry_file = Path::new(entry_raw)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(entry_raw);
        if entry_file.eq_ignore_ascii_case(file_name) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn verify_file_sha256(
    file_path: &Path,
    manifest_content: &str,
    expected_file_name: &str,
) -> ChecksumVerificationResult {
    let Some(expected_hash) = parse_checksum_manifest(manifest_content, expected_file_name) else {
        return ChecksumVerificationResult {
            is_valid: false,
            expected_hash: None,
            actual_hash: None,
            error_message: Some(format!(
                "Checksum entry for {expected_file_name} was not found in {CHECKSUM_ASSET_NAME}."
            )),
        };
    };

    let Some(expected_bytes) = decode_hex_32(&expected_hash) else {
        return ChecksumVerificationResult {
            is_valid: false,
            expected_hash: Some(expected_hash),
            actual_hash: None,
            error_message: Some("Published SHA-256 hash is malformed.".to_string()),
        };
    };

    let Ok(mut file) = File::open(file_path) else {
        return ChecksumVerificationResult {
            is_valid: false,
            expected_hash: Some(expected_hash),
            actual_hash: None,
            error_message: Some("Downloaded installer file was not found.".to_string()),
        };
    };

    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(err) => {
                return ChecksumVerificationResult {
                    is_valid: false,
                    expected_hash: Some(expected_hash),
                    actual_hash: None,
                    error_message: Some(format!("Failed reading downloaded file: {err}")),
                };
            }
        }
    }

    let actual_bytes: [u8; 32] = hasher.finalize().into();
    let actual_hash = encode_hex(&actual_bytes);
    let matches = constant_time_eq_32(&expected_bytes, &actual_bytes);

    if matches {
        ChecksumVerificationResult {
            is_valid: true,
            expected_hash: Some(expected_hash),
            actual_hash: Some(actual_hash),
            error_message: None,
        }
    } else {
        ChecksumVerificationResult {
            is_valid: false,
            expected_hash: Some(expected_hash),
            actual_hash: Some(actual_hash),
            error_message: Some(
                "Downloaded installer failed SHA-256 checksum verification.".to_string(),
            ),
        }
    }
}

pub fn check_for_update(current_version: Option<AppVersion>) -> UpdateCheckResult {
    let current = current_version.unwrap_or_else(AppVersion::current);
    let agent = ureq::AgentBuilder::new().timeout(CHECK_TIMEOUT).build();

    let response = match agent
        .get(LATEST_RELEASE_API_URL)
        .set("User-Agent", &format!("CacheCare/{current}"))
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(_) => {
            return UpdateCheckResult {
                is_update_available: false,
                current_version: current,
                latest_release: None,
            };
        }
    };

    let Ok(json) = response.into_string() else {
        return UpdateCheckResult {
            is_update_available: false,
            current_version: current,
            latest_release: None,
        };
    };

    let Some(release) = parse_latest_release_json(&json) else {
        return UpdateCheckResult {
            is_update_available: false,
            current_version: current,
            latest_release: None,
        };
    };

    let available = release.version > current;
    UpdateCheckResult {
        is_update_available: available,
        current_version: current,
        latest_release: Some(release),
    }
}

pub fn download_and_verify_installer(
    release: &ReleaseInfo,
    mut progress: Option<&mut dyn FnMut(DownloadProgress)>,
) -> InstallerDownloadResult {
    if !is_trusted_release_url(&release.installer_url) {
        return InstallerDownloadResult {
            success: false,
            installer_path: None,
            error_message: Some(
                "Update download URL is not from a trusted GitHub HTTPS host.".to_string(),
            ),
        };
    }

    let Some(checksum_url) = release.checksum_url.as_deref() else {
        return InstallerDownloadResult {
            success: false,
            installer_path: None,
            error_message: Some(format!(
                "This release does not include a trusted {CHECKSUM_ASSET_NAME} checksum file. Please download manually."
            )),
        };
    };

    if !is_trusted_release_url(checksum_url) {
        return InstallerDownloadResult {
            success: false,
            installer_path: None,
            error_message: Some(format!(
                "This release does not include a trusted {CHECKSUM_ASSET_NAME} checksum file. Please download manually."
            )),
        };
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    let user_agent = format!("CacheCare/{}", AppVersion::current());

    let manifest = match download_manifest(&agent, checksum_url, &user_agent) {
        Ok(m) => m,
        Err(msg) => {
            return InstallerDownloadResult {
                success: false,
                installer_path: None,
                error_message: Some(msg),
            };
        }
    };

    if parse_checksum_manifest(&manifest, INSTALLER_ASSET_NAME).is_none() {
        return InstallerDownloadResult {
            success: false,
            installer_path: None,
            error_message: Some(format!(
                "Checksum entry for {INSTALLER_ASSET_NAME} was not found in {CHECKSUM_ASSET_NAME}."
            )),
        };
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temp_path = std::env::temp_dir().join(format!(
        "CacheCare-Update-{}-{stamp}.exe",
        release.version.display_three_part()
    ));

    let resp = match agent
        .get(&release.installer_url)
        .set("User-Agent", &user_agent)
        .call()
    {
        Ok(r) => r,
        Err(err) => {
            return InstallerDownloadResult {
                success: false,
                installer_path: None,
                error_message: Some(format!("Update download failed: {err}")),
            };
        }
    };

    if !is_trusted_release_url(resp.get_url()) {
        return InstallerDownloadResult {
            success: false,
            installer_path: None,
            error_message: Some("Installer redirect pointed to an untrusted host.".to_string()),
        };
    }

    let total_bytes = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok());

    let write_res = (|| -> io::Result<()> {
        let mut reader = resp.into_reader();
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp_path)?;

        let mut buf = [0u8; 65536];
        let mut downloaded = 0u64;
        let mut last_report = Instant::now();

        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            downloaded = downloaded.saturating_add(n as u64);

            if let Some(cb) = progress.as_deref_mut() {
                let now = Instant::now();
                if now.duration_since(last_report) >= PROGRESS_THROTTLE {
                    last_report = now;
                    let percent = total_bytes
                        .filter(|&t| t > 0)
                        .map(|t| ((downloaded as f64) * 100.0 / (t as f64)).min(100.0));
                    cb(DownloadProgress {
                        bytes_downloaded: downloaded,
                        total_bytes,
                        percent,
                    });
                }
            }
        }
        out.flush()?;
        if let Some(cb) = progress.as_deref_mut() {
            cb(DownloadProgress {
                bytes_downloaded: downloaded,
                total_bytes,
                percent: total_bytes.filter(|&t| t > 0).map(|_| 100.0),
            });
        }
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&temp_path);
        return InstallerDownloadResult {
            success: false,
            installer_path: None,
            error_message: Some(format!("Update download failed: {err}")),
        };
    }

    let verification = verify_file_sha256(&temp_path, &manifest, INSTALLER_ASSET_NAME);
    if !verification.is_valid {
        let _ = fs::remove_file(&temp_path);
        return InstallerDownloadResult {
            success: false,
            installer_path: None,
            error_message: Some(
                verification
                    .error_message
                    .unwrap_or_else(|| "Checksum verification failed.".to_string()),
            ),
        };
    }

    InstallerDownloadResult {
        success: true,
        installer_path: Some(temp_path),
        error_message: None,
    }
}

fn download_manifest(
    agent: &ureq::Agent,
    checksum_url: &str,
    user_agent: &str,
) -> Result<String, String> {
    let resp = agent
        .get(checksum_url)
        .set("User-Agent", user_agent)
        .call()
        .map_err(|err| format!("Failed downloading {CHECKSUM_ASSET_NAME}: {err}"))?;

    if !is_trusted_release_url(resp.get_url()) {
        return Err("Checksum redirect pointed to an untrusted host.".to_string());
    }

    if let Some(len) = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<usize>().ok())
    {
        if len > MAX_MANIFEST_BYTES {
            return Err(format!(
                "{CHECKSUM_ASSET_NAME} exceeded the maximum allowed size."
            ));
        }
    }

    let mut data = Vec::new();
    resp.into_reader()
        .take((MAX_MANIFEST_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|err| format!("Failed reading {CHECKSUM_ASSET_NAME}: {err}"))?;

    if data.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "{CHECKSUM_ASSET_NAME} exceeded the maximum allowed size."
        ));
    }

    String::from_utf8(data).map_err(|_| format!("{CHECKSUM_ASSET_NAME} is not valid UTF-8."))
}

pub fn launch_installer(installer_path: &Path) -> io::Result<()> {
    let path_str = installer_path.to_string_lossy();
    win_api::shell_open(&path_str, Some("/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS"))
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = hex.as_bytes();
    for i in 0..32 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

fn constant_time_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

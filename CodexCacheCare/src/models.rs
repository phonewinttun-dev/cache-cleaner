use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CacheTarget {
    System,
    Antigravity,
    Codex,
    Developer,
}

impl CacheTarget {
    pub const ALL: [CacheTarget; 4] = [
        CacheTarget::System,
        CacheTarget::Antigravity,
        CacheTarget::Codex,
        CacheTarget::Developer,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            CacheTarget::System => "System & Temp",
            CacheTarget::Antigravity => "Antigravity",
            CacheTarget::Codex => "Codex",
            CacheTarget::Developer => "Dev Caches",
        }
    }

    pub fn header_title(self) -> &'static str {
        match self {
            CacheTarget::System => "System & Temp Care",
            CacheTarget::Antigravity => "Antigravity Cache Care",
            CacheTarget::Codex => "Codex Cache Care",
            CacheTarget::Developer => "Dev Caches Care",
        }
    }

    pub fn subtitle(self, recycle_drives_label: &str) -> String {
        match self {
            CacheTarget::System => format!(
                "Clean Windows temporary files, crash dumps, error reports, and Recycle Bin ({recycle_drives_label})."
            ),
            CacheTarget::Antigravity => {
                "Find rebuildable Antigravity caches and optional caution items to clear."
                    .to_string()
            }
            CacheTarget::Codex => {
                "Find rebuildable Codex files and choose what to clear.".to_string()
            }
            CacheTarget::Developer => {
                "Inspect and clear rebuildable NuGet, npm, Gradle, Maven, and pip package caches."
                    .to_string()
            }
        }
    }

    pub fn protected_data_notice(self) -> &'static str {
        match self {
            CacheTarget::System => "Docker / WSL images, Downloads, personal folders, and locked in-use system files are never deleted. System locations requiring admin run on a best-effort basis.",
            CacheTarget::Antigravity => "Conversations, brain artifacts, knowledge, plugin data, plugin binaries, User settings, Local Storage, Session Storage, Network, Cookies, Service Worker, and MCP configuration are outside cleanup scope.",
            CacheTarget::Codex => "Chats, credentials, settings, browser storage, plugins, and project files are outside cleanup scope.",
            CacheTarget::Developer => "Project source code, installed SDKs, Docker / WSL volumes, and Downloads are outside cleanup scope. Cleared packages re-download on next build.",
        }
    }

    pub fn cleanup_warning_note(self) -> &'static str {
        match self {
            CacheTarget::System => "This permanently deletes the selected items. Locked or protected system files will be skipped safely.",
            CacheTarget::Antigravity => "This permanently deletes the selected items. Close Antigravity before clearing.",
            CacheTarget::Codex => "This permanently deletes the selected items. Close Codex and any Codex CLI sessions before clearing.",
            CacheTarget::Developer => "This permanently deletes the selected package caches. Locked files will be skipped safely.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CacheKind {
    SystemUserTemp,
    SystemWindowsTemp,
    SystemWindowsUpdate,
    SystemCrashAndWer,
    SystemRecycleBin,
    AntigravityDesktop,
    AntigravityApp,
    AntigravityAgent,
    AntigravityWorktrees,
    AntigravityIndexedDb,
    Desktop,
    Backups,
    Models,
    DevNuGet,
    DevNpm,
    DevGradle,
    DevMaven,
    DevPip,
}

#[derive(Debug, Clone)]
pub struct CategoryDescriptor {
    pub target: CacheTarget,
    pub kind: CacheKind,
    pub title: String,
    pub description: String,
    pub warning: String,
    pub is_caution: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheFile {
    pub kind: CacheKind,
    pub path: PathBuf,
    pub root_path: PathBuf,
    pub bytes: u64,
    pub created_filetime: u64,
    pub modified_filetime: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecycleBinStats {
    pub item_count: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub files: Vec<CacheFile>,
    pub skipped: Vec<String>,
    pub recycle_bin: Option<RecycleBinStats>,
}

impl ScanResult {
    pub fn category_stats(&self, kind: CacheKind) -> (u64, u64) {
        if kind == CacheKind::SystemRecycleBin {
            return self
                .recycle_bin
                .map(|rb| (rb.item_count, rb.bytes))
                .unwrap_or((0, 0));
        }
        let mut count = 0u64;
        let mut bytes = 0u64;
        for file in &self.files {
            if file.kind == kind {
                count += 1;
                bytes = bytes.saturating_add(file.bytes);
            }
        }
        (count, bytes)
    }

    pub fn total_items_and_bytes(&self) -> (u64, u64) {
        let file_bytes: u64 = self.files.iter().map(|f| f.bytes).sum();
        let rb_items = self.recycle_bin.map(|rb| rb.item_count).unwrap_or(0);
        let rb_bytes = self.recycle_bin.map(|rb| rb.bytes).unwrap_or(0);
        (
            (self.files.len() as u64).saturating_add(rb_items),
            file_bytes.saturating_add(rb_bytes),
        )
    }
}

#[derive(Debug, Clone)]
pub struct OperationProgress {
    pub phase: String,
    pub processed_items: usize,
    pub total_items: usize,
    pub bytes_processed: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupOutcome {
    pub target_running: bool,
    pub cancelled: bool,
    pub removed_files: usize,
    pub removed_bytes: u64,
    pub skipped_files: usize,
    pub skipped_bytes: u64,
    pub pruned_directories: usize,
    pub recycle_bin_emptied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriveSpaceInfo {
    pub drive_name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f64,
}

pub fn build_category_descriptors(
    windows_dir: &str,
    recycle_drives_label: &str,
) -> Vec<CategoryDescriptor> {
    let windows_temp_path = format!(
        "{}\\Temp",
        windows_dir.trim_end_matches(['\\', '/'])
    );

    vec![
        CategoryDescriptor {
            target: CacheTarget::System,
            kind: CacheKind::SystemUserTemp,
            title: "User temp files".to_string(),
            description: "Temporary files under your active %TEMP% and user Temp directories."
                .to_string(),
            warning: "Files currently locked by running apps will be skipped automatically."
                .to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::System,
            kind: CacheKind::SystemWindowsTemp,
            title: "Windows temp files".to_string(),
            description: format!(
                "System temporary files under {windows_temp_path} (best-effort without admin)."
            ),
            warning: "Locked or administrator-protected files will be skipped automatically."
                .to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::System,
            kind: CacheKind::SystemWindowsUpdate,
            title: "Windows Update download cache".to_string(),
            description:
                "Downloaded update files under SoftwareDistribution\\Download (best-effort)."
                    .to_string(),
            warning:
                "Active or administrator-protected update files will be skipped automatically."
                    .to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::System,
            kind: CacheKind::SystemCrashAndWer,
            title: "Crash dumps & error reports".to_string(),
            description:
                "Local CrashDumps, Windows Minidump, and Windows Error Reporting files.".to_string(),
            warning: "Saved crash dumps and error reports will be deleted permanently.".to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::System,
            kind: CacheKind::SystemRecycleBin,
            title: format!("Recycle Bin ({recycle_drives_label})"),
            description: format!(
                "Items currently in the Windows Recycle Bin on detected local fixed drives ({recycle_drives_label})."
            ),
            warning: format!(
                "CAUTION: Permanently empties the Recycle Bin on detected local fixed drives ({recycle_drives_label}). Deleted items cannot be restored."
            ),
            is_caution: true,
        },
        CategoryDescriptor {
            target: CacheTarget::Antigravity,
            kind: CacheKind::AntigravityDesktop,
            title: "Desktop & webview cache".to_string(),
            description: "Cached web content, GPU/shader caches, timestamped backups, and embedded webview partition caches.".to_string(),
            warning: "Desktop and webview caches will be rebuilt on next launch.".to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Antigravity,
            kind: CacheKind::AntigravityApp,
            title: "App, extension & crash cache".to_string(),
            description:
                "Cached V8 code data, extension packages, application logs, and Crashpad dumps."
                    .to_string(),
            warning: "Crash dumps and extension caches will be removed permanently.".to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Antigravity,
            kind: CacheKind::AntigravityAgent,
            title: "Agent runtime cache".to_string(),
            description:
                "Rebuildable Antigravity runtime cache, crashes, browser recordings, and agent logs."
                    .to_string(),
            warning: "Runtime cache, recordings, and agent logs will be removed permanently."
                .to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Antigravity,
            kind: CacheKind::AntigravityWorktrees,
            title: "Agent worktrees".to_string(),
            description:
                "Git worktrees created by agent tasks under .gemini\\antigravity\\worktrees."
                    .to_string(),
            warning: "CAUTION: Deletes ALL folders inside worktrees. Any uncommitted or unmerged code changes inside those worktrees will be permanently lost.".to_string(),
            is_caution: true,
        },
        CategoryDescriptor {
            target: CacheTarget::Antigravity,
            kind: CacheKind::AntigravityIndexedDb,
            title: "Webview IndexedDB".to_string(),
            description: "IndexedDB databases inside embedded webview Partitions folders."
                .to_string(),
            warning: "CAUTION: Clears local app state, cached drafts, and possibly sign-in state inside Antigravity embedded webviews.".to_string(),
            is_caution: true,
        },
        CategoryDescriptor {
            target: CacheTarget::Codex,
            kind: CacheKind::Desktop,
            title: "Desktop cache".to_string(),
            description: "Cached web content, scripts, and graphics.".to_string(),
            warning: "Desktop caches will be rebuilt on next launch.".to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Codex,
            kind: CacheKind::Backups,
            title: "Previous cache copies".to_string(),
            description: "Timestamped backups of desktop cache folders.".to_string(),
            warning: "Old cache backup folders will be removed permanently.".to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Codex,
            kind: CacheKind::Models,
            title: "Model catalog".to_string(),
            description: "Cached model metadata from Codex home.".to_string(),
            warning: "Model catalog metadata will be re-fetched on next launch.".to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Developer,
            kind: CacheKind::DevNuGet,
            title: "NuGet package caches".to_string(),
            description: "Global packages, HTTP v3-cache, and NuGetScratch temp folders."
                .to_string(),
            warning:
                "Future .NET builds and restores will re-download NuGet packages from the internet."
                    .to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Developer,
            kind: CacheKind::DevNpm,
            title: "npm cache".to_string(),
            description: "Local and roaming npm download caches.".to_string(),
            warning: "Future npm installs will re-download packages from the internet.".to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Developer,
            kind: CacheKind::DevGradle,
            title: "Gradle caches".to_string(),
            description: "Downloaded dependencies and build caches under .gradle\\caches."
                .to_string(),
            warning:
                "Future Gradle/Android builds will re-download dependencies from the internet."
                    .to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Developer,
            kind: CacheKind::DevMaven,
            title: "Maven repository".to_string(),
            description: "Cached Maven artifacts under .m2\\repository.".to_string(),
            warning: "Future Maven builds will re-download dependencies from the internet."
                .to_string(),
            is_caution: false,
        },
        CategoryDescriptor {
            target: CacheTarget::Developer,
            kind: CacheKind::DevPip,
            title: "pip cache".to_string(),
            description: "Python wheel and HTTP download cache under AppData\\Local\\pip\\Cache."
                .to_string(),
            warning: "Future pip installs will re-download packages from the internet.".to_string(),
            is_caution: false,
        },
    ]
}

pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    if bytes < 1024 {
        format!("{} B", format_number(bytes))
    } else if (bytes as f64) < MB {
        format!("{:.1} KB", (bytes as f64) / KB)
    } else if (bytes as f64) < GB {
        format!("{:.1} MB", (bytes as f64) / MB)
    } else {
        format!("{:.1} GB", (bytes as f64) / GB)
    }
}

pub fn format_number(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

pub fn sort_category_files_largest_first(files: &[CacheFile], kind: CacheKind) -> Vec<usize> {
    let mut indices: Vec<usize> = files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| if f.kind == kind { Some(i) } else { None })
        .collect();
    indices.sort_unstable_by(|&a, &b| files[b].bytes.cmp(&files[a].bytes));
    indices
}

pub fn filter_sorted_indices(
    files: &[CacheFile],
    sorted_indices: &[usize],
    query: &str,
) -> Vec<usize> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return sorted_indices.to_vec();
    }
    let needle = trimmed.to_ascii_lowercase();
    sorted_indices
        .iter()
        .copied()
        .filter(|&idx| {
            let path_str = files[idx].path.to_string_lossy();
            path_str.to_ascii_lowercase().contains(&needle)
        })
        .collect()
}

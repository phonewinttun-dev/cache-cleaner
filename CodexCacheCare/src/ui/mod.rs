pub mod dashboard;
pub mod modals;

use std::collections::{HashSet, VecDeque};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect,
    InvalidateRect, RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor, HBRUSH, HDC,
    HFONT, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_LISTVIEW_CLASSES, ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES,
    ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, NMHDR, TCN_SELCHANGE,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, LoadCursorW, LoadIconW, MessageBoxW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA, HMENU, IDC_ARROW, IDI_APPLICATION, MB_ICONWARNING,
    MB_OK, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOWMAXIMIZED, WM_APP, WM_COMMAND, WM_CREATE,
    WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_NOTIFY,
    WM_PAINT, WM_SIZE, WNDCLASSEXW, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use codex_cache_care::cleaner;
use codex_cache_care::env::{self, DeviceEnvironment};
use codex_cache_care::models::{
    build_category_descriptors, format_number, format_size, CacheFile, CacheKind, CacheTarget,
    CategoryDescriptor, CleanupOutcome, DriveSpaceInfo, OperationProgress, ScanResult,
};
use codex_cache_care::scanner::{self, ScanError};
use codex_cache_care::updater::{self, DownloadProgress, InstallerDownloadResult, ReleaseInfo};
use codex_cache_care::win_api::{self, to_wide_str};

use self::dashboard::{
    DashboardControls, IDC_BTN_CANCEL, IDC_BTN_DISMISS_UPDATE, IDC_BTN_RELEASE_NOTES, IDC_BTN_REVIEW,
    IDC_BTN_SCAN, IDC_BTN_UPDATE_NOW, IDC_CHECK_BASE, IDC_TAB, IDC_VIEW_BASE, MAX_CATEGORY_SLOTS,
};

pub const WM_APP_EVENT: u32 = WM_APP + 1;

const BG_COLOR: COLORREF = 0x00F6_F4F3; // RGB(243, 244, 246)
const CARD_COLOR: COLORREF = 0x00FF_FFFF; // RGB(255, 255, 255)
const BORDER_COLOR: COLORREF = 0x00DB_D5D1; // RGB(209, 213, 219)
const TEXT_DARK: COLORREF = 0x0027_1811; // RGB(17, 24, 39)
const TEXT_MUTED: COLORREF = 0x0063_554B; // RGB(75, 85, 99)
const TEXT_CAUTION: COLORREF = 0x0012_349A; // RGB(154, 52, 18) (#9A3412, 6.7:1 on white)
const TEXT_ERROR: COLORREF = 0x001C_1CB9; // RGB(185, 28, 28)

pub enum WorkerEvent {
    ScanProgress(OperationProgress),
    ScanCompleted {
        target: CacheTarget,
        result: Result<ScanResult, ScanError>,
    },
    CleanupProgress(OperationProgress),
    CleanupCompleted {
        target: CacheTarget,
        free_before: Option<u64>,
        outcome: CleanupOutcome,
    },
    UpdateChecked(Option<ReleaseInfo>),
    UpdateDownloadProgress(DownloadProgress),
    UpdateDownloadCompleted(InstallerDownloadResult),
}

pub struct UiFonts {
    pub title: HFONT,
    pub bold: HFONT,
    pub regular: HFONT,
    pub small: HFONT,
}

impl UiFonts {
    pub fn create(dpi: u32) -> Self {
        Self {
            title: make_font(dpi, 24, 700),
            bold: make_font(dpi, 13, 600),
            regular: make_font(dpi, 12, 400),
            small: make_font(dpi, 11, 400),
        }
    }

    pub fn destroy(&mut self) {
        for f in [self.title, self.bold, self.regular, self.small] {
            if !f.is_null() {
                // SAFETY: Each HFONT was created by CreateFontW and destroyed once.
                unsafe { DeleteObject(f) };
            }
        }
        self.title = ptr::null_mut();
        self.bold = ptr::null_mut();
        self.regular = ptr::null_mut();
        self.small = ptr::null_mut();
    }
}

fn make_font(dpi: u32, pt: i32, weight: i32) -> HFONT {
    let height = -((pt * dpi as i32 + 36) / 72);
    let face = to_wide_str("Segoe UI");
    // SAFETY: face is NUL-terminated UTF-16 font name.
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            face.as_ptr(),
        )
    }
}

pub struct AppState {
    pub hwnd: HWND,
    pub hinstance: HINSTANCE,
    pub dpi: u32,
    pub fonts: UiFonts,
    pub bg_brush: HBRUSH,
    pub card_brush: HBRUSH,
    pub device: DeviceEnvironment,
    pub descriptors: Vec<CategoryDescriptor>,
    pub active_target: CacheTarget,
    pub scan: ScanResult,
    pub has_scan: bool,
    pub selected_kinds: HashSet<CacheKind>,
    pub is_busy: bool,
    pub is_updating: bool,
    pub active_cancel: Option<Arc<AtomicBool>>,
    pub available_update: Option<ReleaseInfo>,
    pub update_banner_visible: bool,
    pub update_banner_text: String,
    pub update_error: bool,
    pub drive_space: Option<DriveSpaceInfo>,
    pub last_freed_delta: Option<i64>,
    pub status_text: String,
    pub progress_text: String,
    pub queue: Arc<Mutex<VecDeque<WorkerEvent>>>,
    pub controls: DashboardControls,
}

impl AppState {
    fn new(hinstance: HINSTANCE) -> Self {
        let device = DeviceEnvironment::discover();
        let recycle_label = env::format_drive_list(&device.recycle_bin_drives);
        let descriptors = build_category_descriptors(&device.windows_dir, &recycle_label);
        let drive_space = win_api::get_drive_space(&device.system_drive_root).ok();

        // SAFETY: CreateSolidBrush returns valid GDI HBRUSH handles freed in Drop.
        let bg_brush = unsafe { CreateSolidBrush(BG_COLOR) };
        let card_brush = unsafe { CreateSolidBrush(CARD_COLOR) };

        Self {
            hwnd: ptr::null_mut(),
            hinstance,
            dpi: 96,
            fonts: UiFonts::create(96),
            bg_brush,
            card_brush,
            device,
            descriptors,
            active_target: CacheTarget::System,
            scan: ScanResult::default(),
            has_scan: false,
            selected_kinds: HashSet::new(),
            is_busy: false,
            is_updating: false,
            active_cancel: None,
            available_update: None,
            update_banner_visible: false,
            update_banner_text: String::new(),
            update_error: false,
            drive_space,
            last_freed_delta: None,
            status_text: "Ready to scan. Select a target tab and click Scan cache.".to_string(),
            progress_text: String::new(),
            queue: Arc::new(Mutex::new(VecDeque::new())),
            controls: DashboardControls::default(),
        }
    }

    pub fn scale(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    pub fn active_categories(&self) -> Vec<CategoryDescriptor> {
        self.descriptors
            .iter()
            .filter(|d| d.target == self.active_target)
            .cloned()
            .collect()
    }

    fn post_event(hwnd_raw: isize, queue: &Arc<Mutex<VecDeque<WorkerEvent>>>, event: WorkerEvent) {
        if let Ok(mut q) = queue.lock() {
            q.push_back(event);
        }
        // SAFETY: hwnd_raw is the live main window handle; WM_APP_EVENT wakes the message loop.
        unsafe {
            PostMessageW(hwnd_raw as HWND, WM_APP_EVENT, 0, 0);
        }
    }

    fn start_background_update_check(&self) {
        let hwnd_raw = self.hwnd as isize;
        let queue = Arc::clone(&self.queue);
        thread::spawn(move || {
            let result = updater::check_for_update(None);
            let release = if result.is_update_available {
                result.latest_release
            } else {
                None
            };
            Self::post_event(hwnd_raw, &queue, WorkerEvent::UpdateChecked(release));
        });
    }

    fn start_scan(&mut self) {
        if self.is_busy {
            return;
        }
        let target = self.active_target;
        let device = self.device.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Some(Arc::clone(&cancel));
        self.is_busy = true;
        self.progress_text = format!("Scanning {}...", target.display_name());
        self.status_text = format!(
            "Scanning cache in known {} locations...",
            target.display_name()
        );
        dashboard::sync_ui(self);

        let hwnd_raw = self.hwnd as isize;
        let queue = Arc::clone(&self.queue);
        thread::spawn(move || {
            let mut progress_cb = |p: OperationProgress| {
                Self::post_event(hwnd_raw, &queue, WorkerEvent::ScanProgress(p));
            };
            let result = scanner::scan_target(&device, target, Some(&cancel), Some(&mut progress_cb));
            Self::post_event(
                hwnd_raw,
                &queue,
                WorkerEvent::ScanCompleted { target, result },
            );
        });
    }

    fn cancel_active_operation(&mut self) {
        if let Some(cancel) = &self.active_cancel {
            cancel.store(true, Ordering::Relaxed);
            self.progress_text = "Cancelling...".to_string();
            dashboard::sync_ui(self);
        }
    }

    fn open_view_files(&mut self, slot: usize) {
        if self.is_busy || !self.has_scan {
            return;
        }
        let cats = self.active_categories();
        let Some(cat) = cats.get(slot) else {
            return;
        };
        let (count, _) = self.scan.category_stats(cat.kind);
        if count == 0 {
            return;
        }
        modals::show_view_files_modal(
            self.hwnd,
            self.hinstance,
            self.dpi,
            &self.fonts,
            cat,
            &self.scan,
            &self.device,
        );
    }

    fn open_review_and_cleanup(&mut self) {
        if self.is_busy || !self.has_scan {
            return;
        }
        let cats = self.active_categories();
        let selected_groups: Vec<CategoryDescriptor> = cats
            .into_iter()
            .filter(|c| {
                self.selected_kinds.contains(&c.kind) && self.scan.category_stats(c.kind).0 > 0
            })
            .collect();

        if selected_groups.is_empty() {
            return;
        }

        let confirmed = modals::show_review_cleanup_modal(
            self.hwnd,
            self.hinstance,
            self.dpi,
            &self.fonts,
            self.active_target,
            &selected_groups,
            &self.scan,
        );
        if !confirmed {
            return;
        }

        let files: Vec<CacheFile> = self
            .scan
            .files
            .iter()
            .filter(|f| self.selected_kinds.contains(&f.kind))
            .cloned()
            .collect();
        let empty_recycle_bin = self.selected_kinds.contains(&CacheKind::SystemRecycleBin)
            && self
                .scan
                .recycle_bin
                .is_some_and(|rb| rb.item_count > 0);
        if files.is_empty() && !empty_recycle_bin {
            return;
        }

        let free_before = win_api::get_drive_space(&self.device.system_drive_root)
            .ok()
            .map(|d| d.free_bytes);

        let target = self.active_target;
        let drives = self.device.recycle_bin_drives.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Some(Arc::clone(&cancel));
        self.is_busy = true;
        self.progress_text = format!("Cleaning {}...", target.display_name());
        self.status_text = format!("Removing selected {} items...", target.display_name());
        dashboard::sync_ui(self);

        let hwnd_raw = self.hwnd as isize;
        let queue = Arc::clone(&self.queue);
        thread::spawn(move || {
            let mut progress_cb = |p: OperationProgress| {
                Self::post_event(hwnd_raw, &queue, WorkerEvent::CleanupProgress(p));
            };
            let outcome = cleaner::delete_batch(
                target,
                &files,
                empty_recycle_bin,
                Some(&drives),
                Some(&cancel),
                Some(&mut progress_cb),
            );
            Self::post_event(
                hwnd_raw,
                &queue,
                WorkerEvent::CleanupCompleted {
                    target,
                    free_before,
                    outcome,
                },
            );
        });
    }

    fn start_update_download(&mut self) {
        if self.is_busy || self.is_updating {
            return;
        }
        let Some(release) = self.available_update.clone() else {
            return;
        };
        self.is_updating = true;
        self.update_error = false;
        self.update_banner_text = format!(
            "Downloading {}... Verifying SHA-256 checksum.",
            release.tag_name
        );
        dashboard::sync_ui(self);

        let hwnd_raw = self.hwnd as isize;
        let queue = Arc::clone(&self.queue);
        thread::spawn(move || {
            let mut progress_cb = |p: DownloadProgress| {
                Self::post_event(hwnd_raw, &queue, WorkerEvent::UpdateDownloadProgress(p));
            };
            let res = updater::download_and_verify_installer(&release, Some(&mut progress_cb));
            Self::post_event(hwnd_raw, &queue, WorkerEvent::UpdateDownloadCompleted(res));
        });
    }

    fn open_release_notes(&self) {
        let url = self
            .available_update
            .as_ref()
            .map_or(updater::LATEST_RELEASE_PAGE_URL, |r| {
                r.release_notes_url.as_str()
            });
        let _ = win_api::shell_open(url, None);
    }

    fn switch_target(&mut self, next: CacheTarget) {
        if self.is_busy || next == self.active_target {
            return;
        }
        self.active_target = next;
        self.scan = ScanResult::default();
        self.has_scan = false;
        self.selected_kinds.clear();
        self.status_text = format!(
            "Scan {} cache to see available files and sizes.",
            next.display_name()
        );
        dashboard::sync_ui(self);
        // SAFETY: Redraw cards when active category row count changes.
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 1) };
    }

    fn drain_events(&mut self) {
        let drained: Vec<WorkerEvent> = match self.queue.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => return,
        };

        for ev in drained {
            match ev {
                WorkerEvent::ScanProgress(p) => {
                    self.progress_text = format!(
                        "{}... {} files found · {}",
                        p.phase,
                        format_number(p.processed_items as u64),
                        format_size(p.bytes_processed)
                    );
                    dashboard::set_progress_state(self, 0, 0, true);
                }
                WorkerEvent::ScanCompleted { target, result } => {
                    self.is_busy = false;
                    self.active_cancel = None;
                    if target == self.active_target {
                        match result {
                            Ok(scan) => {
                                self.selected_kinds.clear();
                                for cat in self.active_categories() {
                                    let (count, _) = scan.category_stats(cat.kind);
                                    if count > 0 && !cat.is_caution {
                                        self.selected_kinds.insert(cat.kind);
                                    }
                                }
                                let (total_items, total_bytes) = scan.total_items_and_bytes();
                                let skipped = scan.skipped.len();
                                self.scan = scan;
                                self.has_scan = true;
                                self.status_text = if skipped == 0 {
                                    format!(
                                        "Scan complete · {} items ({}) available. Select categories or click View files.",
                                        format_number(total_items),
                                        format_size(total_bytes)
                                    )
                                } else {
                                    format!(
                                        "Scan completed with {} skipped linked/inaccessible paths · {} items ({}) found.",
                                        format_number(skipped as u64),
                                        format_number(total_items),
                                        format_size(total_bytes)
                                    )
                                };
                            }
                            Err(ScanError::Cancelled) => {
                                self.scan = ScanResult::default();
                                self.has_scan = false;
                                self.selected_kinds.clear();
                                self.status_text =
                                    "Scan cancelled. No files were modified.".to_string();
                            }
                        }
                    }
                    self.progress_text.clear();
                    dashboard::sync_ui(self);
                }
                WorkerEvent::CleanupProgress(p) => {
                    if p.total_items > 0 {
                        self.progress_text = format!(
                            "{}... {} / {} files · {}",
                            p.phase,
                            format_number(p.processed_items as u64),
                            format_number(p.total_items as u64),
                            format_size(p.bytes_processed)
                        );
                        dashboard::set_progress_state(
                            self,
                            p.processed_items as u32,
                            p.total_items as u32,
                            false,
                        );
                    } else {
                        self.progress_text = format!("{}...", p.phase);
                        dashboard::set_progress_state(self, 0, 0, true);
                    }
                }
                WorkerEvent::CleanupCompleted {
                    target,
                    free_before,
                    outcome,
                } => {
                    self.is_busy = false;
                    self.active_cancel = None;
                    self.progress_text.clear();

                    if outcome.target_running {
                        let msg = if target == CacheTarget::Antigravity {
                            "Antigravity is still running. Exit Antigravity, then try again."
                        } else {
                            "Codex is still running. Exit Codex and any Codex CLI sessions, then try again."
                        };
                        self.status_text = msg.to_string();
                        let title = to_wide_str("Application is running");
                        let body = to_wide_str(msg);
                        // SAFETY: hwnd is valid and strings are NUL-terminated UTF-16.
                        unsafe {
                            MessageBoxW(
                                self.hwnd,
                                body.as_ptr(),
                                title.as_ptr(),
                                MB_OK | MB_ICONWARNING,
                            );
                        }
                        dashboard::sync_ui(self);
                        continue;
                    }

                    if let Ok(info) = win_api::get_drive_space(&self.device.system_drive_root) {
                        if let Some(before) = free_before {
                            self.last_freed_delta = Some(info.free_bytes as i64 - before as i64);
                        }
                        self.drive_space = Some(info);
                    }

                    self.scan = ScanResult::default();
                    self.has_scan = false;
                    self.selected_kinds.clear();

                    let mut parts = Vec::new();
                    if outcome.cancelled {
                        parts.push(format!(
                            "Cancelled · {} files removed ({})",
                            format_number(outcome.removed_files as u64),
                            format_size(outcome.removed_bytes)
                        ));
                    } else {
                        parts.push(format!(
                            "{} files removed ({})",
                            format_number(outcome.removed_files as u64),
                            format_size(outcome.removed_bytes)
                        ));
                    }
                    if outcome.recycle_bin_emptied {
                        parts.push(format!(
                            "Recycle Bin ({}) emptied",
                            env::format_drive_list(&self.device.recycle_bin_drives)
                        ));
                    }
                    if outcome.pruned_directories > 0 {
                        parts.push(format!(
                            "{} empty folders removed",
                            format_number(outcome.pruned_directories as u64)
                        ));
                    }
                    if outcome.skipped_files > 0 {
                        parts.push(format!(
                            "{} files ({}) skipped (locked, changed, or protected)",
                            format_number(outcome.skipped_files as u64),
                            format_size(outcome.skipped_bytes)
                        ));
                    }
                    self.status_text = parts.join(" · ");
                    dashboard::sync_ui(self);
                }
                WorkerEvent::UpdateChecked(maybe_release) => {
                    if let Some(release) = maybe_release {
                        self.update_banner_text = format!(
                            "CacheCare {} is available (you are running v{}).",
                            release.tag_name,
                            updater::AppVersion::current().display_three_part()
                        );
                        self.available_update = Some(release);
                        self.update_banner_visible = true;
                        self.update_error = false;
                        dashboard::layout_controls(self);
                        dashboard::sync_ui(self);
                        // SAFETY: Redraw cards after banner shifts layout downward.
                        unsafe { InvalidateRect(self.hwnd, ptr::null(), 1) };
                    }
                }
                WorkerEvent::UpdateDownloadProgress(p) => {
                    self.update_banner_text = match (p.total_bytes, p.percent) {
                        (Some(total), Some(pct)) => format!(
                            "Downloading update: {} of {} ({:.0}%)",
                            format_size(p.bytes_downloaded),
                            format_size(total),
                            pct
                        ),
                        _ => format!("Downloading update: {}...", format_size(p.bytes_downloaded)),
                    };
                    dashboard::sync_ui(self);
                }
                WorkerEvent::UpdateDownloadCompleted(res) => {
                    self.is_updating = false;
                    if res.success {
                        if let Some(path) = res.installer_path {
                            match updater::launch_installer(&path) {
                                Ok(()) => {
                                    // SAFETY: Closing main window cleanly exits the app so installer can upgrade.
                                    unsafe { DestroyWindow(self.hwnd) };
                                    return;
                                }
                                Err(err) => {
                                    self.update_error = true;
                                    self.update_banner_text = format!(
                                        "Could not launch installer: {err}. Use View release notes to download manually."
                                    );
                                }
                            }
                        }
                    } else {
                        self.update_error = true;
                        self.update_banner_text = res.error_message.unwrap_or_else(|| {
                            "Update verification failed. Download manually from GitHub Releases."
                                .to_string()
                        });
                    }
                    dashboard::sync_ui(self);
                }
            }
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.fonts.destroy();
        if !self.bg_brush.is_null() {
            // SAFETY: bg_brush was created by CreateSolidBrush.
            unsafe { DeleteObject(self.bg_brush) };
        }
        if !self.card_brush.is_null() {
            // SAFETY: card_brush was created by CreateSolidBrush.
            unsafe { DeleteObject(self.card_brush) };
        }
    }
}

pub fn run() {
    // SAFETY: Explicit PerMonitorV2 DPI awareness before creating any window (defense-in-depth alongside app.manifest).
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let icc = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_TAB_CLASSES | ICC_PROGRESS_CLASS | ICC_LISTVIEW_CLASSES,
    };
    // SAFETY: icc.dwSize is initialized to struct size.
    unsafe { InitCommonControlsEx(&icc) };

    // SAFETY: Passing null returns the current module HINSTANCE.
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let class_name = to_wide_str("CacheCareMainWindow");

    // SAFETY: LoadIconW / LoadCursorW with standard IDs are safe.
    let hicon = unsafe { LoadIconW(hinstance, 1 as *const u16) };
    let hicon = if hicon.is_null() {
        // SAFETY: Standard system icon fallback.
        unsafe { LoadIconW(ptr::null_mut(), IDI_APPLICATION) }
    } else {
        hicon
    };
    // SAFETY: Standard arrow cursor.
    let hcursor = unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) };

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: hicon,
        hCursor: hcursor,
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: hicon,
    };

    // SAFETY: wc is valid and class_name is NUL-terminated.
    if unsafe { RegisterClassExW(&wc) } == 0 {
        return;
    }

    let state = Box::new(AppState::new(hinstance));
    let state_ptr = Box::into_raw(state);

    let title = to_wide_str("CacheCare");
    // SAFETY: class_name and title are NUL-terminated; state_ptr is passed via lpParam and reclaimed in WM_DESTROY.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1160,
            820,
            ptr::null_mut(),
            ptr::null_mut() as HMENU,
            hinstance,
            state_ptr.cast(),
        )
    };

    if hwnd.is_null() {
        // SAFETY: Window creation failed before WM_CREATE claimed state_ptr.
        unsafe { drop(Box::from_raw(state_ptr)) };
        return;
    }

    // SAFETY: hwnd is a valid top-level window.
    unsafe { ShowWindow(hwnd, SW_SHOWMAXIMIZED) };

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: Standard Win32 message loop for the current thread.
    while unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn paint_card(hdc: HDC, rect: RECT, radius: i32, card_brush: HBRUSH) {
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return;
    }
    let pen = CreatePen(PS_SOLID, 1, BORDER_COLOR);
    let old_pen = SelectObject(hdc, pen);
    let old_brush = SelectObject(hdc, card_brush);
    RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, radius, radius);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        // SAFETY: lparam points to CREATESTRUCTW during WM_CREATE.
        let cs = &*(lparam as *const CREATESTRUCTW);
        let state_ptr = cs.lpCreateParams as *mut AppState;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let state = &mut *state_ptr;
        state.hwnd = hwnd;
        let dpi = GetDpiForWindow(hwnd);
        if dpi >= 96 {
            state.dpi = dpi;
            state.fonts.destroy();
            state.fonts = UiFonts::create(dpi);
        }
        dashboard::create_controls(state);
        dashboard::layout_controls(state);
        dashboard::sync_ui(state);
        state.start_background_update_check();
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_SIZE => {
            dashboard::layout_controls(state);
            InvalidateRect(hwnd, ptr::null(), 1);
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            if new_dpi >= 96 {
                state.dpi = new_dpi;
                state.fonts.destroy();
                state.fonts = UiFonts::create(new_dpi);
                dashboard::apply_fonts(state);
                let suggested = &*(lparam as *const RECT);
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                dashboard::layout_controls(state);
                InvalidateRect(hwnd, ptr::null(), 1);
            }
            0
        }
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(hwnd, &mut rect);
            FillRect(hdc, &rect, state.bg_brush);
            1
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let radius = state.scale(10);
            paint_card(hdc, state.controls.drive_card_rect, radius, state.card_brush);
            paint_card(
                hdc,
                state.controls.categories_card_rect,
                radius,
                state.card_brush,
            );
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            let on_card = state.controls.is_on_card(ctrl);
            SetBkMode(hdc, TRANSPARENT as i32);
            SetBkColor(hdc, if on_card { CARD_COLOR } else { BG_COLOR });

            if ctrl == state.controls.update_label && state.update_error {
                SetTextColor(hdc, TEXT_ERROR);
            } else if state.controls.is_caution_desc(state, ctrl) {
                SetTextColor(hdc, TEXT_CAUTION);
            } else if ctrl == state.controls.subtitle
                || ctrl == state.controls.protected_notice
                || ctrl == state.controls.drive_summary
                || state.controls.is_row_desc(ctrl)
            {
                SetTextColor(hdc, TEXT_MUTED);
            } else {
                SetTextColor(hdc, TEXT_DARK);
            }

            if on_card {
                state.card_brush as LRESULT
            } else {
                state.bg_brush as LRESULT
            }
        }
        WM_NOTIFY => {
            let nm = &*(lparam as *const NMHDR);
            if nm.idFrom == IDC_TAB as usize && nm.code == TCN_SELCHANGE {
                if let Some(target) = dashboard::selected_tab_target(state) {
                    state.switch_target(target);
                }
            }
            0
        }
        WM_COMMAND => {
            let ctrl_id = (wparam & 0xFFFF) as u16;
            match ctrl_id {
                IDC_BTN_SCAN => state.start_scan(),
                IDC_BTN_REVIEW => state.open_review_and_cleanup(),
                IDC_BTN_CANCEL => state.cancel_active_operation(),
                IDC_BTN_UPDATE_NOW => state.start_update_download(),
                IDC_BTN_RELEASE_NOTES => state.open_release_notes(),
                IDC_BTN_DISMISS_UPDATE => {
                    if !state.is_updating {
                        state.update_banner_visible = false;
                        dashboard::layout_controls(state);
                        dashboard::sync_ui(state);
                        InvalidateRect(hwnd, ptr::null(), 1);
                    }
                }
                id if (IDC_CHECK_BASE..IDC_CHECK_BASE + MAX_CATEGORY_SLOTS as u16).contains(&id) => {
                    let slot = (id - IDC_CHECK_BASE) as usize;
                    dashboard::toggle_category_slot(state, slot);
                }
                id if (IDC_VIEW_BASE..IDC_VIEW_BASE + MAX_CATEGORY_SLOTS as u16).contains(&id) => {
                    let slot = (id - IDC_VIEW_BASE) as usize;
                    state.open_view_files(slot);
                }
                _ => {}
            }
            0
        }
        WM_APP_EVENT => {
            state.drain_events();
            0
        }
        WM_DESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            // SAFETY: Reclaims Box<AppState> allocated before CreateWindowExW.
            drop(Box::from_raw(state_ptr));
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

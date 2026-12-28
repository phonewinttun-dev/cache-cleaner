use std::ptr;
use std::sync::Once;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, HBRUSH, HDC};
use windows_sys::Win32::UI::Controls::{
    LVCFMT_LEFT, LVCFMT_RIGHT, LVCF_FMT, LVCF_SUBITEM, LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW,
    LVIF_TEXT, LVM_INSERTCOLUMNW, LVM_SETITEMCOUNT, LVN_GETDISPINFOW, LVS_OWNERDATA, LVS_REPORT,
    LVS_SHOWSELALWAYS, LVS_SINGLESEL, NMHDR, NMLVDISPINFOW, WC_LISTVIEWW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, LoadCursorW,
    MoveWindow, RegisterClassExW, SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    TranslateMessage, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CREATESTRUCTW, EN_CHANGE, ES_AUTOHSCROLL,
    ES_MULTILINE, ES_READONLY, GWLP_USERDATA, HMENU, IDC_ARROW, MSG, SW_SHOW, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_NOTIFY, WM_SETFONT, WM_SIZE, WNDCLASSEXW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_CLIENTEDGE, WS_POPUP, WS_SYSMENU,
    WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

use codex_cache_care::env::{self, DeviceEnvironment};
use codex_cache_care::models::{
    filter_sorted_indices, format_number, format_size, sort_category_files_largest_first,
    CacheFile, CacheKind, CacheTarget, CategoryDescriptor, ScanResult,
};
use codex_cache_care::win_api::{format_filetime_local, to_wide_str};

use super::UiFonts;

const IDC_MODAL_SEARCH: u16 = 2001;
const IDC_MODAL_LIST: u16 = 2002;
const IDC_MODAL_CLOSE: u16 = 2003;
const IDC_MODAL_CONFIRM: u16 = 2004;
const SS_LEFT: u32 = 0x0000;
const SS_NOPREFIX: u32 = 0x0080;

fn centered_pos(parent: HWND, width: i32, height: i32) -> (i32, i32) {
    let mut prc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: parent is a valid top-level HWND.
    let ok = unsafe { GetWindowRect(parent, &mut prc) } != 0;
    if ok && prc.right > prc.left && prc.bottom > prc.top {
        let x = prc.left + ((prc.right - prc.left) - width) / 2;
        let y = prc.top + ((prc.bottom - prc.top) - height) / 2;
        (x.max(0), y.max(0))
    } else {
        (100, 100)
    }
}

static REGISTER_VIEW_CLASS: Once = Once::new();
static REGISTER_REVIEW_CLASS: Once = Once::new();

struct ViewFilesState<'a> {
    dpi: u32,
    fonts: &'a UiFonts,
    bg_brush: HBRUSH,
    category: &'a CategoryDescriptor,
    scan: &'a ScanResult,
    device: &'a DeviceEnvironment,
    sorted_indices: Vec<usize>,
    filtered_indices: Vec<usize>,
    total_bytes: u64,
    summary_hwnd: HWND,
    search_hwnd: HWND,
    list_hwnd: HWND,
    close_hwnd: HWND,
    disp_buf: Vec<u16>,
    done: bool,
}

impl ViewFilesState<'_> {
    fn scale(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn update_filter(&mut self) {
        if self.search_hwnd.is_null() || self.list_hwnd.is_null() {
            return;
        }
        let query = read_window_text(self.search_hwnd);
        self.filtered_indices =
            filter_sorted_indices(&self.scan.files, &self.sorted_indices, &query);

        let summary = if query.trim().is_empty() {
            format!(
                "{} files · {} (read-only, sorted largest first)",
                format_number(self.sorted_indices.len() as u64),
                format_size(self.total_bytes)
            )
        } else {
            let filtered_bytes: u64 = self
                .filtered_indices
                .iter()
                .map(|&idx| self.scan.files[idx].bytes)
                .sum();
            format!(
                "Showing {} of {} files · {}",
                format_number(self.filtered_indices.len() as u64),
                format_number(self.sorted_indices.len() as u64),
                format_size(filtered_bytes)
            )
        };
        set_ctrl_text(self.summary_hwnd, &summary);

        // SAFETY: list_hwnd is a virtual LVS_OWNERDATA ListView.
        unsafe {
            SendMessageW(
                self.list_hwnd,
                LVM_SETITEMCOUNT,
                self.filtered_indices.len(),
                0,
            );
        }
    }

    fn layout(&self, hwnd: HWND) {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: hwnd is valid.
        unsafe { GetClientRect(hwnd, &mut rc) };
        let w = (rc.right - rc.left).max(self.scale(520));
        let h = (rc.bottom - rc.top).max(self.scale(380));
        let pad = self.scale(20);
        let cw = w - pad * 2;
        let btn_w = self.scale(110);
        let btn_h = self.scale(36);

        if self.category.kind == CacheKind::SystemRecycleBin {
            move_hwnd(self.summary_hwnd, pad, pad, cw, h - pad * 3 - btn_h);
        } else {
            move_hwnd(self.summary_hwnd, pad, pad, cw, self.scale(28));
            move_hwnd(self.search_hwnd, pad, pad + self.scale(34), cw, self.scale(32));
            let list_y = pad + self.scale(76);
            let list_h = (h - list_y - btn_h - pad * 2).max(self.scale(140));
            move_hwnd(self.list_hwnd, pad, list_y, cw, list_h);
        }
        move_hwnd(self.close_hwnd, w - pad - btn_w, h - pad - btn_h, btn_w, btn_h);
    }
}

pub fn show_view_files_modal(
    parent: HWND,
    hinstance: HINSTANCE,
    dpi: u32,
    fonts: &UiFonts,
    category: &CategoryDescriptor,
    scan: &ScanResult,
    device: &DeviceEnvironment,
) {
    let class_name = to_wide_str("CacheCareViewFilesModal");
    REGISTER_VIEW_CLASS.call_once(|| {
        // SAFETY: Standard modal window class registration.
        unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(view_files_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            RegisterClassExW(&wc);
        }
    });

    let sorted_indices = sort_category_files_largest_first(&scan.files, category.kind);
    let total_bytes: u64 = sorted_indices.iter().map(|&i| scan.files[i].bytes).sum();
    let filtered_indices = sorted_indices.clone();

    // SAFETY: CreateSolidBrush freed before returning.
    let bg_brush = unsafe { CreateSolidBrush(0x00F6_F4F3) };

    let mut state = ViewFilesState {
        dpi,
        fonts,
        bg_brush,
        category,
        scan,
        device,
        sorted_indices,
        filtered_indices,
        total_bytes,
        summary_hwnd: ptr::null_mut(),
        search_hwnd: ptr::null_mut(),
        list_hwnd: ptr::null_mut(),
        close_hwnd: ptr::null_mut(),
        disp_buf: Vec::new(),
        done: false,
    };

    let title = to_wide_str(&format!("{} — Files", category.title));
    let w = (960 * dpi as i32 + 48) / 96;
    let h = (640 * dpi as i32 + 48) / 96;
    let (x, y) = centered_pos(parent, w, h);

    // SAFETY: Modal window owns pointer to stack `state` only for the duration of this modal loop.
    unsafe {
        EnableWindow(parent, 0);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_VISIBLE | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            parent,
            ptr::null_mut(),
            hinstance,
            (&mut state as *mut ViewFilesState<'_>).cast(),
        );
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_SHOW);
            let mut msg: MSG = std::mem::zeroed();
            while !state.done && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
                    DestroyWindow(hwnd);
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        EnableWindow(parent, 1);
        SetActiveWindow(parent);
        DeleteObject(bg_brush);
    }
}

unsafe extern "system" fn view_files_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        let state_ptr = cs.lpCreateParams as *mut ViewFilesState<'_>;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let state = &mut *state_ptr;
        let hinst = cs.hInstance;

        let static_cls = to_wide_str("STATIC");
        let btn_cls = to_wide_str("BUTTON");
        let close_txt = to_wide_str("Close");

        state.close_hwnd = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            close_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            0,
            0,
            96,
            30,
            hwnd,
            IDC_MODAL_CLOSE as usize as HMENU,
            hinst,
            ptr::null(),
        );
        SendMessageW(state.close_hwnd, WM_SETFONT, state.fonts.regular as usize, 1);

        if state.category.kind == CacheKind::SystemRecycleBin {
            let rb = state.scan.recycle_bin.unwrap_or_default();
            let drives = env::format_drive_list(&state.device.recycle_bin_drives);
            let body = format!(
                "{} items · {} across {drives}.\r\n\r\n{}\r\n\r\nRecycle Bin items are managed by Windows Shell. Open Recycle Bin in File Explorer if you want to inspect or restore individual items before emptying.",
                format_number(rb.item_count),
                format_size(rb.bytes),
                state.category.warning
            );
            let wide = to_wide_str(&body);
            state.summary_hwnd = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                wide.as_ptr(),
                WS_CHILD | WS_VISIBLE | SS_NOPREFIX | SS_LEFT,
                0,
                0,
                400,
                200,
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            SendMessageW(state.summary_hwnd, WM_SETFONT, state.fonts.regular as usize, 1);
        } else {
            state.summary_hwnd = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_VISIBLE | SS_NOPREFIX | SS_LEFT,
                0,
                0,
                400,
                24,
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            SendMessageW(state.summary_hwnd, WM_SETFONT, state.fonts.bold as usize, 1);

            let edit_cls = to_wide_str("EDIT");
            state.search_hwnd = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                edit_cls.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                0,
                0,
                400,
                26,
                hwnd,
                IDC_MODAL_SEARCH as usize as HMENU,
                hinst,
                ptr::null(),
            );
            SendMessageW(state.search_hwnd, WM_SETFONT, state.fonts.regular as usize, 1);

            state.list_hwnd = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                WC_LISTVIEWW,
                ptr::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | LVS_REPORT
                    | LVS_OWNERDATA
                    | LVS_SINGLESEL
                    | LVS_SHOWSELALWAYS,
                0,
                0,
                400,
                300,
                hwnd,
                IDC_MODAL_LIST as usize as HMENU,
                hinst,
                ptr::null(),
            );
            SendMessageW(state.list_hwnd, WM_SETFONT, state.fonts.regular as usize, 1);

            insert_column(state.list_hwnd, 0, "File Path", state.scale(600), LVCFMT_LEFT);
            insert_column(state.list_hwnd, 1, "Modified", state.scale(160), LVCFMT_LEFT);
            insert_column(state.list_hwnd, 2, "Size", state.scale(120), LVCFMT_RIGHT);

            state.update_filter();
        }

        state.layout(hwnd);
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ViewFilesState<'_>;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_SIZE => {
            state.layout(hwnd);
            0
        }
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(hwnd, &mut rc);
            FillRect(hdc, &rc, state.bg_brush);
            1
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if id == IDC_MODAL_CLOSE {
                DestroyWindow(hwnd);
            } else if id == IDC_MODAL_SEARCH && code == EN_CHANGE {
                state.update_filter();
            }
            0
        }
        WM_NOTIFY => {
            let nm = &*(lparam as *const NMHDR);
            if nm.idFrom == IDC_MODAL_LIST as usize && nm.code == LVN_GETDISPINFOW {
                let disp = &mut *(lparam as *mut NMLVDISPINFOW);
                if (disp.item.mask & LVIF_TEXT) != 0 {
                    let row_idx = disp.item.iItem as usize;
                    if let Some(&file_idx) = state.filtered_indices.get(row_idx) {
                        let file: &CacheFile = &state.scan.files[file_idx];
                        let text = match disp.item.iSubItem {
                            0 => file.path.to_string_lossy().into_owned(),
                            1 => format_filetime_local(file.modified_filetime),
                            2 => format_size(file.bytes),
                            _ => String::new(),
                        };
                        state.disp_buf = to_wide_str(&text);
                        disp.item.pszText = state.disp_buf.as_mut_ptr();
                    }
                }
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            state.done = true;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

struct ReviewState<'a> {
    dpi: u32,
    fonts: &'a UiFonts,
    bg_brush: HBRUSH,
    summary_text: String,
    edit_hwnd: HWND,
    confirm_hwnd: HWND,
    cancel_hwnd: HWND,
    confirmed: bool,
    done: bool,
}

impl ReviewState<'_> {
    fn scale(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn layout(&self, hwnd: HWND) {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: hwnd is valid.
        unsafe { GetClientRect(hwnd, &mut rc) };
        let w = (rc.right - rc.left).max(self.scale(500));
        let h = (rc.bottom - rc.top).max(self.scale(340));
        let pad = self.scale(20);
        let btn_h = self.scale(36);
        let cancel_w = self.scale(110);
        let confirm_w = self.scale(152);
        let gap = self.scale(12);

        move_hwnd(self.edit_hwnd, pad, pad, w - pad * 2, h - pad * 3 - btn_h);
        move_hwnd(
            self.confirm_hwnd,
            w - pad - cancel_w - gap - confirm_w,
            h - pad - btn_h,
            confirm_w,
            btn_h,
        );
        move_hwnd(
            self.cancel_hwnd,
            w - pad - cancel_w,
            h - pad - btn_h,
            cancel_w,
            btn_h,
        );
    }
}

pub fn show_review_cleanup_modal(
    parent: HWND,
    hinstance: HINSTANCE,
    dpi: u32,
    fonts: &UiFonts,
    target: CacheTarget,
    selected_groups: &[CategoryDescriptor],
    scan: &ScanResult,
) -> bool {
    let class_name = to_wide_str("CacheCareReviewCleanupModal");
    REGISTER_REVIEW_CLASS.call_once(|| {
        // SAFETY: Standard modal class registration.
        unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(review_cleanup_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            RegisterClassExW(&wc);
        }
    });

    let mut lines = Vec::new();
    let mut grand_items = 0u64;
    let mut grand_bytes = 0u64;
    for group in selected_groups {
        let (count, bytes) = scan.category_stats(group.kind);
        if count == 0 {
            continue;
        }
        grand_items = grand_items.saturating_add(count);
        grand_bytes = grand_bytes.saturating_add(bytes);
        let prefix = if group.is_caution { "[CAUTION] " } else { "" };
        lines.push(format!(
            "{prefix}{} · {} items · {}\r\n  {}",
            group.title,
            format_number(count),
            format_size(bytes),
            group.warning
        ));
    }
    lines.push(format!(
        "Total selected: {} items ({})",
        format_number(grand_items),
        format_size(grand_bytes)
    ));
    lines.push(target.cleanup_warning_note().to_string());
    let summary_text = lines.join("\r\n\r\n");

    // SAFETY: Freed before function returns.
    let bg_brush = unsafe { CreateSolidBrush(0x00F6_F4F3) };

    let mut state = ReviewState {
        dpi,
        fonts,
        bg_brush,
        summary_text,
        edit_hwnd: ptr::null_mut(),
        confirm_hwnd: ptr::null_mut(),
        cancel_hwnd: ptr::null_mut(),
        confirmed: false,
        done: false,
    };

    let title = to_wide_str(&format!("Clear selected {} items?", target.display_name()));
    let w = (680 * dpi as i32 + 48) / 96;
    let h = (480 * dpi as i32 + 48) / 96;
    let (x, y) = centered_pos(parent, w, h);

    // SAFETY: Modal window owns stack `state` only during modal loop.
    unsafe {
        EnableWindow(parent, 0);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_VISIBLE | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            parent,
            ptr::null_mut(),
            hinstance,
            (&mut state as *mut ReviewState<'_>).cast(),
        );
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_SHOW);
            let mut msg: MSG = std::mem::zeroed();
            while !state.done && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
                    DestroyWindow(hwnd);
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        EnableWindow(parent, 1);
        SetActiveWindow(parent);
        DeleteObject(bg_brush);
    }

    state.confirmed
}

unsafe extern "system" fn review_cleanup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        let state_ptr = cs.lpCreateParams as *mut ReviewState<'_>;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let state = &mut *state_ptr;
        let hinst = cs.hInstance;

        let edit_cls = to_wide_str("EDIT");
        let body = to_wide_str(&state.summary_text);
        state.edit_hwnd = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            edit_cls.as_ptr(),
            body.as_ptr(),
            WS_CHILD
                | WS_VISIBLE
                | WS_VSCROLL
                | WS_BORDER
                | ES_MULTILINE as u32
                | ES_READONLY as u32,
            0,
            0,
            500,
            300,
            hwnd,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );
        SendMessageW(state.edit_hwnd, WM_SETFONT, state.fonts.regular as usize, 1);

        let btn_cls = to_wide_str("BUTTON");
        let confirm_txt = to_wide_str("Clear selected");
        let cancel_txt = to_wide_str("Cancel");
        state.confirm_hwnd = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            confirm_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            0,
            132,
            30,
            hwnd,
            IDC_MODAL_CONFIRM as usize as HMENU,
            hinst,
            ptr::null(),
        );
        state.cancel_hwnd = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            cancel_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            0,
            0,
            96,
            30,
            hwnd,
            IDC_MODAL_CLOSE as usize as HMENU,
            hinst,
            ptr::null(),
        );
        SendMessageW(state.confirm_hwnd, WM_SETFONT, state.fonts.bold as usize, 1);
        SendMessageW(state.cancel_hwnd, WM_SETFONT, state.fonts.regular as usize, 1);

        state.layout(hwnd);
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ReviewState<'_>;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_SIZE => {
            state.layout(hwnd);
            0
        }
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(hwnd, &mut rc);
            FillRect(hdc, &rc, state.bg_brush);
            1
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            if id == IDC_MODAL_CONFIRM {
                state.confirmed = true;
                DestroyWindow(hwnd);
            } else if id == IDC_MODAL_CLOSE {
                state.confirmed = false;
                DestroyWindow(hwnd);
            }
            0
        }
        WM_CLOSE => {
            state.confirmed = false;
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            state.done = true;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn insert_column(list: HWND, idx: i32, title: &str, width: i32, fmt: i32) {
    let mut wide = to_wide_str(title);
    let col = LVCOLUMNW {
        mask: LVCF_FMT | LVCF_WIDTH | LVCF_TEXT | LVCF_SUBITEM,
        fmt,
        cx: width,
        pszText: wide.as_mut_ptr(),
        cchTextMax: 0,
        iSubItem: idx,
        iImage: 0,
        iOrder: 0,
        cxMin: 0,
        cxDefault: 0,
        cxIdeal: 0,
    };
    SendMessageW(list, LVM_INSERTCOLUMNW, idx as usize, (&col as *const LVCOLUMNW) as isize);
}

fn read_window_text(hwnd: HWND) -> String {
    // SAFETY: Standard Win32 text length + read into buffer.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..copied as usize])
        }
    }
}

fn set_ctrl_text(hwnd: HWND, text: &str) {
    if !hwnd.is_null() {
        let wide = to_wide_str(text);
        // SAFETY: wide is NUL-terminated UTF-16.
        unsafe { SetWindowTextW(hwnd, wide.as_ptr()) };
    }
}

fn move_hwnd(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    if !hwnd.is_null() {
        // SAFETY: Valid child HWND.
        unsafe { MoveWindow(hwnd, x, y, w.max(1), h.max(1), 1) };
    }
}

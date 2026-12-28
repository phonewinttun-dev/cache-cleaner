use std::ptr;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::HFONT;
use windows_sys::Win32::UI::Controls::{
    PBM_SETMARQUEE, PBM_SETPOS, PBM_SETRANGE32, PBS_MARQUEE, PROGRESS_CLASSW, TCIF_TEXT,
    TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL, WC_TABCONTROLW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClientRect, GetWindowLongPtrW, MoveWindow, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON,
    GWL_STYLE, HMENU, SW_HIDE, SW_SHOW, WM_SETFONT, WS_CHILD, WS_TABSTOP,
    WS_VISIBLE,
};

use codex_cache_care::env;
use codex_cache_care::models::{format_number, format_size, CacheTarget};
use codex_cache_care::win_api::to_wide_str;

use super::AppState;

pub const MAX_CATEGORY_SLOTS: usize = 5;

pub const IDC_TAB: u16 = 1001;
pub const IDC_BTN_SCAN: u16 = 1002;
pub const IDC_BTN_REVIEW: u16 = 1003;
pub const IDC_BTN_CANCEL: u16 = 1004;
pub const IDC_BTN_UPDATE_NOW: u16 = 1005;
pub const IDC_BTN_RELEASE_NOTES: u16 = 1006;
pub const IDC_BTN_DISMISS_UPDATE: u16 = 1007;
pub const IDC_CHECK_BASE: u16 = 1100;
pub const IDC_VIEW_BASE: u16 = 1200;

const BST_CHECKED: isize = 1;
const BST_UNCHECKED: isize = 0;
const SS_LEFT: u32 = 0x0000;
const SS_RIGHT: u32 = 0x0002;

#[derive(Clone, Copy)]
pub struct CategoryRowControls {
    pub check: HWND,
    pub desc: HWND,
    pub view_btn: HWND,
    pub metrics: HWND,
}

impl Default for CategoryRowControls {
    fn default() -> Self {
        Self {
            check: ptr::null_mut(),
            desc: ptr::null_mut(),
            view_btn: ptr::null_mut(),
            metrics: ptr::null_mut(),
        }
    }
}

pub struct DashboardControls {
    pub update_label: HWND,
    pub update_now_btn: HWND,
    pub release_notes_btn: HWND,
    pub dismiss_update_btn: HWND,
    pub title: HWND,
    pub subtitle: HWND,
    pub tab: HWND,
    pub drive_title: HWND,
    pub drive_bar: HWND,
    pub drive_summary: HWND,
    pub drive_freed: HWND,
    pub protected_notice: HWND,
    pub rows: [CategoryRowControls; MAX_CATEGORY_SLOTS],
    pub selection_label: HWND,
    pub scan_btn: HWND,
    pub review_btn: HWND,
    pub cancel_btn: HWND,
    pub progress_label: HWND,
    pub progress_bar: HWND,
    pub status_label: HWND,
}

impl Default for DashboardControls {
    fn default() -> Self {
        Self {
            update_label: ptr::null_mut(),
            update_now_btn: ptr::null_mut(),
            release_notes_btn: ptr::null_mut(),
            dismiss_update_btn: ptr::null_mut(),
            title: ptr::null_mut(),
            subtitle: ptr::null_mut(),
            tab: ptr::null_mut(),
            drive_title: ptr::null_mut(),
            drive_bar: ptr::null_mut(),
            drive_summary: ptr::null_mut(),
            drive_freed: ptr::null_mut(),
            protected_notice: ptr::null_mut(),
            rows: [CategoryRowControls::default(); MAX_CATEGORY_SLOTS],
            selection_label: ptr::null_mut(),
            scan_btn: ptr::null_mut(),
            review_btn: ptr::null_mut(),
            cancel_btn: ptr::null_mut(),
            progress_label: ptr::null_mut(),
            progress_bar: ptr::null_mut(),
            status_label: ptr::null_mut(),
        }
    }
}

impl DashboardControls {
    pub fn is_caution_desc(&self, state: &AppState, ctrl: HWND) -> bool {
        let cats = state.active_categories();
        for (idx, row) in self.rows.iter().enumerate() {
            if row.desc == ctrl {
                return cats.get(idx).is_some_and(|c| c.is_caution);
            }
        }
        false
    }
}

pub fn create_controls(state: &mut AppState) {
    let parent = state.hwnd;
    let hinst = state.hinstance;

    let mut c = DashboardControls::default();

    c.update_label = create_static(parent, hinst, "", SS_LEFT);
    c.update_now_btn = create_button(parent, hinst, "Update now", IDC_BTN_UPDATE_NOW);
    c.release_notes_btn = create_button(parent, hinst, "View release notes", IDC_BTN_RELEASE_NOTES);
    c.dismiss_update_btn = create_button(parent, hinst, "Dismiss", IDC_BTN_DISMISS_UPDATE);

    c.title = create_static(parent, hinst, "", SS_LEFT);
    c.subtitle = create_static(parent, hinst, "", SS_LEFT);

    // Tab control with exact v1.3.0 order
    // SAFETY: Standard Win32 TabControl creation.
    c.tab = unsafe {
        CreateWindowExW(
            0,
            WC_TABCONTROLW,
            ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            0,
            0,
            100,
            32,
            parent,
            IDC_TAB as usize as HMENU,
            hinst,
            ptr::null(),
        )
    };

    for (idx, target) in CacheTarget::ALL.iter().enumerate() {
        let mut text = to_wide_str(target.display_name());
        let item = TCITEMW {
            mask: TCIF_TEXT,
            dwState: 0,
            dwStateMask: 0,
            pszText: text.as_mut_ptr(),
            cchTextMax: 0,
            iImage: -1,
            lParam: 0,
        };
        // SAFETY: tab HWND is valid and item.pszText lives for the SendMessageW call.
        unsafe {
            SendMessageW(
                c.tab,
                TCM_INSERTITEMW,
                idx,
                (&item as *const TCITEMW) as isize,
            );
        }
    }
    // SAFETY: Select default System & Temp tab (index 0).
    unsafe { SendMessageW(c.tab, TCM_SETCURSEL, 0, 0) };

    c.drive_title = create_static(parent, hinst, "", SS_LEFT);
    c.drive_bar = create_progress_bar(parent, hinst, false);
    c.drive_summary = create_static(parent, hinst, "", SS_LEFT);
    c.drive_freed = create_static(parent, hinst, "", SS_LEFT);

    c.protected_notice = create_static(parent, hinst, "", SS_LEFT);

    for slot in 0..MAX_CATEGORY_SLOTS {
        c.rows[slot] = CategoryRowControls {
            check: create_checkbox(parent, hinst, "", IDC_CHECK_BASE + slot as u16),
            desc: create_static(parent, hinst, "", SS_LEFT),
            view_btn: create_button(parent, hinst, "View files", IDC_VIEW_BASE + slot as u16),
            metrics: create_static(parent, hinst, "", SS_RIGHT),
        };
    }

    c.selection_label = create_static(parent, hinst, "No items selected", SS_LEFT);
    c.scan_btn = create_button(parent, hinst, "Scan cache", IDC_BTN_SCAN);
    c.review_btn = create_button(parent, hinst, "Review cleanup", IDC_BTN_REVIEW);
    c.cancel_btn = create_button(parent, hinst, "Cancel", IDC_BTN_CANCEL);
    c.progress_label = create_static(parent, hinst, "", SS_LEFT);
    c.progress_bar = create_progress_bar(parent, hinst, false);
    c.status_label = create_static(parent, hinst, "", SS_LEFT);

    state.controls = c;
    apply_fonts(state);
}

pub fn apply_fonts(state: &AppState) {
    let c = &state.controls;
    let f = &state.fonts;
    set_font(c.update_label, f.bold);
    set_font(c.update_now_btn, f.regular);
    set_font(c.release_notes_btn, f.regular);
    set_font(c.dismiss_update_btn, f.regular);
    set_font(c.title, f.title);
    set_font(c.subtitle, f.regular);
    set_font(c.tab, f.bold);
    set_font(c.drive_title, f.bold);
    set_font(c.drive_summary, f.small);
    set_font(c.drive_freed, f.small);
    set_font(c.protected_notice, f.small);

    for row in &c.rows {
        set_font(row.check, f.bold);
        set_font(row.desc, f.small);
        set_font(row.view_btn, f.regular);
        set_font(row.metrics, f.bold);
    }

    set_font(c.selection_label, f.bold);
    set_font(c.scan_btn, f.bold);
    set_font(c.review_btn, f.bold);
    set_font(c.cancel_btn, f.regular);
    set_font(c.progress_label, f.small);
    set_font(c.status_label, f.regular);
}

pub fn layout_controls(state: &AppState) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: state.hwnd is valid.
    unsafe { GetClientRect(state.hwnd, &mut rc) };

    let w = (rc.right - rc.left).max(state.scale(720));
    let h = (rc.bottom - rc.top).max(state.scale(560));
    let pad = state.scale(20);
    let content_w = (w - pad * 2).max(state.scale(600));
    let c = &state.controls;

    let mut y = pad;

    // Optional update banner
    if state.update_banner_visible {
        let btn_h = state.scale(28);
        let dismiss_w = state.scale(78);
        let notes_w = state.scale(136);
        let update_w = state.scale(106);
        let gap = state.scale(8);
        let label_w = (content_w - dismiss_w - notes_w - update_w - gap * 3).max(state.scale(200));

        move_ctrl(c.update_label, pad, y + state.scale(4), label_w, btn_h);
        move_ctrl(c.update_now_btn, pad + label_w + gap, y, update_w, btn_h);
        move_ctrl(
            c.release_notes_btn,
            pad + label_w + gap * 2 + update_w,
            y,
            notes_w,
            btn_h,
        );
        move_ctrl(
            c.dismiss_update_btn,
            pad + label_w + gap * 3 + update_w + notes_w,
            y,
            dismiss_w,
            btn_h,
        );
        show_ctrl(c.update_label, true);
        show_ctrl(c.update_now_btn, true);
        show_ctrl(c.release_notes_btn, true);
        show_ctrl(c.dismiss_update_btn, !state.is_updating);
        y += btn_h + state.scale(12);
    } else {
        show_ctrl(c.update_label, false);
        show_ctrl(c.update_now_btn, false);
        show_ctrl(c.release_notes_btn, false);
        show_ctrl(c.dismiss_update_btn, false);
    }

    // Header & Drive Space side-by-side
    let drive_w = state.scale(330);
    let header_w = (content_w - drive_w - state.scale(20)).max(state.scale(300));
    let drive_x = pad + header_w + state.scale(20);

    move_ctrl(c.title, pad, y, header_w, state.scale(30));
    move_ctrl(c.subtitle, pad, y + state.scale(32), header_w, state.scale(36));

    move_ctrl(c.drive_title, drive_x, y, drive_w, state.scale(20));
    move_ctrl(c.drive_bar, drive_x, y + state.scale(22), drive_w, state.scale(14));
    move_ctrl(c.drive_summary, drive_x, y + state.scale(40), drive_w, state.scale(18));
    move_ctrl(c.drive_freed, drive_x, y + state.scale(58), drive_w, state.scale(18));

    y += state.scale(84);

    // 4-tab bar
    let tab_h = state.scale(32);
    move_ctrl(c.tab, pad, y, content_w, tab_h);
    y += tab_h + state.scale(10);

    // Protected data notice
    let notice_h = state.scale(34);
    move_ctrl(c.protected_notice, pad, y, content_w, notice_h);
    y += notice_h + state.scale(8);

    // Category rows
    let row_h = state.scale(56);
    let metrics_w = state.scale(130);
    let view_w = state.scale(96);
    let gap = state.scale(10);
    let left_w = (content_w - metrics_w - view_w - gap * 2).max(state.scale(260));
    let cats = state.active_categories();

    for (slot, row) in c.rows.iter().enumerate() {
        if slot < cats.len() {
            move_ctrl(row.check, pad, y, left_w, state.scale(22));
            move_ctrl(row.desc, pad + state.scale(20), y + state.scale(22), left_w - state.scale(20), state.scale(30));
            move_ctrl(row.view_btn, pad + left_w + gap, y + state.scale(10), view_w, state.scale(28));
            move_ctrl(row.metrics, pad + left_w + gap * 2 + view_w, y + state.scale(10), metrics_w, state.scale(32));
            show_ctrl(row.check, true);
            show_ctrl(row.desc, true);
            show_ctrl(row.view_btn, true);
            show_ctrl(row.metrics, true);
            y += row_h;
        } else {
            show_ctrl(row.check, false);
            show_ctrl(row.desc, false);
            show_ctrl(row.view_btn, false);
            show_ctrl(row.metrics, false);
        }
    }

    // Bottom action & status bar anchored cleanly below rows (or near bottom)
    let footer_y = y.max(h - state.scale(128)) + state.scale(8);
    let btn_h = state.scale(32);
    let scan_w = state.scale(116);
    let review_w = state.scale(132);
    let cancel_w = state.scale(88);
    let sel_w = (content_w - scan_w - review_w - cancel_w - gap * 3).max(state.scale(160));

    move_ctrl(c.selection_label, pad, footer_y + state.scale(6), sel_w, state.scale(22));
    move_ctrl(c.scan_btn, pad + sel_w + gap, footer_y, scan_w, btn_h);
    move_ctrl(c.review_btn, pad + sel_w + gap * 2 + scan_w, footer_y, review_w, btn_h);
    move_ctrl(
        c.cancel_btn,
        pad + sel_w + gap * 3 + scan_w + review_w,
        footer_y,
        cancel_w,
        btn_h,
    );

    let prog_y = footer_y + btn_h + state.scale(10);
    let prog_bar_w = state.scale(240);
    move_ctrl(
        c.progress_label,
        pad,
        prog_y,
        (content_w - prog_bar_w - gap).max(state.scale(200)),
        state.scale(18),
    );
    move_ctrl(c.progress_bar, pad + content_w - prog_bar_w, prog_y, prog_bar_w, state.scale(16));

    let status_y = prog_y + state.scale(24);
    move_ctrl(c.status_label, pad, status_y, content_w, state.scale(36));
}

pub fn sync_ui(state: &AppState) {
    let c = &state.controls;
    let recycle_label = env::format_drive_list(&state.device.recycle_bin_drives);

    set_text(c.update_label, &state.update_banner_text);
    enable_ctrl(
        c.update_now_btn,
        !state.is_busy && !state.is_updating && state.available_update.is_some(),
    );
    show_ctrl(c.dismiss_update_btn, state.update_banner_visible && !state.is_updating);

    set_text(c.title, state.active_target.header_title());
    set_text(c.subtitle, &state.active_target.subtitle(&recycle_label));
    set_text(c.protected_notice, state.active_target.protected_data_notice());

    // Drive space card
    let drive_label = state.device.system_drive_label();
    set_text(c.drive_title, &format!("{drive_label} Drive space"));
    if let Some(info) = &state.drive_space {
        // SAFETY: Setting standard progress bar range and position.
        unsafe {
            SendMessageW(c.drive_bar, PBM_SETRANGE32, 0, 100);
            SendMessageW(c.drive_bar, PBM_SETPOS, info.used_percent.round() as usize, 0);
        }
        set_text(
            c.drive_summary,
            &format!(
                "{} used of {} ({:.1}%) · {} free",
                format_size(info.used_bytes),
                format_size(info.total_bytes),
                info.used_percent,
                format_size(info.free_bytes)
            ),
        );
    } else {
        set_text(c.drive_summary, &format!("Unable to read {drive_label} drive space."));
    }

    if let Some(delta) = state.last_freed_delta {
        let delta_text = if delta > 0 {
            format!("+{} freed in last cleanup", format_size(delta as u64))
        } else {
            "Drive free space refreshed".to_string()
        };
        set_text(c.drive_freed, &delta_text);
    } else {
        set_text(c.drive_freed, "");
    }

    enable_ctrl(c.tab, !state.is_busy);

    // Categories
    let cats = state.active_categories();
    let mut selected_items = 0u64;
    let mut selected_bytes = 0u64;

    for (slot, row) in c.rows.iter().enumerate() {
        if let Some(cat) = cats.get(slot) {
            let (count, bytes) = state.scan.category_stats(cat.kind);
            let title_text = if cat.is_caution {
                format!("{} [Caution]", cat.title)
            } else {
                cat.title.clone()
            };
            set_text(row.check, &title_text);
            set_text(row.desc, &cat.description);

            let checked = state.selected_kinds.contains(&cat.kind) && count > 0;
            // SAFETY: BM_SETCHECK sets checkbox state.
            unsafe {
                SendMessageW(
                    row.check,
                    BM_SETCHECK,
                    if checked { BST_CHECKED as usize } else { BST_UNCHECKED as usize },
                    0,
                );
            }
            enable_ctrl(row.check, !state.is_busy && state.has_scan && count > 0);
            enable_ctrl(row.view_btn, !state.is_busy && state.has_scan && count > 0);

            if state.has_scan {
                let unit = if count == 1 { "item" } else { "items" };
                set_text(
                    row.metrics,
                    &format!("{}\n{} {unit}", format_size(bytes), format_number(count)),
                );
            } else {
                set_text(row.metrics, "—");
            }

            if checked {
                selected_items = selected_items.saturating_add(count);
                selected_bytes = selected_bytes.saturating_add(bytes);
            }
        }
    }

    let sel_text = if selected_items == 0 {
        "No items selected".to_string()
    } else {
        format!(
            "{} items selected · {}",
            format_number(selected_items),
            format_size(selected_bytes)
        )
    };
    set_text(c.selection_label, &sel_text);

    set_text(
        c.scan_btn,
        if state.has_scan { "Scan again" } else { "Scan cache" },
    );
    enable_ctrl(c.scan_btn, !state.is_busy);
    enable_ctrl(c.review_btn, !state.is_busy && selected_items > 0);
    enable_ctrl(c.cancel_btn, state.is_busy && state.active_cancel.is_some());

    set_text(c.progress_label, &state.progress_text);
    show_ctrl(c.progress_label, state.is_busy);
    show_ctrl(c.progress_bar, state.is_busy);
    if !state.is_busy {
        set_progress_state(state, 0, 100, false);
    }

    set_text(c.status_label, &state.status_text);
    layout_controls(state);
}

pub fn set_progress_state(state: &AppState, value: u32, max: u32, indeterminate: bool) {
    let bar = state.controls.progress_bar;
    set_text(state.controls.progress_label, &state.progress_text);
    // SAFETY: Updating progress bar style and position on valid HWND.
    unsafe {
        let style = GetWindowLongPtrW(bar, GWL_STYLE) as u32;
        if indeterminate {
            if (style & PBS_MARQUEE) == 0 {
                SetWindowLongPtrW(bar, GWL_STYLE, (style | PBS_MARQUEE) as isize);
            }
            SendMessageW(bar, PBM_SETMARQUEE, 1, 40);
        } else {
            if (style & PBS_MARQUEE) != 0 {
                SendMessageW(bar, PBM_SETMARQUEE, 0, 0);
                SetWindowLongPtrW(bar, GWL_STYLE, (style & !PBS_MARQUEE) as isize);
            }
            let safe_max = max.max(1) as isize;
            SendMessageW(bar, PBM_SETRANGE32, 0, safe_max);
            SendMessageW(bar, PBM_SETPOS, value.min(max) as usize, 0);
        }
    }
}

pub fn selected_tab_target(state: &AppState) -> Option<CacheTarget> {
    // SAFETY: tab HWND is valid.
    let idx = unsafe { SendMessageW(state.controls.tab, TCM_GETCURSEL, 0, 0) };
    if idx < 0 {
        return None;
    }
    CacheTarget::ALL.get(idx as usize).copied()
}

pub fn toggle_category_slot(state: &mut AppState, slot: usize) {
    let cats = state.active_categories();
    let Some(cat) = cats.get(slot) else {
        return;
    };
    let Some(row) = state.controls.rows.get(slot) else {
        return;
    };
    // SAFETY: row.check is a valid checkbox HWND.
    let checked = unsafe { SendMessageW(row.check, BM_GETCHECK, 0, 0) } == BST_CHECKED;
    if checked {
        state.selected_kinds.insert(cat.kind);
    } else {
        state.selected_kinds.remove(&cat.kind);
    }
    sync_ui(state);
}

fn create_static(parent: HWND, hinst: windows_sys::Win32::Foundation::HINSTANCE, text: &str, align: u32) -> HWND {
    let cls = to_wide_str("STATIC");
    let txt = to_wide_str(text);
    // SAFETY: Standard STATIC control creation.
    unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | align,
            0,
            0,
            100,
            20,
            parent,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        )
    }
}

fn create_button(parent: HWND, hinst: windows_sys::Win32::Foundation::HINSTANCE, text: &str, id: u16) -> HWND {
    let cls = to_wide_str("BUTTON");
    let txt = to_wide_str(text);
    // SAFETY: Standard BUTTON control creation.
    unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            0,
            0,
            100,
            28,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        )
    }
}

fn create_checkbox(parent: HWND, hinst: windows_sys::Win32::Foundation::HINSTANCE, text: &str, id: u16) -> HWND {
    let cls = to_wide_str("BUTTON");
    let txt = to_wide_str(text);
    // SAFETY: Standard checkbox BUTTON creation.
    unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            0,
            0,
            200,
            22,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        )
    }
}

fn create_progress_bar(parent: HWND, hinst: windows_sys::Win32::Foundation::HINSTANCE, marquee: bool) -> HWND {
    let style = WS_CHILD | WS_VISIBLE | if marquee { PBS_MARQUEE } else { 0 };
    // SAFETY: Standard Win32 progress bar creation.
    unsafe {
        CreateWindowExW(
            0,
            PROGRESS_CLASSW,
            ptr::null(),
            style,
            0,
            0,
            200,
            16,
            parent,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        )
    }
}

fn set_font(hwnd: HWND, font: HFONT) {
    if !hwnd.is_null() && !font.is_null() {
        // SAFETY: Valid control HWND and HFONT.
        unsafe { SendMessageW(hwnd, WM_SETFONT, font as usize, 1) };
    }
}

fn set_text(hwnd: HWND, text: &str) {
    if !hwnd.is_null() {
        let wide = to_wide_str(text);
        // SAFETY: wide is NUL-terminated UTF-16.
        unsafe { SetWindowTextW(hwnd, wide.as_ptr()) };
    }
}

fn move_ctrl(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    if !hwnd.is_null() {
        // SAFETY: Standard MoveWindow call on valid child HWND.
        unsafe { MoveWindow(hwnd, x, y, w.max(1), h.max(1), 1) };
    }
}

fn show_ctrl(hwnd: HWND, visible: bool) {
    if !hwnd.is_null() {
        // SAFETY: Valid child HWND.
        unsafe { ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE }) };
    }
}

fn enable_ctrl(hwnd: HWND, enabled: bool) {
    if !hwnd.is_null() {
        // SAFETY: Valid child HWND.
        unsafe { EnableWindow(hwnd, if enabled { 1 } else { 0 }) };
    }
}

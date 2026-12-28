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
    SetWindowTextW, ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, GWL_STYLE, HMENU, SW_HIDE, SW_SHOW, WM_SETFONT, WS_CHILD, WS_TABSTOP,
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
const SS_NOPREFIX: u32 = 0x0080;

fn escape_win32_mnemonic(s: &str) -> String {
    s.replace('&', "&&")
}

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
    pub drive_card_rect: RECT,
    pub categories_card_rect: RECT,
}

impl Default for DashboardControls {
    fn default() -> Self {
        let empty = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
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
            drive_card_rect: empty,
            categories_card_rect: empty,
        }
    }
}

impl DashboardControls {
    pub fn is_on_card(&self, ctrl: HWND) -> bool {
        if ctrl == self.drive_title || ctrl == self.drive_summary || ctrl == self.drive_freed {
            return true;
        }
        for row in &self.rows {
            if ctrl == row.check || ctrl == row.desc || ctrl == row.metrics {
                return true;
            }
        }
        false
    }

    pub fn is_row_desc(&self, ctrl: HWND) -> bool {
        self.rows.iter().any(|row| row.desc == ctrl)
    }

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
    c.update_now_btn = create_button(parent, hinst, "Update now", IDC_BTN_UPDATE_NOW, false);
    c.release_notes_btn =
        create_button(parent, hinst, "View release notes", IDC_BTN_RELEASE_NOTES, false);
    c.dismiss_update_btn =
        create_button(parent, hinst, "Dismiss", IDC_BTN_DISMISS_UPDATE, false);

    c.title = create_static(parent, hinst, "", SS_LEFT);
    c.subtitle = create_static(parent, hinst, "", SS_LEFT);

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
            38,
            parent,
            IDC_TAB as usize as HMENU,
            hinst,
            ptr::null(),
        )
    };

    for (idx, target) in CacheTarget::ALL.iter().enumerate() {
        let mut text = to_wide_str(&escape_win32_mnemonic(target.display_name()));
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
            view_btn: create_button(
                parent,
                hinst,
                "View files",
                IDC_VIEW_BASE + slot as u16,
                false,
            ),
            metrics: create_static(parent, hinst, "", SS_RIGHT),
        };
    }

    c.selection_label = create_static(parent, hinst, "No items selected", SS_LEFT);
    c.scan_btn = create_button(parent, hinst, "Scan cache", IDC_BTN_SCAN, true);
    c.review_btn = create_button(parent, hinst, "Review cleanup", IDC_BTN_REVIEW, false);
    c.cancel_btn = create_button(parent, hinst, "Cancel", IDC_BTN_CANCEL, false);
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

pub fn layout_controls(state: &mut AppState) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: state.hwnd is valid.
    unsafe { GetClientRect(state.hwnd, &mut rc) };

    let win_w = (rc.right - rc.left).max(state.scale(760));
    let pad = state.scale(24);
    let avail_w = (win_w - pad * 2).max(state.scale(680));
    let content_w = avail_w.min(state.scale(1240));
    let origin_x = pad + (avail_w - content_w) / 2;

    let mut y = state.scale(20);
    let gap = state.scale(12);

    // Optional update banner
    if state.update_banner_visible {
        let btn_h = state.scale(34);
        let dismiss_w = state.scale(90);
        let notes_w = state.scale(156);
        let update_w = state.scale(124);
        let label_w =
            (content_w - dismiss_w - notes_w - update_w - gap * 3).max(state.scale(220));

        move_ctrl(
            state.controls.update_label,
            origin_x,
            y + state.scale(6),
            label_w,
            btn_h,
        );
        move_ctrl(
            state.controls.update_now_btn,
            origin_x + label_w + gap,
            y,
            update_w,
            btn_h,
        );
        move_ctrl(
            state.controls.release_notes_btn,
            origin_x + label_w + gap * 2 + update_w,
            y,
            notes_w,
            btn_h,
        );
        move_ctrl(
            state.controls.dismiss_update_btn,
            origin_x + label_w + gap * 3 + update_w + notes_w,
            y,
            dismiss_w,
            btn_h,
        );
        show_ctrl(state.controls.update_label, true);
        show_ctrl(state.controls.update_now_btn, true);
        show_ctrl(state.controls.release_notes_btn, true);
        show_ctrl(state.controls.dismiss_update_btn, !state.is_updating);
        y += btn_h + state.scale(16);
    } else {
        show_ctrl(state.controls.update_label, false);
        show_ctrl(state.controls.update_now_btn, false);
        show_ctrl(state.controls.release_notes_btn, false);
        show_ctrl(state.controls.dismiss_update_btn, false);
    }

    // Header (left) & White Drive Space Card (right)
    let drive_card_w = state.scale(420);
    let header_w = (content_w - drive_card_w - state.scale(20)).max(state.scale(320));
    let drive_card_x = origin_x + header_w + state.scale(20);
    let card_pad = state.scale(16);
    let drive_card_h = state.scale(116);

    move_ctrl(state.controls.title, origin_x, y + state.scale(4), header_w, state.scale(44));
    move_ctrl(
        state.controls.subtitle,
        origin_x,
        y + state.scale(50),
        header_w,
        state.scale(52),
    );

    state.controls.drive_card_rect = RECT {
        left: drive_card_x,
        top: y,
        right: drive_card_x + drive_card_w,
        bottom: y + drive_card_h,
    };
    let drive_inner_x = drive_card_x + card_pad;
    let drive_inner_w = drive_card_w - card_pad * 2;
    move_ctrl(
        state.controls.drive_title,
        drive_inner_x,
        y + state.scale(12),
        drive_inner_w,
        state.scale(26),
    );
    move_ctrl(
        state.controls.drive_bar,
        drive_inner_x,
        y + state.scale(42),
        drive_inner_w,
        state.scale(16),
    );
    move_ctrl(
        state.controls.drive_summary,
        drive_inner_x,
        y + state.scale(64),
        drive_inner_w,
        state.scale(24),
    );
    move_ctrl(
        state.controls.drive_freed,
        drive_inner_x,
        y + state.scale(88),
        drive_inner_w,
        state.scale(22),
    );

    y += drive_card_h + state.scale(16);

    // 4-tab bar
    let tab_h = state.scale(40);
    move_ctrl(state.controls.tab, origin_x, y, content_w, tab_h);
    y += tab_h + state.scale(10);

    // Protected data notice
    let notice_h = state.scale(46);
    move_ctrl(state.controls.protected_notice, origin_x, y, content_w, notice_h);
    y += notice_h + state.scale(10);

    // Categories white card panel
    let cats = state.active_categories();
    let row_h = state.scale(80);
    let card_top = y;
    let card_inner_pad = state.scale(18);
    let card_inner_x = origin_x + card_inner_pad;
    let card_inner_w = content_w - card_inner_pad * 2;
    let metrics_w = state.scale(172);
    let view_w = state.scale(122);
    let left_w = (card_inner_w - metrics_w - view_w - gap * 2).max(state.scale(280));

    let mut row_y = card_top + state.scale(12);
    for (slot, row) in state.controls.rows.iter().enumerate() {
        if slot < cats.len() {
            move_ctrl(row.check, card_inner_x, row_y, left_w, state.scale(30));
            move_ctrl(
                row.desc,
                card_inner_x + state.scale(26),
                row_y + state.scale(30),
                left_w - state.scale(26),
                state.scale(42),
            );
            move_ctrl(
                row.view_btn,
                card_inner_x + left_w + gap,
                row_y + state.scale(16),
                view_w,
                state.scale(36),
            );
            move_ctrl(
                row.metrics,
                card_inner_x + left_w + gap * 2 + view_w,
                row_y + state.scale(8),
                metrics_w,
                state.scale(56),
            );
            show_ctrl(row.check, true);
            show_ctrl(row.desc, true);
            show_ctrl(row.view_btn, true);
            show_ctrl(row.metrics, true);
            row_y += row_h;
        } else {
            show_ctrl(row.check, false);
            show_ctrl(row.desc, false);
            show_ctrl(row.view_btn, false);
            show_ctrl(row.metrics, false);
        }
    }

    let card_bottom = row_y + state.scale(8);
    state.controls.categories_card_rect = RECT {
        left: origin_x,
        top: card_top,
        right: origin_x + content_w,
        bottom: card_bottom,
    };

    // Action bar directly below categories card
    let footer_y = card_bottom + state.scale(18);
    let btn_h = state.scale(38);
    let scan_w = state.scale(136);
    let review_w = state.scale(156);
    let cancel_w = state.scale(100);
    let sel_w = (content_w - scan_w - review_w - cancel_w - gap * 3).max(state.scale(180));

    move_ctrl(
        state.controls.selection_label,
        origin_x,
        footer_y + state.scale(8),
        sel_w,
        state.scale(26),
    );
    move_ctrl(
        state.controls.scan_btn,
        origin_x + sel_w + gap,
        footer_y,
        scan_w,
        btn_h,
    );
    move_ctrl(
        state.controls.review_btn,
        origin_x + sel_w + gap * 2 + scan_w,
        footer_y,
        review_w,
        btn_h,
    );
    move_ctrl(
        state.controls.cancel_btn,
        origin_x + sel_w + gap * 3 + scan_w + review_w,
        footer_y,
        cancel_w,
        btn_h,
    );

    let prog_y = footer_y + btn_h + state.scale(12);
    let prog_bar_w = state.scale(280);
    move_ctrl(
        state.controls.progress_label,
        origin_x,
        prog_y,
        (content_w - prog_bar_w - gap).max(state.scale(200)),
        state.scale(22),
    );
    move_ctrl(
        state.controls.progress_bar,
        origin_x + content_w - prog_bar_w,
        prog_y + state.scale(2),
        prog_bar_w,
        state.scale(18),
    );

    let status_y = prog_y + state.scale(28);
    move_ctrl(
        state.controls.status_label,
        origin_x,
        status_y,
        content_w,
        state.scale(44),
    );
}

pub fn sync_ui(state: &mut AppState) {
    let recycle_label = env::format_drive_list(&state.device.recycle_bin_drives);

    set_text(state.controls.update_label, &state.update_banner_text);
    enable_ctrl(
        state.controls.update_now_btn,
        !state.is_busy && !state.is_updating && state.available_update.is_some(),
    );
    show_ctrl(
        state.controls.dismiss_update_btn,
        state.update_banner_visible && !state.is_updating,
    );

    set_text(state.controls.title, state.active_target.header_title());
    set_text(
        state.controls.subtitle,
        &state.active_target.subtitle(&recycle_label),
    );
    set_text(
        state.controls.protected_notice,
        state.active_target.protected_data_notice(),
    );

    // Drive space card
    let drive_label = state.device.system_drive_label();
    set_text(state.controls.drive_title, &format!("{drive_label} Drive space"));
    if let Some(info) = &state.drive_space {
        // SAFETY: Setting standard progress bar range and position.
        unsafe {
            SendMessageW(state.controls.drive_bar, PBM_SETRANGE32, 0, 100);
            SendMessageW(
                state.controls.drive_bar,
                PBM_SETPOS,
                info.used_percent.round() as usize,
                0,
            );
        }
        set_text(
            state.controls.drive_summary,
            &format!(
                "{} used of {} ({:.1}%) · {} free",
                format_size(info.used_bytes),
                format_size(info.total_bytes),
                info.used_percent,
                format_size(info.free_bytes)
            ),
        );
    } else {
        set_text(
            state.controls.drive_summary,
            &format!("Unable to read {drive_label} drive space."),
        );
    }

    if let Some(delta) = state.last_freed_delta {
        let delta_text = if delta > 0 {
            format!("+{} freed in last cleanup", format_size(delta as u64))
        } else {
            "Drive free space refreshed".to_string()
        };
        set_text(state.controls.drive_freed, &delta_text);
    } else {
        set_text(state.controls.drive_freed, "");
    }

    enable_ctrl(state.controls.tab, !state.is_busy);

    // Categories
    let cats = state.active_categories();
    let mut selected_items = 0u64;
    let mut selected_bytes = 0u64;

    for (slot, row) in state.controls.rows.iter().enumerate() {
        if let Some(cat) = cats.get(slot) {
            let (count, bytes) = state.scan.category_stats(cat.kind);
            let title_text = if cat.is_caution {
                format!("{}  [Caution]", cat.title)
            } else {
                cat.title.clone()
            };
            set_text(row.check, &escape_win32_mnemonic(&title_text));
            set_text(row.desc, &cat.description);

            let checked = state.selected_kinds.contains(&cat.kind) && count > 0;
            // SAFETY: BM_SETCHECK sets checkbox state.
            unsafe {
                SendMessageW(
                    row.check,
                    BM_SETCHECK,
                    if checked {
                        BST_CHECKED as usize
                    } else {
                        BST_UNCHECKED as usize
                    },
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
    set_text(state.controls.selection_label, &sel_text);

    set_text(
        state.controls.scan_btn,
        if state.has_scan { "Scan again" } else { "Scan cache" },
    );
    enable_ctrl(state.controls.scan_btn, !state.is_busy);
    enable_ctrl(state.controls.review_btn, !state.is_busy && selected_items > 0);
    enable_ctrl(
        state.controls.cancel_btn,
        state.is_busy && state.active_cancel.is_some(),
    );

    set_text(state.controls.progress_label, &state.progress_text);
    show_ctrl(state.controls.progress_label, state.is_busy);
    show_ctrl(state.controls.progress_bar, state.is_busy);
    if !state.is_busy {
        set_progress_state(state, 0, 100, false);
    }

    set_text(state.controls.status_label, &state.status_text);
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

fn create_static(
    parent: HWND,
    hinst: windows_sys::Win32::Foundation::HINSTANCE,
    text: &str,
    align: u32,
) -> HWND {
    let cls = to_wide_str("STATIC");
    let txt = to_wide_str(text);
    // SAFETY: Standard STATIC control creation.
    unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_NOPREFIX | align,
            0,
            0,
            100,
            24,
            parent,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        )
    }
}

fn create_button(
    parent: HWND,
    hinst: windows_sys::Win32::Foundation::HINSTANCE,
    text: &str,
    id: u16,
    is_default: bool,
) -> HWND {
    let cls = to_wide_str("BUTTON");
    let txt = to_wide_str(text);
    let btn_style = if is_default {
        BS_DEFPUSHBUTTON as u32
    } else {
        BS_PUSHBUTTON as u32
    };
    // SAFETY: Standard BUTTON control creation.
    unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | btn_style,
            0,
            0,
            120,
            36,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        )
    }
}

fn create_checkbox(
    parent: HWND,
    hinst: windows_sys::Win32::Foundation::HINSTANCE,
    text: &str,
    id: u16,
) -> HWND {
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
            240,
            28,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        )
    }
}

fn create_progress_bar(
    parent: HWND,
    hinst: windows_sys::Win32::Foundation::HINSTANCE,
    marquee: bool,
) -> HWND {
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
            240,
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

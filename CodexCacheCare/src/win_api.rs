use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{
    CloseHandle, FILETIME, INVALID_HANDLE_VALUE, SYSTEMTIME,
};
use windows_sys::Win32::Storage::FileSystem::{
    DeleteFileW, FileTimeToLocalFileTime, GetDiskFreeSpaceExW, GetDriveTypeW, GetFileAttributesW,
    GetLogicalDriveStringsW, RemoveDirectoryW, SetFileAttributesW, FILE_ATTRIBUTE_READONLY,
    FILE_ATTRIBUTE_REPARSE_POINT, INVALID_FILE_ATTRIBUTES,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Time::FileTimeToSystemTime;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_RoamingAppData,
    FOLDERID_Windows, SHEmptyRecycleBinW, SHGetKnownFolderPath, SHQueryRecycleBinW, ShellExecuteW,
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::models::{DriveSpaceInfo, RecycleBinStats};

const DRIVE_FIXED: u32 = 3;
const E_UNEXPECTED: i32 = -2147418113; // 0x8000FFFF

#[derive(Debug, Clone, Copy)]
pub enum KnownFolder {
    Windows,
    ProgramData,
    Profile,
    RoamingAppData,
    LocalAppData,
}

pub fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn to_wide_str(s: &str) -> Vec<u16> {
    to_wide_null(OsStr::new(s))
}

pub fn from_wide_nul_terminated(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn to_extended_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if raw.starts_with(r"\\?\") || raw.starts_with(r"\\.\") {
        return path.to_path_buf();
    }
    if let Some(unc_rest) = raw.strip_prefix(r"\\") {
        return PathBuf::from(format!(r"\\?\UNC\{unc_rest}"));
    }
    if raw.len() >= 2 && raw.as_bytes()[1] == b':' {
        let normalized = raw.replace('/', "\\");
        return PathBuf::from(format!(r"\\?\{normalized}"));
    }
    path.to_path_buf()
}

pub fn strip_extended_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

pub fn known_folder_path(folder: KnownFolder) -> Option<String> {
    let rfid = match folder {
        KnownFolder::Windows => &FOLDERID_Windows,
        KnownFolder::ProgramData => &FOLDERID_ProgramData,
        KnownFolder::Profile => &FOLDERID_Profile,
        KnownFolder::RoamingAppData => &FOLDERID_RoamingAppData,
        KnownFolder::LocalAppData => &FOLDERID_LocalAppData,
    };

    let mut raw_ptr: *mut u16 = ptr::null_mut();
    // SAFETY: rfid points to a static GUID constant and raw_ptr is a valid out-pointer.
    let hr = unsafe { SHGetKnownFolderPath(rfid, 0, ptr::null_mut(), &mut raw_ptr) };
    if hr != 0 || raw_ptr.is_null() {
        return None;
    }

    // SAFETY: SHGetKnownFolderPath succeeded and returned a NUL-terminated UTF-16 buffer owned by COM task allocator.
    let result = unsafe {
        let mut len = 0usize;
        while *raw_ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(raw_ptr, len);
        let s = String::from_utf16_lossy(slice);
        CoTaskMemFree(raw_ptr.cast());
        s
    };

    if result.trim().is_empty() {
        None
    } else {
        Some(result)
    }
}

pub fn list_fixed_ready_drives() -> Vec<String> {
    let mut buf = vec![0u16; 512];
    // SAFETY: buf is valid writable UTF-16 storage of length 512.
    let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    if len == 0 || len >= buf.len() {
        return Vec::new();
    }

    let mut drives = Vec::new();
    let mut start = 0usize;
    while start < len {
        let end = buf[start..len]
            .iter()
            .position(|&c| c == 0)
            .map(|rel| start + rel)
            .unwrap_or(len);
        if end == start {
            break;
        }
        let drive_slice = &buf[start..=end];
        // SAFETY: drive_slice is NUL-terminated UTF-16 drive root (e.g. "C:\\\0").
        let drive_type = unsafe { GetDriveTypeW(drive_slice.as_ptr()) };
        if drive_type == DRIVE_FIXED {
            let mut free_avail = 0u64;
            let mut total = 0u64;
            let mut total_free = 0u64;
            // SAFETY: drive_slice is NUL-terminated UTF-16 and output u64 pointers are valid.
            let ready = unsafe {
                GetDiskFreeSpaceExW(
                    drive_slice.as_ptr(),
                    &mut free_avail,
                    &mut total,
                    &mut total_free,
                )
            };
            if ready != 0 {
                drives.push(String::from_utf16_lossy(&buf[start..end]));
            }
        }
        start = end + 1;
    }
    drives
}

pub fn get_drive_space(drive_root: &str) -> io::Result<DriveSpaceInfo> {
    let normalized = if drive_root.ends_with('\\') {
        drive_root.to_string()
    } else {
        format!("{drive_root}\\")
    };
    let wide = to_wide_str(&normalized);
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;

    // SAFETY: wide is NUL-terminated UTF-16 and output pointers are valid.
    let ok = unsafe {
        GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_avail, &mut total, &mut total_free)
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }

    let used = total.saturating_sub(free_avail);
    let percent = if total > 0 {
        (used as f64) * 100.0 / (total as f64)
    } else {
        0.0
    };
    Ok(DriveSpaceInfo {
        drive_name: normalized,
        total_bytes: total,
        free_bytes: free_avail,
        used_bytes: used,
        used_percent: percent,
    })
}

pub fn query_recycle_bin(drives: &[String]) -> RecycleBinStats {
    let mut total_items = 0u64;
    let mut total_bytes = 0u64;
    for drive in drives {
        if !Path::new(drive).exists() {
            continue;
        }
        let wide = to_wide_str(drive);
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            i64Size: 0,
            i64NumItems: 0,
        };
        // SAFETY: wide is NUL-terminated UTF-16 and info.cbSize is initialized to struct size.
        let hr = unsafe { SHQueryRecycleBinW(wide.as_ptr(), &mut info) };
        if hr == 0 {
            total_items = total_items.saturating_add(info.i64NumItems.max(0) as u64);
            total_bytes = total_bytes.saturating_add(info.i64Size.max(0) as u64);
        }
    }
    RecycleBinStats {
        item_count: total_items,
        bytes: total_bytes,
    }
}

pub fn empty_recycle_bin(drives: &[String]) -> bool {
    let mut any_ok = false;
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    for drive in drives {
        if !Path::new(drive).exists() {
            continue;
        }
        let wide = to_wide_str(drive);
        // SAFETY: wide is NUL-terminated UTF-16 and hwnd is null for non-interactive emptying.
        let hr = unsafe { SHEmptyRecycleBinW(ptr::null_mut(), wide.as_ptr(), flags) };
        if hr == 0 || hr == E_UNEXPECTED {
            any_ok = true;
        }
    }
    any_ok
}

pub fn list_process_names() -> Vec<String> {
    let mut names = Vec::new();
    // SAFETY: TH32CS_SNAPPROCESS with pid 0 takes a snapshot of all processes.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return names;
    }

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        cntUsage: 0,
        th32ProcessID: 0,
        th32DefaultHeapID: 0,
        th32ModuleID: 0,
        cntThreads: 0,
        th32ParentProcessID: 0,
        pcPriClassBase: 0,
        dwFlags: 0,
        szExeFile: [0u16; 260],
    };

    // SAFETY: snapshot is a valid Toolhelp32 handle and entry.dwSize is initialized.
    let mut has_entry = unsafe { Process32FirstW(snapshot, &mut entry) != 0 };
    while has_entry {
        let name = from_wide_nul_terminated(&entry.szExeFile);
        if !name.is_empty() {
            names.push(name);
        }
        // SAFETY: snapshot is valid and entry is initialized.
        has_entry = unsafe { Process32NextW(snapshot, &mut entry) != 0 };
    }

    // SAFETY: snapshot was returned by CreateToolhelp32Snapshot and must be closed once.
    unsafe { CloseHandle(snapshot) };
    names
}

pub fn get_file_attributes(path: &Path) -> io::Result<u32> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    // SAFETY: wide is NUL-terminated UTF-16 path.
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        Err(io::Error::last_os_error())
    } else {
        Ok(attrs)
    }
}

pub fn set_file_attributes(path: &Path, attrs: u32) -> io::Result<()> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    // SAFETY: wide is NUL-terminated UTF-16 path.
    let ok = unsafe { SetFileAttributesW(wide.as_ptr(), attrs) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn is_reparse_point(attrs: u32) -> bool {
    (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

pub fn is_readonly(attrs: u32) -> bool {
    (attrs & FILE_ATTRIBUTE_READONLY) != 0
}

pub fn clear_readonly_flag(attrs: u32) -> u32 {
    attrs & !FILE_ATTRIBUTE_READONLY
}

pub fn delete_file_extended(path: &Path) -> io::Result<()> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    // SAFETY: wide is NUL-terminated UTF-16 path.
    let ok = unsafe { DeleteFileW(wide.as_ptr()) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn remove_dir_extended(path: &Path) -> io::Result<()> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    // SAFETY: wide is NUL-terminated UTF-16 path.
    let ok = unsafe { RemoveDirectoryW(wide.as_ptr()) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn shell_open(target: &str, params: Option<&str>) -> io::Result<()> {
    let verb = to_wide_str("open");
    let file = to_wide_str(target);
    let params_wide = params.map(to_wide_str);
    let params_ptr = params_wide
        .as_ref()
        .map_or(ptr::null(), |v| v.as_ptr());

    // SAFETY: verb, file, and optional params_ptr are NUL-terminated UTF-16 strings.
    let rc = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params_ptr,
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (rc as isize) <= 32 {
        Err(io::Error::other(format!(
            "ShellExecuteW failed with code {}",
            rc as isize
        )))
    } else {
        Ok(())
    }
}

pub fn format_filetime_local(filetime: u64) -> String {
    let ft = FILETIME {
        dwLowDateTime: (filetime & 0xFFFF_FFFF) as u32,
        dwHighDateTime: (filetime >> 32) as u32,
    };
    let mut local_ft = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut st = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };

    // SAFETY: ft, local_ft, and st are valid stack-allocated Win32 structs.
    let ok = unsafe {
        FileTimeToLocalFileTime(&ft, &mut local_ft) != 0
            && FileTimeToSystemTime(&local_ft, &mut st) != 0
    };
    if ok {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute
        )
    } else {
        "—".to_string()
    }
}

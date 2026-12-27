//! One clear message instead of Windows error boxes.
//! Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
use std::{
    ffi::{c_void, OsStr},
    io,
    os::windows::ffi::OsStrExt,
    path::Path,
    process::Child,
    time::Duration,
};

const SEM_FAILCRITICALERRORS: u32 = 1;
const DONT_RESOLVE_DLL_REFERENCES: u32 = 1;
const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
const RRF_RT_REG_DWORD: u32 = 0x10;
const MB_ICONWARNING_FOREGROUND: u32 = 0x30 | 0x1_0000;

#[link(name = "kernel32")]
extern "system" {
    fn GetErrorMode() -> u32;
    fn SetErrorMode(mode: u32) -> u32;
    fn LoadLibraryExW(file: *const u16, reserved: isize, flags: u32) -> isize;
    fn FreeLibrary(module: isize) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: isize,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

/// The programs that this one starts take this over.
pub fn no_error_boxes() {
    unsafe { SetErrorMode(GetErrorMode() | SEM_FAILCRITICALERRORS) };
}

/// Lets Windows open every library without running it. Gives the first one
/// that Windows refuses, with the Windows error number.
pub fn refused_part(dir: &Path) -> Option<(String, i32)> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
            continue;
        }
        let module = unsafe { LoadLibraryExW(wide(&path).as_ptr(), 0, DONT_RESOLVE_DLL_REFERENCES) };
        if module == 0 {
            let code = io::Error::last_os_error().raw_os_error().unwrap_or(0);
            return Some((entry.file_name().to_string_lossy().into_owned(), code));
        }
        unsafe { FreeLibrary(module) };
    }
    None
}

fn smart_app_control_is_on() -> bool {
    let mut value = 0u32;
    let mut size = 4u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide("SYSTEM\\CurrentControlSet\\Control\\CI\\Policy").as_ptr(),
            wide("VerifiedAndReputablePolicyState").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut value as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    result == 0 && value == 1
}

pub fn refused_text(part: &str, code: i32) -> String {
    let why = match code {
        // An application control rule refused the file.
        1260 | 4550..=4569 if smart_app_control_is_on() => {
            "Smart App Control is switched on in Windows. It refuses programs that do not have \
             a paid signature yet."
        }
        1260 | 4550..=4569 => "A security rule on this computer does not allow it.",
        225 | 226 => "The antivirus program on this computer stopped it.",
        _ => "Windows could not open one of its files.",
    };
    format!(
        "Windows does not let Soni Desktop run on this computer.\n\n{why}\n\n\
         Nothing was installed and nothing is broken. Please send a photo of this message to \
         your Soni Desktop administrator.\n\n({part}, Windows error {code})"
    )
}

pub fn show(text: &str) {
    unsafe {
        MessageBoxW(
            0,
            wide(text).as_ptr(),
            wide("Soni Desktop").as_ptr(),
            MB_ICONWARNING_FOREGROUND,
        )
    };
}

/// Says so when the app crashes in its first seconds. A normal end is fine.
pub fn watch_start(child: &mut Child) {
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(200));
        let Ok(Some(status)) = child.try_wait() else {
            continue;
        };
        let code = status.code().unwrap_or(0) as u32;
        if code >= 0xC000_0000 {
            show(&format!(
                "Soni Desktop stopped while it was starting.\n\nRestart the computer and try \
                 again. When it stops again, send a photo of this message to your Soni Desktop \
                 administrator.\n\n(Windows error {code:#X})"
            ));
        }
        return;
    }
}

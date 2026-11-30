//! Optional, user-approved sign-in startup via one shortcut in the current
//! user's Startup folder. Nothing is written here unless `enable` is called
//! explicitly after an in-app confirmation.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::S_OK;
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    COINIT_DISABLE_OLE1DDE,
};

pub const SHORTCUT_NAME: &str = "Fint Launcher.lnk";
pub const HIDDEN_ARG: &str = "--hidden";
const MARKER: &str = "Fint Launcher startup shortcut (managed by this app)";

const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_ISHELL_LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_IPERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);

type ComFn = unsafe extern "system" fn() -> i32;

// These vtables mirror the exact method order in shobjidl_core.h / objidl.h.
// Unused slots stay in place so the offsets of the methods we call are right.
#[repr(C)]
#[allow(dead_code)]
struct ShellLinkVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_path: ComFn,
    get_id_list: ComFn,
    set_id_list: ComFn,
    get_description: unsafe extern "system" fn(*mut c_void, *mut u16, i32) -> HRESULT,
    set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
    get_working_directory: ComFn,
    set_working_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
    get_arguments: ComFn,
    set_arguments: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
    get_hotkey: ComFn,
    set_hotkey: ComFn,
    get_show_cmd: ComFn,
    set_show_cmd: ComFn,
    get_icon_location: ComFn,
    set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT,
    set_relative_path: ComFn,
    resolve: ComFn,
    set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
}

#[repr(C)]
#[allow(dead_code)]
struct PersistFileVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_class_id: ComFn,
    is_dirty: ComFn,
    load: unsafe extern "system" fn(*mut c_void, *const u16, u32) -> HRESULT,
    save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT,
    save_completed: ComFn,
    get_cur_file: ComFn,
}

pub(crate) struct ComGuard {
    initialized: bool,
}

impl ComGuard {
    pub(crate) fn init() -> Self {
        let flags = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32;
        let hr = unsafe { CoInitializeEx(null_mut(), flags) };
        // S_OK means this call initialized COM. S_FALSE means it was already
        // initialized and must not be uninitialized by this guard.
        Self {
            initialized: hr == S_OK,
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.initialized {
            unsafe { CoUninitialize() };
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Presence {
    Absent,
    Ours,
    Foreign,
}

pub enum Change {
    Created,
    AlreadyEnabled,
    AlreadyDisabled,
    Removed,
    Foreign,
}

impl Change {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Created => {
                "Startup enabled: a shortcut was added to your personal Startup folder."
            }
            Self::AlreadyEnabled => "Startup was already enabled; nothing was changed.",
            Self::AlreadyDisabled => "Startup was already off; nothing was changed.",
            Self::Removed => "Startup disabled: only this app's shortcut was removed.",
            Self::Foreign => "A different shortcut already uses this name; nothing was changed.",
        }
    }
}

/// `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup`.
pub fn startup_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| {
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
    })
}

pub fn presence(dir: &Path) -> Presence {
    let path = dir.join(SHORTCUT_NAME);
    if !path.is_file() {
        Presence::Absent
    } else if unsafe { managed(&path) } {
        Presence::Ours
    } else {
        Presence::Foreign
    }
}

/// Creates the shortcut only when the name is free or already ours.
pub fn enable(dir: &Path, exe: &Path) -> Result<Change, String> {
    let path = dir.join(SHORTCUT_NAME);
    if path.exists() {
        return Ok(if unsafe { managed(&path) } {
            Change::AlreadyEnabled
        } else {
            Change::Foreign
        });
    }
    unsafe { create(&path, exe)? };
    Ok(Change::Created)
}

/// Deletes only the exact shortcut created by this app.
pub fn disable(dir: &Path) -> Result<Change, String> {
    let path = dir.join(SHORTCUT_NAME);
    if !path.is_file() {
        return Ok(Change::AlreadyDisabled);
    }
    if !unsafe { managed(&path) } {
        return Ok(Change::Foreign);
    }
    std::fs::remove_file(&path)
        .map_err(|error| format!("Could not remove the shortcut: {error}"))?;
    Ok(Change::Removed)
}

unsafe fn create(path: &Path, exe: &Path) -> Result<(), String> {
    let com = ComGuard::init();
    if !com.initialized {
        return Err("COM is unavailable.".to_string());
    }
    let mut raw = null_mut();
    let hr = CoCreateInstance(
        &CLSID_SHELL_LINK,
        null_mut(),
        CLSCTX_ALL,
        &IID_ISHELL_LINK_W,
        &mut raw,
    );
    if hr < 0 || raw.is_null() {
        return Err("Could not create a shortcut object.".to_string());
    }
    let link = raw;
    let vtbl = &**(link as *const *const ShellLinkVtbl);
    let target = crate::wide(&exe.to_string_lossy());
    let arguments = crate::wide(HIDDEN_ARG);
    let working = exe.parent().map(Path::to_string_lossy).unwrap_or_default();
    let working = crate::wide(&working);
    let description = crate::wide(MARKER);
    let mut error: Option<&str> = None;
    if (vtbl.set_path)(link, target.as_ptr()) < 0
        || (vtbl.set_arguments)(link, arguments.as_ptr()) < 0
        || (vtbl.set_working_directory)(link, working.as_ptr()) < 0
        || (vtbl.set_description)(link, description.as_ptr()) < 0
        || (vtbl.set_icon_location)(link, target.as_ptr(), 0) < 0
    {
        error = Some("Could not configure the shortcut.");
    }

    let mut persist_raw = null_mut();
    if (vtbl.query_interface)(link, &IID_IPERSIST_FILE, &mut persist_raw) >= 0
        && !persist_raw.is_null()
    {
        let persist = persist_raw;
        let persist_vtbl = &**(persist as *const *const PersistFileVtbl);
        let file = crate::wide(&path.to_string_lossy());
        if (persist_vtbl.save)(persist, file.as_ptr(), 1) < 0 {
            error = Some("Could not save the shortcut.");
        }
        (persist_vtbl.release)(persist);
    } else {
        error = Some("Could not open the shortcut for saving.");
    }
    (vtbl.release)(link);
    error.map_or(Ok(()), |message| Err(message.to_string()))
}

unsafe fn managed(path: &Path) -> bool {
    let com = ComGuard::init();
    if !com.initialized {
        return false;
    }
    let mut persist_raw = null_mut();
    if CoCreateInstance(
        &CLSID_SHELL_LINK,
        null_mut(),
        CLSCTX_ALL,
        &IID_IPERSIST_FILE,
        &mut persist_raw,
    ) < 0
        || persist_raw.is_null()
    {
        return false;
    }
    let persist = persist_raw;
    let persist_vtbl = &**(persist as *const *const PersistFileVtbl);
    let file = crate::wide(&path.to_string_lossy());
    let mut ours = false;
    if (persist_vtbl.load)(persist, file.as_ptr(), 0) >= 0 {
        let mut link_raw = null_mut();
        if (persist_vtbl.query_interface)(persist, &IID_ISHELL_LINK_W, &mut link_raw) >= 0
            && !link_raw.is_null()
        {
            let link = link_raw;
            let vtbl = &**(link as *const *const ShellLinkVtbl);
            let mut description = [0u16; 256];
            if (vtbl.get_description)(link, description.as_mut_ptr(), description.len() as i32) >= 0
            {
                let length = description
                    .iter()
                    .position(|&unit| unit == 0)
                    .unwrap_or(description.len());
                ours = String::from_utf16_lossy(&description[..length]) == MARKER;
            }
            (vtbl.release)(link);
        }
    }
    (persist_vtbl.release)(persist);
    ours
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

    fn test_dir() -> PathBuf {
        let dir = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!(
                "startup-test-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn enable_and_disable_are_idempotent() {
        let dir = test_dir();
        let exe = std::env::current_exe().unwrap();
        assert_eq!(presence(&dir), Presence::Absent);
        assert!(matches!(enable(&dir, &exe), Ok(Change::Created)));
        assert_eq!(presence(&dir), Presence::Ours);
        assert!(matches!(enable(&dir, &exe), Ok(Change::AlreadyEnabled)));
        assert!(matches!(disable(&dir), Ok(Change::Removed)));
        assert_eq!(presence(&dir), Presence::Absent);
        assert!(matches!(disable(&dir), Ok(Change::AlreadyDisabled)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn foreign_shortcut_is_never_overwritten_or_removed() {
        let dir = test_dir();
        let path = dir.join(SHORTCUT_NAME);
        std::fs::write(&path, b"not a shortcut").unwrap();
        assert_eq!(presence(&dir), Presence::Foreign);
        assert!(matches!(
            enable(&dir, &std::env::current_exe().unwrap()),
            Ok(Change::Foreign)
        ));
        assert!(matches!(disable(&dir), Ok(Change::Foreign)));
        assert_eq!(std::fs::read(&path).unwrap(), b"not a shortcut");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

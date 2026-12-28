//! Just enough of the registry: string and number values under HKEY_CURRENT_USER.

use std::ffi::OsStr;

use windows::{
    core::{Result, HSTRING},
    Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*},
};

/// Sets a string value, creating the key if needed. An empty `name` sets the
/// key's default value.
pub fn set(key: &str, name: &str, value: impl AsRef<OsStr>) -> Result<()> {
    let value = HSTRING::from(value.as_ref());
    let size = (value.len() + 1) * size_of::<u16>();
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            size as u32,
        )
        .ok()
    }
}

pub fn set_number(key: &str, name: &str, value: u32) -> Result<()> {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_DWORD.0,
            Some((&raw const value).cast()),
            size_of::<u32>() as u32,
        )
        .ok()
    }
}

pub fn has(key: &str, name: &str) -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_ANY,
            None,
            None,
            None,
        )
        .is_ok()
    }
}

/// Removes a key and everything under it. A missing key is not an error.
pub fn remove(key: &str) -> Result<()> {
    let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) };
    if status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        status.ok()
    }
}

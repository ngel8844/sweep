//! Thin, safe wrappers over the few shell calls Sweep needs.

use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr,
};

use windows::{
    core::{Result, GUID, HSTRING, PWSTR},
    Win32::{
        Foundation::HANDLE,
        System::Com::{
            CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
            COINIT_DISABLE_OLE1DDE,
        },
        UI::Shell::{
            Common::ITEMIDLIST, IShellItemArray, SHChangeNotify, SHCreateShellItemArrayFromIDLists,
            SHGetKnownFolderPath, SHParseDisplayName, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED,
            SHCNF_IDLIST, SIGDN_FILESYSPATH,
        },
    },
};

/// Keeps COM initialised on this thread for as long as it lives.
pub struct Apartment(());

impl Apartment {
    pub fn enter() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()? };
        Ok(Self(()))
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, HANDLE::default()) }
        .ok()
        .map(take)
}

/// The file system paths behind an Explorer selection.
pub fn paths(items: &IShellItemArray) -> Result<Vec<PathBuf>> {
    unsafe {
        (0..items.GetCount()?)
            .map(|index| {
                items
                    .GetItemAt(index)?
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .map(take)
            })
            .collect()
    }
}

/// Bundles paths into one selection. Paths that no longer exist are left out.
pub fn array(paths: &[PathBuf]) -> Result<IShellItemArray> {
    let lists: Vec<IdList> = paths
        .iter()
        .filter_map(|path| IdList::parse(path))
        .collect();
    let raw: Vec<*const ITEMIDLIST> = lists.iter().map(|list| list.0.cast_const()).collect();
    unsafe { SHCreateShellItemArrayFromIDLists(&raw) }
}

/// Tells Explorer that the right-click menu has changed.
pub fn refresh_menus() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

struct IdList(*mut ITEMIDLIST);

impl IdList {
    fn parse(path: &Path) -> Option<Self> {
        let mut list = ptr::null_mut();
        unsafe { SHParseDisplayName(&HSTRING::from(path), None, &mut list, 0, None) }
            .ok()
            .map(|()| Self(list))
    }
}

impl Drop for IdList {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast_const().cast())) };
    }
}

fn take(text: PWSTR) -> PathBuf {
    unsafe {
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.as_ptr().cast_const().cast()));
        path
    }
}

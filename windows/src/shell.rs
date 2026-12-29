//! Thin, safe wrappers over the few shell calls Sweep needs.

use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr, slice,
};

use windows::{
    core::{Result, GUID, HSTRING, PWSTR},
    Win32::{
        Foundation::{HANDLE, HWND, S_OK},
        Storage::FileSystem::WIN32_FIND_DATAW,
        System::Com::{
            CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
            COINIT_DISABLE_OLE1DDE,
        },
        UI::Shell::{
            Common::ITEMIDLIST, IEnumIDList, ILCombine, IShellFolder, IShellItemArray,
            SHBindToObject, SHChangeNotify, SHCreateShellItemArrayFromIDLists,
            SHGetDataFromIDListW, SHGetKnownFolderPath, SHGetNameFromIDList, SHParseDisplayName,
            KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHCONTF_FOLDERS,
            SHCONTF_INCLUDEHIDDEN, SHCONTF_INCLUDESUPERHIDDEN, SHCONTF_NONFOLDERS,
            SHGDFIL_FINDDATA, SIGDN_FILESYSPATH,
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

/// A file or folder as the shell itself identifies it.
///
/// Sweep lists a folder in this form and hands the same ids back to be
/// recycled, so the shell never has to look anything up by path again.
#[repr(transparent)]
pub struct Item(*mut ITEMIDLIST);

impl Item {
    pub fn at(path: &Path) -> Option<Self> {
        let mut id = ptr::null_mut();
        unsafe { SHParseDisplayName(&HSTRING::from(path), None, &mut id, 0, None) }
            .ok()
            .map(|()| Self(id))
    }

    pub fn path(&self) -> Option<PathBuf> {
        unsafe { SHGetNameFromIDList(self.0, SIGDN_FILESYSPATH) }
            .ok()
            .map(take)
    }

    /// Everything directly inside this folder, hidden and system items included.
    pub fn children(&self) -> Result<Children<'_>> {
        let everything = SHCONTF_FOLDERS.0
            | SHCONTF_NONFOLDERS.0
            | SHCONTF_INCLUDEHIDDEN.0
            | SHCONTF_INCLUDESUPERHIDDEN.0;
        unsafe {
            let folder: IShellFolder = SHBindToObject(None, self.0, None)?;
            let mut entries = None;
            folder
                .EnumObjects(HWND::default(), everything as u32, &mut entries)
                .ok()?;
            Ok(Children {
                parent: self,
                folder,
                entries,
            })
        }
    }
}

impl Drop for Item {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast_const().cast())) };
    }
}

pub struct Child {
    pub name: OsString,
    pub item: Item,
}

pub struct Children<'a> {
    parent: &'a Item,
    folder: IShellFolder,
    entries: Option<IEnumIDList>,
}

impl Children<'_> {
    /// The shell keeps a copy of each child's directory entry inside its id,
    /// so reading the name back doesn't touch the disk.
    fn name(&self, child: &Item) -> Option<OsString> {
        let mut entry = WIN32_FIND_DATAW::default();
        unsafe {
            SHGetDataFromIDListW(
                &self.folder,
                child.0,
                SHGDFIL_FINDDATA,
                (&raw mut entry).cast(),
                size_of::<WIN32_FIND_DATAW>() as i32,
            )
            .ok()?;
        }
        let length = entry.cFileName.iter().position(|&unit| unit == 0)?;
        Some(OsString::from_wide(&entry.cFileName[..length]))
    }
}

impl Iterator for Children<'_> {
    type Item = Child;

    fn next(&mut self) -> Option<Child> {
        let entries = self.entries.as_ref()?;
        let mut next = [ptr::null_mut()];
        while unsafe { entries.Next(&mut next, None) } == S_OK {
            let relative = Item(next[0]);
            if let Some(name) = self.name(&relative) {
                let item = Item(unsafe { ILCombine(Some(self.parent.0), Some(relative.0)) });
                return Some(Child { name, item });
            }
        }
        None
    }
}

/// Bundles items into one selection.
pub fn array(items: &[Item]) -> Result<IShellItemArray> {
    // An `Item` is exactly one pointer, so a slice of them is already the
    // array of ids the shell asks for.
    let ids = unsafe { slice::from_raw_parts(items.as_ptr().cast(), items.len()) };
    unsafe { SHCreateShellItemArrayFromIDLists(ids) }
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

pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, HANDLE::default()) }
        .ok()
        .map(take)
}

/// Tells Explorer that the right-click menu has changed.
pub fn refresh_menus() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

fn take(text: PWSTR) -> PathBuf {
    unsafe {
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.as_ptr().cast_const().cast()));
        path
    }
}

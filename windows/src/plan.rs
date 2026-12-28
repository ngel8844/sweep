use std::{
    fs::{self, DirEntry},
    io,
    path::{self, Path, PathBuf},
    time::SystemTime,
};

use crate::{protected::Protected, Error, Result};

/// Holds a folder's icon and display name, so it stays with the folder.
const FOLDER_SETTINGS: &str = "desktop.ini";

/// Lists what a sweep of `selection` would move: everything directly inside
/// each selected folder, or with `before`, only what was last modified before
/// that moment. Nothing is listed if any folder is protected.
pub fn contents(
    selection: &[PathBuf],
    protected: &Protected,
    before: Option<SystemTime>,
) -> Result<Vec<PathBuf>> {
    let mut items = Vec::new();
    for folder in outermost(selection) {
        if protected.covers(&folder.real) {
            return Err(Error::Protected(folder.given));
        }
        for entry in fs::read_dir(&folder.given)? {
            let entry = entry?;
            let name = entry.file_name();
            if !name.eq_ignore_ascii_case(FOLDER_SETTINGS) && predates(&entry, before)? {
                items.push(entry.path());
            }
        }
    }
    Ok(items)
}

fn predates(entry: &DirEntry, moment: Option<SystemTime>) -> io::Result<bool> {
    match moment {
        Some(moment) => Ok(entry.metadata()?.modified()? < moment),
        None => Ok(true),
    }
}

struct Folder {
    given: PathBuf,
    real: PathBuf,
}

impl Folder {
    fn locate(path: &Path) -> Option<Self> {
        let real = fs::canonicalize(path).ok()?;
        let given = path::absolute(path).ok()?;
        real.is_dir().then_some(Self { given, real })
    }
}

/// Drops duplicates and folders that sit inside another selected folder,
/// since sweeping the outer one already takes them.
fn outermost(selection: &[PathBuf]) -> Vec<Folder> {
    let mut folders: Vec<Folder> = selection
        .iter()
        .filter_map(|path| Folder::locate(path))
        .collect();
    folders.sort_by(|a, b| a.real.cmp(&b.real));
    folders.dedup_by(|inner, outer| inner.real.starts_with(&outer.real));
    folders
}

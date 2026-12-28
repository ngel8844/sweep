use std::{
    fs,
    path::{self, Path, PathBuf},
};

use crate::{protected::Protected, Error, Result};

/// Holds a folder's icon and display name, so it stays with the folder.
const FOLDER_SETTINGS: &str = "desktop.ini";

/// Lists what a sweep of `selection` would move: everything directly inside
/// each selected folder. Nothing is touched if any folder is protected.
pub fn contents(selection: &[PathBuf], protected: &Protected) -> Result<Vec<PathBuf>> {
    let mut items = Vec::new();
    for folder in outermost(selection) {
        if protected.covers(&folder.real) {
            return Err(Error::Protected(folder.given));
        }
        for entry in fs::read_dir(&folder.given)? {
            let entry = entry?;
            if !entry.file_name().eq_ignore_ascii_case(FOLDER_SETTINGS) {
                items.push(entry.path());
            }
        }
    }
    Ok(items)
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

use std::{
    ffi::OsStr,
    fs, io,
    path::{self, Path, PathBuf},
    time::SystemTime,
};

use crate::{protected::Protected, shell::Item, Error, Result};

/// Files that belong to the folder rather than to its contents: Explorer's
/// settings for it, and the placeholders that keep an empty folder in git.
const STAYS: [&str; 3] = ["desktop.ini", ".gitkeep", ".keep"];

/// Lists what a sweep of `selection` would move: everything directly inside
/// each selected folder, or with `before`, only what was last modified before
/// that moment. Nothing is listed if any folder is protected.
pub fn contents(
    selection: &[PathBuf],
    protected: &Protected,
    before: Option<SystemTime>,
) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    for folder in outermost(selection) {
        if protected.covers(&folder.real) {
            return Err(Error::Protected(folder.given));
        }
        let Some(shown) = Item::at(&folder.given) else {
            continue;
        };
        for child in shown.children()? {
            if !stays(&child.name) && predates(&folder.given, &child.name, before)? {
                items.push(child.item);
            }
        }
    }
    Ok(items)
}

fn stays(name: &OsStr) -> bool {
    STAYS.iter().any(|kept| name.eq_ignore_ascii_case(kept))
}

fn predates(folder: &Path, name: &OsStr, moment: Option<SystemTime>) -> io::Result<bool> {
    let Some(moment) = moment else {
        return Ok(true);
    };
    Ok(fs::symlink_metadata(folder.join(name))?.modified()? < moment)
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

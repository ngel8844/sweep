use std::{
    ffi::OsStr,
    fs, io,
    path::{self, Path, PathBuf},
    time::SystemTime,
};

use crate::{
    keep::Keep,
    protected::Protected,
    shell::{Child, Item},
    Error, Result,
};

/// Files that belong to the folder rather than to its contents: Explorer's
/// settings for it, its keep list, and the placeholders that keep an empty
/// folder in git.
const STAYS: [&str; 4] = ["desktop.ini", Keep::FILE, ".gitkeep", ".keep"];

/// Narrows a sweep down from everything in the folder.
#[derive(Default)]
pub struct Filter {
    /// Only take items last modified before this moment.
    pub before: Option<SystemTime>,
    /// Leave this many of the most recently modified items in each folder.
    pub keep_newest: usize,
}

/// Lists what a sweep of `selection` would move: everything directly inside
/// each selected folder that its keep list and `filter` let go. Nothing is
/// listed if any folder is protected.
pub fn contents(
    selection: &[PathBuf],
    protected: &Protected,
    filter: &Filter,
) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    for folder in outermost(selection) {
        if protected.covers(&folder.real) {
            return Err(Error::Protected(folder.given));
        }
        let Some(shown) = Item::at(&folder.given) else {
            continue;
        };
        let keep = Keep::of(&folder.given);
        let leaving = shown
            .children()?
            .filter(|child| !stays(&child.name) && !keep.holds(&child.name));
        items.extend(filter.narrow(&folder.given, leaving)?);
    }
    Ok(items)
}

impl Filter {
    fn narrow(
        &self,
        folder: &Path,
        children: impl Iterator<Item = Child>,
    ) -> io::Result<Vec<Item>> {
        if self.before.is_none() && self.keep_newest == 0 {
            return Ok(children.map(|child| child.item).collect());
        }

        let mut dated = Vec::new();
        for child in children {
            let modified = fs::symlink_metadata(folder.join(&child.name))?.modified()?;
            dated.push((modified, child));
        }
        dated.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));

        let old_enough = |modified: SystemTime| self.before.is_none_or(|moment| modified < moment);
        Ok(dated
            .into_iter()
            .skip(self.keep_newest)
            .filter(|(modified, _)| old_enough(*modified))
            .map(|(_, child)| child.item)
            .collect())
    }
}

fn stays(name: &OsStr) -> bool {
    STAYS.iter().any(|kept| name.eq_ignore_ascii_case(kept))
}

/// A selected path, as it was given and as it resolves on disk.
pub(crate) struct Place {
    pub given: PathBuf,
    pub real: PathBuf,
}

impl Place {
    pub(crate) fn locate(path: &Path) -> Option<Self> {
        let real = fs::canonicalize(path).ok()?;
        let given = path::absolute(path).ok()?;
        Some(Self { given, real })
    }
}

/// The selected folders, without repeats and without folders that sit inside
/// another selected folder, since the outer one already covers them.
pub(crate) fn outermost(selection: &[PathBuf]) -> Vec<Place> {
    let mut folders: Vec<Place> = selection
        .iter()
        .filter_map(|path| Place::locate(path))
        .filter(|place| place.real.is_dir())
        .collect();
    folders.sort_by(|a, b| a.real.cmp(&b.real));
    folders.dedup_by(|inner, outer| inner.real.starts_with(&outer.real));
    folders
}

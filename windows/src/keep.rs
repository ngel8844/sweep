use std::{ffi::OsStr, fs, path::Path};

use windows::{core::HSTRING, Win32::UI::Shell::PathMatchSpecW};

/// What a folder's keep list says should always stay in it.
///
/// The list is a plain text file in the folder with one name per line.
/// `*` and `?` stand in for any characters, so `*.pdf` keeps every PDF.
/// Blank lines and lines starting with `#` are ignored.
#[derive(Default)]
pub struct Keep(Vec<HSTRING>);

impl Keep {
    pub const FILE: &'static str = ".sweepkeep";

    /// Reads the keep list of `folder`. Most folders don't have one.
    pub fn of(folder: &Path) -> Self {
        let list = fs::read_to_string(folder.join(Self::FILE)).unwrap_or_default();
        let names = list
            .trim_start_matches('\u{feff}')
            .lines()
            .map(|line| line.trim().trim_end_matches(['/', '\\']))
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        Self(names.map(HSTRING::from).collect())
    }

    pub fn holds(&self, name: &OsStr) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let name = HSTRING::from(name);
        self.0
            .iter()
            .any(|kept| unsafe { PathMatchSpecW(&name, kept) }.as_bool())
    }
}

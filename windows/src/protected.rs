use std::{
    fs,
    path::{Path, PathBuf},
};

use windows::{core::GUID, Win32::UI::Shell::*};

use crate::shell;

/// The folders Sweep refuses to empty.
pub struct Protected {
    landmarks: Vec<PathBuf>,
    sealed: Vec<PathBuf>,
}

impl Protected {
    /// `landmarks` must survive, so they and everything above them are off
    /// limits. `sealed` folders are off limits all the way down.
    pub fn new(landmarks: Vec<PathBuf>, sealed: Vec<PathBuf>) -> Self {
        Self { landmarks, sealed }
    }

    pub fn system() -> Self {
        let locate = |folders: &[GUID]| {
            folders
                .iter()
                .filter_map(shell::known_folder)
                .filter_map(|folder| fs::canonicalize(folder).ok())
                .collect()
        };
        Self::new(
            locate(&[
                FOLDERID_Profile,
                FOLDERID_LocalAppData,
                FOLDERID_RoamingAppData,
                FOLDERID_ProgramData,
                FOLDERID_ProgramFiles,
                FOLDERID_ProgramFilesX86,
                FOLDERID_Windows,
            ]),
            locate(&[FOLDERID_Windows]),
        )
    }

    /// Expects a canonical path.
    pub fn covers(&self, folder: &Path) -> bool {
        folder.parent().is_none()
            || self.landmarks.iter().any(|mark| mark.starts_with(folder))
            || self.sealed.iter().any(|seal| folder.starts_with(seal))
    }
}

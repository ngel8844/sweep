//! Finds files in a selection whose contents are exactly the same.

use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::{self, File, Metadata},
    io::{self, Read},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

use windows::Win32::{
    Foundation::HANDLE,
    Security::Cryptography::{
        BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE,
        BCRYPT_SHA256_ALG_HANDLE,
    },
    Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_HIDDEN,
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM,
        FILE_FLAG_SEQUENTIAL_SCAN,
    },
};

use crate::{
    keep::Keep,
    plan::{self, Place},
    protected::Protected,
    Error, Result,
};

/// Files are told apart by this much of their start before any is read whole.
const HEAD: u64 = 16 * 1024;
const BLOCK: usize = 256 * 1024;

const OUT_OF_SIGHT: u32 = FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0;

/// Links, and files whose contents would have to be downloaded first.
const ELSEWHERE: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0
    | FILE_ATTRIBUTE_OFFLINE.0
    | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;

/// An extra copy of a file that stays somewhere else in the selection.
#[derive(Debug)]
pub struct Duplicate {
    pub path: PathBuf,
    pub size: u64,
}

/// Lists the extra copies among the selected files and everything inside the
/// selected folders. One file of each identical set stays: the one created
/// first, or between files of the same age, the one with the shortest name.
///
/// Hidden files and folders, links, empty files, files that only exist in
/// the cloud and anything a keep list names are never looked at. Raising
/// `stop` ends the search early.
pub fn find(
    selection: &[PathBuf],
    protected: &Protected,
    stop: &AtomicBool,
) -> Result<Vec<Duplicate>> {
    let files = candidates(selection, protected, stop)?;
    let mut block = vec![0; BLOCK];
    let mut extras = Vec::new();

    for sized in alike(files, |file| Some(file.size)) {
        for started in alike(sized, |file| digest(&file.path, HEAD, &mut block, stop)) {
            let identical = if started[0].size <= HEAD {
                vec![started]
            } else {
                alike(started, |file| {
                    digest(&file.path, u64::MAX, &mut block, stop)
                })
            };
            extras.extend(identical.into_iter().flat_map(spares));
        }
    }
    extras.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(extras)
}

struct Candidate {
    path: PathBuf,
    size: u64,
    created: SystemTime,
}

impl Candidate {
    fn new(path: PathBuf, about: &Metadata) -> Option<Self> {
        let readable = about.is_file() && about.file_attributes() & ELSEWHERE == 0;
        let (size, created) = (about.len(), about.created().ok()?);
        (readable && size > 0).then_some(Self {
            path,
            size,
            created,
        })
    }

    /// Lowest stays.
    fn rank(&self) -> (SystemTime, Option<usize>, &Path) {
        let name = self.path.file_name().map(OsStr::len);
        (self.created, name, &self.path)
    }
}

fn candidates(
    selection: &[PathBuf],
    protected: &Protected,
    stop: &AtomicBool,
) -> Result<Vec<Candidate>> {
    let folders = plan::outermost(selection);
    let inside = |file: &Place| {
        folders
            .iter()
            .any(|folder| file.real.starts_with(&folder.real))
    };
    let mut loose: Vec<Place> = selection
        .iter()
        .filter_map(|path| Place::locate(path))
        .filter(|place| place.real.is_file() && !inside(place))
        .collect();
    loose.sort_by(|a, b| a.real.cmp(&b.real));
    loose.dedup_by(|a, b| a.real == b.real);

    let mut places = folders.iter().chain(&loose);
    if let Some(place) = places.find(|place| protected.covers(&place.real)) {
        return Err(Error::Protected(place.given.clone()));
    }

    let mut files = Vec::new();
    for file in loose {
        if let Ok(about) = fs::symlink_metadata(&file.given) {
            files.extend(Candidate::new(file.given, &about));
        }
    }
    for folder in folders {
        walk(folder.given, &mut files, stop);
    }
    Ok(files)
}

/// Collects the files under `top`. Folders that can't be read are passed over.
fn walk(top: PathBuf, files: &mut Vec<Candidate>, stop: &AtomicBool) {
    let mut pending = vec![top];
    while let Some(folder) = pending.pop() {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let entries: Vec<_> = entries.flatten().collect();
        let listed = |entry: &fs::DirEntry| entry.file_name().eq_ignore_ascii_case(Keep::FILE);
        let keep = if entries.iter().any(listed) {
            Keep::of(&folder)
        } else {
            Keep::default()
        };

        for entry in entries {
            let name = entry.file_name();
            let Ok(about) = entry.metadata() else {
                continue;
            };
            if hidden(&name, &about) || keep.holds(&name) {
                continue;
            }
            if about.is_dir() {
                pending.push(entry.path());
            } else {
                files.extend(Candidate::new(entry.path(), &about));
            }
        }
    }
}

fn hidden(name: &OsStr, about: &Metadata) -> bool {
    name.as_encoded_bytes().starts_with(b".") || about.file_attributes() & OUT_OF_SIGHT != 0
}

/// Sorts `files` into the sets that share a key. A file whose key is one of
/// a kind, or can't be worked out, is dropped.
fn alike<K: Ord>(
    files: Vec<Candidate>,
    mut key: impl FnMut(&Candidate) -> Option<K>,
) -> Vec<Vec<Candidate>> {
    let mut keyed: Vec<(K, Candidate)> = files
        .into_iter()
        .filter_map(|file| Some((key(&file)?, file)))
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));

    let mut sets: Vec<(K, Vec<Candidate>)> = Vec::new();
    for (key, file) in keyed {
        match sets.last_mut() {
            Some((shared, set)) if *shared == key => set.push(file),
            _ => sets.push((key, vec![file])),
        }
    }
    sets.into_iter()
        .map(|(_, set)| set)
        .filter(|set| set.len() > 1)
        .collect()
}

/// Everything in a set of identical files except the one that stays.
fn spares(mut copies: Vec<Candidate>) -> impl Iterator<Item = Duplicate> {
    copies.sort_by(|a, b| a.rank().cmp(&b.rank()));

    // Two names for one file on disk are not copies of each other.
    let mut seen = HashSet::new();
    copies.retain(|copy| identity(&copy.path).is_some_and(|file| seen.insert(file)));

    copies.into_iter().skip(1).map(|copy| Duplicate {
        path: copy.path,
        size: copy.size,
    })
}

/// The volume a file is on and its number there.
fn identity(path: &Path) -> Option<(u32, u64)> {
    let file = File::open(path).ok()?;
    let mut about = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut about) }.ok()?;
    let index = (u64::from(about.nFileIndexHigh) << 32) | u64::from(about.nFileIndexLow);
    Some((about.dwVolumeSerialNumber, index))
}

type Digest = [u8; 32];

/// The SHA-256 of the first `limit` bytes of a file. Nothing if the file
/// can't be read or the search was stopped.
fn digest(path: &Path, limit: u64, block: &mut [u8], stop: &AtomicBool) -> Option<Digest> {
    let file = File::options()
        .read(true)
        .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN.0)
        .open(path)
        .ok()?;
    let mut start = file.take(limit);
    let hash = Sha256::new()?;
    while !stop.load(Ordering::Relaxed) {
        match start.read(block) {
            Ok(0) => return hash.finish(),
            Ok(read) => hash.add(&block[..read])?,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    None
}

/// The SHA-256 that ships with Windows.
struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    fn new() -> Option<Self> {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        let made = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, None, None, 0) };
        made.is_ok().then_some(Self(hash))
    }

    fn add(&self, bytes: &[u8]) -> Option<()> {
        unsafe { BCryptHashData(self.0, bytes, 0) }
            .is_ok()
            .then_some(())
    }

    fn finish(self) -> Option<Digest> {
        let mut digest = Digest::default();
        unsafe { BCryptFinishHash(self.0, &mut digest, 0) }
            .is_ok()
            .then_some(digest)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

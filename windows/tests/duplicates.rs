use std::{
    fs::{self, File, FileTimes},
    os::windows::fs::FileTimesExt,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use sweep::{duplicates, protected::Protected, Error};
use tempfile::TempDir;

const MINUTE: Duration = Duration::from_secs(60);

fn a_while_ago() -> SystemTime {
    SystemTime::now() - 60 * MINUTE
}

/// Writes a file under `root` that says it was created at `moment`.
fn write(root: &TempDir, name: &str, contents: impl AsRef<[u8]>, moment: SystemTime) {
    let path = root.path().join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, contents).unwrap();
    let file = File::options().write(true).open(path).unwrap();
    file.set_times(FileTimes::new().set_created(moment))
        .unwrap();
}

fn search(selection: &[PathBuf], protected: &Protected, stop: bool) -> sweep::Result<Vec<String>> {
    let found = duplicates::find(selection, protected, &AtomicBool::new(stop))?;
    let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
    Ok(found.iter().map(|file| name(&file.path)).collect())
}

/// The names of the extra copies in `selection`.
fn extras(selection: &[PathBuf]) -> Vec<String> {
    search(selection, &Protected::new(vec![], vec![]), false).unwrap()
}

#[test]
fn the_copy_made_first_stays() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "report.pdf", "same", first);
    write(&root, "copies/second.pdf", "same", first + MINUTE);
    write(&root, "later/third.pdf", "same", first + 2 * MINUTE);
    write(&root, "other.pdf", "different", first);

    assert_eq!(extras(&[root.path().into()]), ["second.pdf", "third.pdf"]);
}

#[test]
fn between_copies_of_one_age_the_shortest_name_stays() {
    let root = TempDir::new().unwrap();
    let moment = a_while_ago();
    write(&root, "photo (1).jpg", "same", moment);
    write(&root, "photo.jpg", "same", moment);
    write(&root, "photo - Copy.jpg", "same", moment);

    assert_eq!(
        extras(&[root.path().into()]),
        ["photo (1).jpg", "photo - Copy.jpg"]
    );
}

#[test]
fn every_set_of_copies_keeps_one() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "a.txt", "letters", first);
    write(&root, "a2.txt", "letters", first + MINUTE);
    write(&root, "b.txt", "numbers", first);
    write(&root, "b2.txt", "numbers", first + MINUTE);

    assert_eq!(extras(&[root.path().into()]), ["a2.txt", "b2.txt"]);
}

#[test]
fn the_same_size_is_not_the_same_file() {
    let root = TempDir::new().unwrap();
    write(&root, "a.txt", "abcd", a_while_ago());
    write(&root, "b.txt", "abce", a_while_ago());

    assert!(extras(&[root.path().into()]).is_empty());
}

#[test]
fn large_files_are_compared_to_the_last_byte() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    let film = vec![7u8; 300_000];
    let mut recut = film.clone();
    *recut.last_mut().unwrap() = 8;
    write(&root, "film.mov", &film, first);
    write(&root, "film copy.mov", &film, first + MINUTE);
    write(&root, "recut.mov", &recut, first + MINUTE);

    assert_eq!(extras(&[root.path().into()]), ["film copy.mov"]);
}

#[test]
fn empty_files_are_not_copies_of_each_other() {
    let root = TempDir::new().unwrap();
    write(&root, "a.txt", "", a_while_ago());
    write(&root, "b.txt", "", a_while_ago());

    assert!(extras(&[root.path().into()]).is_empty());
}

#[test]
fn hidden_files_and_folders_are_left_alone() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "a.txt", "same", first);
    write(&root, "b.txt", "same", first + MINUTE);
    write(&root, ".env", "same", first + MINUTE);
    write(&root, ".git/objects/a", "same", first + MINUTE);
    write(&root, "unseen.txt", "same", first + MINUTE);
    let hide = Command::new("attrib")
        .arg("+h")
        .arg(root.path().join("unseen.txt"))
        .status();
    assert!(hide.unwrap().success());

    assert_eq!(extras(&[root.path().into()]), ["b.txt"]);
}

#[test]
fn links_to_folders_are_not_followed() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "real/a.txt", "same", first);
    write(&root, "b.txt", "same", first + MINUTE);
    let link = Command::new("cmd")
        .args(["/c", "mklink", "/j"])
        .arg(root.path().join("link"))
        .arg(root.path().join("real"))
        .status();
    assert!(link.unwrap().success());

    assert_eq!(extras(&[root.path().into()]), ["b.txt"]);
}

#[test]
fn two_names_for_one_file_are_not_copies() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "a.txt", "same", first);
    fs::hard_link(root.path().join("a.txt"), root.path().join("b.txt")).unwrap();
    write(&root, "c.txt", "same", first + MINUTE);

    assert_eq!(extras(&[root.path().into()]), ["c.txt"]);
}

#[test]
fn files_can_be_selected_without_their_folder() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "a.txt", "same", first);
    write(&root, "b.txt", "same", first + MINUTE);
    write(&root, "c.txt", "same", first + 2 * MINUTE);

    let selection = ["a.txt", "b.txt"].map(|name| root.path().join(name));

    assert_eq!(extras(&selection), ["b.txt"]);
}

#[test]
fn files_and_folders_can_be_selected_together() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "loose.txt", "same", first);
    write(&root, "folder/inside.txt", "same", first + MINUTE);
    write(&root, "left out.txt", "same", first + MINUTE);

    let selection = ["loose.txt", "folder"].map(|name| root.path().join(name));

    assert_eq!(extras(&selection), ["inside.txt"]);
}

#[test]
fn a_file_selected_twice_is_not_its_own_copy() {
    let root = TempDir::new().unwrap();
    write(&root, "a.txt", "only one", a_while_ago());
    write(&root, "inner/b.txt", "another", a_while_ago());

    let selection =
        ["a.txt", ".", "a.txt", "inner", "inner/b.txt"].map(|name| root.path().join(name));

    assert!(extras(&selection).is_empty());
}

#[test]
fn a_keep_list_takes_its_files_out_of_the_search() {
    let root = TempDir::new().unwrap();
    let first = a_while_ago();
    write(&root, "a.txt", "same", first);
    write(&root, "b.txt", "same", first + MINUTE);
    write(&root, "inner/c.txt", "same", first + MINUTE);
    write(&root, "inner/.sweepkeep", "c.txt", first);

    assert_eq!(extras(&[root.path().into()]), ["b.txt"]);
}

#[test]
fn a_protected_folder_stops_the_search() {
    let root = TempDir::new().unwrap();
    write(&root, "a.txt", "same", a_while_ago());
    write(&root, "b.txt", "same", a_while_ago());
    let protected = Protected::new(vec![fs::canonicalize(root.path()).unwrap()], vec![]);

    let outcome = search(&[root.path().into()], &protected, false);

    assert!(matches!(outcome, Err(Error::Protected(_))));
}

#[test]
fn a_file_in_a_sealed_folder_stops_the_search() {
    let root = TempDir::new().unwrap();
    write(&root, "system/a.dll", "same", a_while_ago());
    write(&root, "b.dll", "same", a_while_ago());
    let sealed = fs::canonicalize(root.path().join("system")).unwrap();
    let protected = Protected::new(vec![], vec![sealed]);

    let selection = ["system/a.dll", "b.dll"].map(|name| root.path().join(name));
    let outcome = search(&selection, &protected, false);

    assert!(matches!(outcome, Err(Error::Protected(_))));
}

#[test]
fn a_stopped_search_finds_nothing() {
    let root = TempDir::new().unwrap();
    write(&root, "a.txt", "same", a_while_ago());
    write(&root, "b.txt", "same", a_while_ago());

    let found = search(&[root.path().into()], &Protected::new(vec![], vec![]), true);

    assert!(found.unwrap().is_empty());
}

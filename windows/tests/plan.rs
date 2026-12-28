use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use sweep::{plan, protected::Protected, Error};
use tempfile::TempDir;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn nothing_protected() -> Protected {
    Protected::new(vec![], vec![])
}

fn folder_with(names: &[&str]) -> TempDir {
    let folder = TempDir::new().unwrap();
    for name in names {
        fs::write(folder.path().join(name), "x").unwrap();
    }
    folder
}

fn names(items: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = items
        .iter()
        .map(|item| item.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap()
}

fn backdate(path: &Path, moment: SystemTime) {
    let file = File::options().write(true).open(path).unwrap();
    file.set_modified(moment).unwrap();
}

#[test]
fn lists_everything_directly_inside() {
    let folder = folder_with(&["a.txt", "b.txt"]);
    fs::create_dir_all(folder.path().join("nested/deep")).unwrap();

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["a.txt", "b.txt", "nested"]);
}

#[test]
fn an_empty_folder_has_nothing_to_move() {
    let folder = folder_with(&[]);

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert!(items.is_empty());
}

#[test]
fn folder_settings_stay_behind() {
    let folder = folder_with(&["Desktop.ini", "photo.jpg"]);

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["photo.jpg"]);
}

#[test]
fn placeholders_that_keep_a_folder_in_git_stay() {
    let folder = folder_with(&[".gitkeep", ".keep", "build.log"]);

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["build.log"]);
}

#[test]
fn with_a_cutoff_only_older_items_are_listed() {
    let folder = folder_with(&["old.zip", "new.zip"]);
    let now = SystemTime::now();
    backdate(&folder.path().join("old.zip"), now - 30 * DAY);

    let last_week = Some(now - 7 * DAY);
    let items = plan::contents(&[folder.path().into()], &nothing_protected(), last_week).unwrap();

    assert_eq!(names(&items), ["old.zip"]);
}

#[test]
fn a_folder_inside_another_selected_folder_is_not_listed_twice() {
    let outer = folder_with(&["a.txt"]);
    let inner = outer.path().join("inner");
    fs::create_dir(&inner).unwrap();
    fs::write(inner.join("b.txt"), "x").unwrap();

    let selection = [inner, outer.path().into(), outer.path().into()];
    let items = plan::contents(&selection, &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["a.txt", "inner"]);
}

#[test]
fn files_and_missing_paths_in_the_selection_are_ignored() {
    let folder = folder_with(&["a.txt"]);
    let selection = [folder.path().join("a.txt"), folder.path().join("gone")];

    let items = plan::contents(&selection, &nothing_protected(), None).unwrap();

    assert!(items.is_empty());
}

#[test]
fn a_protected_folder_stops_the_whole_sweep() {
    let safe = folder_with(&["a.txt"]);
    let precious = folder_with(&["b.txt"]);
    let protected = Protected::new(vec![real(precious.path())], vec![]);

    let selection = [safe.path().into(), precious.path().into()];
    let outcome = plan::contents(&selection, &protected, None);

    assert!(matches!(outcome, Err(Error::Protected(_))));
}

#[test]
fn landmarks_protect_themselves_and_their_parents_only() {
    let root = folder_with(&[]);
    let landmark = root.path().join("profile");
    let child = landmark.join("Downloads");
    fs::create_dir_all(&child).unwrap();
    let protected = Protected::new(vec![real(&landmark)], vec![]);

    assert!(protected.covers(&real(root.path())));
    assert!(protected.covers(&real(&landmark)));
    assert!(!protected.covers(&real(&child)));
}

#[test]
fn sealed_folders_are_protected_all_the_way_down() {
    let root = folder_with(&[]);
    let sealed = root.path().join("system");
    let child = sealed.join("drivers");
    fs::create_dir_all(&child).unwrap();
    let protected = Protected::new(vec![], vec![real(&sealed)]);

    assert!(protected.covers(&real(&sealed)));
    assert!(protected.covers(&real(&child)));
}

#[test]
fn drive_roots_and_system_folders_are_protected() {
    let protected = Protected::system();
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let profile = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());

    assert!(protected.covers(&real(windows.parent().unwrap())));
    assert!(protected.covers(&real(&windows.join("System32"))));
    assert!(protected.covers(&real(&profile)));
    assert!(protected.covers(&real(profile.parent().unwrap())));
    assert!(!protected.covers(&real(&std::env::temp_dir())));
}

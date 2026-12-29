use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

use sweep::{
    plan,
    protected::Protected,
    shell::{Apartment, Item},
    Error,
};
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

fn names(items: &[Item]) -> Vec<String> {
    let name = |item: &Item| {
        let path = item.path().unwrap();
        path.file_name().unwrap().to_string_lossy().into_owned()
    };
    let mut names: Vec<String> = items.iter().map(name).collect();
    names.sort();
    names
}

fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap()
}

fn mark(path: &Path, attributes: &[&str]) {
    let done = Command::new("attrib").args(attributes).arg(path).status();
    assert!(done.unwrap().success());
}

fn backdate(path: &Path, moment: SystemTime) {
    let file = File::options().write(true).open(path).unwrap();
    file.set_modified(moment).unwrap();
}

#[test]
fn lists_everything_directly_inside() {
    let _apartment = Apartment::enter().unwrap();
    let folder = folder_with(&["a.txt", "b.txt"]);
    fs::create_dir_all(folder.path().join("nested/deep")).unwrap();

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["a.txt", "b.txt", "nested"]);
}

#[test]
fn hidden_and_system_files_are_listed_too() {
    let _apartment = Apartment::enter().unwrap();
    let folder = folder_with(&["plain.txt", "hidden.txt", "system.txt"]);
    mark(&folder.path().join("hidden.txt"), &["+h"]);
    mark(&folder.path().join("system.txt"), &["+h", "+s"]);

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["hidden.txt", "plain.txt", "system.txt"]);
}

#[test]
fn an_empty_folder_has_nothing_to_move() {
    let _apartment = Apartment::enter().unwrap();
    let folder = folder_with(&[]);

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert!(items.is_empty());
}

#[test]
fn folder_settings_stay_behind() {
    let _apartment = Apartment::enter().unwrap();
    let folder = folder_with(&["Desktop.ini", "photo.jpg"]);

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["photo.jpg"]);
}

#[test]
fn placeholders_that_keep_a_folder_in_git_stay() {
    let _apartment = Apartment::enter().unwrap();
    let folder = folder_with(&[".gitkeep", ".keep", "build.log"]);

    let items = plan::contents(&[folder.path().into()], &nothing_protected(), None).unwrap();

    assert_eq!(names(&items), ["build.log"]);
}

#[test]
fn with_a_cutoff_only_older_items_are_listed() {
    let _apartment = Apartment::enter().unwrap();
    let folder = folder_with(&["old.zip", "new.zip"]);
    let now = SystemTime::now();
    backdate(&folder.path().join("old.zip"), now - 30 * DAY);

    let last_week = Some(now - 7 * DAY);
    let items = plan::contents(&[folder.path().into()], &nothing_protected(), last_week).unwrap();

    assert_eq!(names(&items), ["old.zip"]);
}

#[test]
fn a_folder_inside_another_selected_folder_is_not_listed_twice() {
    let _apartment = Apartment::enter().unwrap();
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
    let _apartment = Apartment::enter().unwrap();
    let folder = folder_with(&["a.txt"]);
    let selection = [folder.path().join("a.txt"), folder.path().join("gone")];

    let items = plan::contents(&selection, &nothing_protected(), None).unwrap();

    assert!(items.is_empty());
}

#[test]
fn a_protected_folder_stops_the_whole_sweep() {
    let _apartment = Apartment::enter().unwrap();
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

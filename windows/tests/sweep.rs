//! These tests really move files to the Recycle Bin.

use std::{
    fs::{self, File},
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant, SystemTime},
};

use sweep::{
    plan::{self, Filter},
    protected::Protected,
    recycle,
    shell::{self, Item},
    verb::Verb,
};
use tempfile::TempDir;
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER},
        UI::Shell::{IExecuteCommand, IObjectWithSelection, SHQueryRecycleBinW, SHQUERYRBINFO},
    },
};

const EXE: &str = env!("CARGO_BIN_EXE_sweep");
const DEADLINE: Duration = Duration::from_secs(30);

fn folder_with_three_items() -> TempDir {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("a.txt"), "x").unwrap();
    fs::write(folder.path().join("b.txt"), "x").unwrap();
    fs::create_dir_all(folder.path().join("nested/deep")).unwrap();
    fs::write(folder.path().join("nested/deep/c.txt"), "x").unwrap();
    folder
}

fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().next().is_none()
}

fn items_in_recycle_bin() -> i64 {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info).unwrap() };
    info.i64NumItems
}

fn retry<T, E>(mut attempt: impl FnMut() -> Result<T, E>) -> T {
    let started = Instant::now();
    loop {
        match attempt() {
            Ok(value) => return value,
            Err(_) if started.elapsed() < DEADLINE => thread::sleep(Duration::from_millis(50)),
            Err(_) => panic!("gave up after {DEADLINE:?}"),
        }
    }
}

fn finish(mut process: Child) {
    let exited = retry(|| process.try_wait().unwrap().ok_or(()));
    assert!(exited.success());
}

#[test]
fn contents_go_to_the_recycle_bin_and_the_folder_stays() {
    let _apartment = shell::Apartment::enter().unwrap();
    let folder = folder_with_three_items();
    let before = items_in_recycle_bin();

    let selection = [folder.path().into()];
    let items = plan::contents(&selection, &Protected::system(), &Filter::default()).unwrap();
    recycle::recycle(&items).unwrap();

    assert!(is_empty(folder.path()));
    assert!(items_in_recycle_bin() >= before + 3);
}

#[test]
fn recycling_nothing_is_fine() {
    let _apartment = shell::Apartment::enter().unwrap();

    recycle::recycle(&[]).unwrap();
}

#[test]
fn the_exe_sweeps_folders_named_on_the_command_line() {
    let (first, second) = (folder_with_three_items(), folder_with_three_items());

    finish(
        Command::new(EXE)
            .args([first.path(), second.path()])
            .spawn()
            .unwrap(),
    );

    assert!(is_empty(first.path()));
    assert!(is_empty(second.path()));
}

#[test]
fn older_than_leaves_recent_items_alone() {
    let folder = folder_with_three_items();
    let old = folder.path().join("a.txt");
    let last_month = SystemTime::now() - Duration::from_secs(30 * 24 * 60 * 60);
    let file = File::options().write(true).open(&old).unwrap();
    file.set_modified(last_month).unwrap();
    drop(file);

    finish(
        Command::new(EXE)
            .args(["--older-than", "7d"])
            .arg(folder.path())
            .spawn()
            .unwrap(),
    );

    assert!(!old.exists());
    assert!(folder.path().join("b.txt").exists());
    assert!(folder.path().join("nested").exists());
}

#[test]
fn the_exe_moves_extra_copies_and_leaves_one() {
    let folder = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt", "nested/c.txt"] {
        let copy = folder.path().join(name);
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::write(copy, "the same words").unwrap();
    }
    fs::write(folder.path().join("d.txt"), "other words").unwrap();

    finish(
        Command::new(EXE)
            .arg("--duplicates")
            .arg(folder.path())
            .spawn()
            .unwrap(),
    );

    let left = |name: &str| folder.path().join(name).exists();
    assert!(left("a.txt") && left("d.txt") && left("nested"));
    assert!(!left("b.txt") && !left("nested/c.txt"));
}

#[test]
fn the_newest_items_stay_when_asked() {
    let folder = folder_with_three_items();
    let old = folder.path().join("a.txt");
    let last_month = SystemTime::now() - Duration::from_secs(30 * 24 * 60 * 60);
    let file = File::options().write(true).open(&old).unwrap();
    file.set_modified(last_month).unwrap();
    drop(file);

    finish(
        Command::new(EXE)
            .args(["--keep-newest", "2"])
            .arg(folder.path())
            .spawn()
            .unwrap(),
    );

    assert!(!old.exists());
    assert!(folder.path().join("b.txt").exists());
    assert!(folder.path().join("nested").exists());
}

#[test]
fn explorer_hands_over_a_selection_through_com() {
    let _apartment = shell::Apartment::enter().unwrap();
    let (first, second) = (folder_with_three_items(), folder_with_three_items());
    let folders = [first.path(), second.path()].map(|folder| Item::at(folder).unwrap());
    let selection = shell::array(&folders).unwrap();

    let server = Command::new(EXE).arg("-Embedding").spawn().unwrap();
    let command: IExecuteCommand =
        retry(|| unsafe { CoCreateInstance(&Verb::Contents.class(), None, CLSCTX_LOCAL_SERVER) });
    unsafe {
        command
            .cast::<IObjectWithSelection>()
            .unwrap()
            .SetSelection(&selection)
            .unwrap();
        command.Execute().unwrap();
    }
    drop(command);
    finish(server);

    assert!(is_empty(first.path()));
    assert!(is_empty(second.path()));
}

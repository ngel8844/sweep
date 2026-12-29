use std::fs;

use sweep::size;
use tempfile::TempDir;

#[test]
fn a_file_is_as_big_as_its_contents() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("a.bin");
    fs::write(&file, [0u8; 1000]).unwrap();

    assert_eq!(size::of(&file), 1000);
}

#[test]
fn a_folder_is_as_big_as_everything_inside_it() {
    let folder = TempDir::new().unwrap();
    fs::create_dir_all(folder.path().join("nested/deep")).unwrap();
    fs::write(folder.path().join("a.bin"), [0u8; 1000]).unwrap();
    fs::write(folder.path().join("nested/b.bin"), [0u8; 200]).unwrap();
    fs::write(folder.path().join("nested/deep/c.bin"), [0u8; 30]).unwrap();

    assert_eq!(size::of(folder.path()), 1230);
}

#[test]
fn something_missing_has_no_size() {
    let folder = TempDir::new().unwrap();

    assert_eq!(size::of(&folder.path().join("gone")), 0);
}

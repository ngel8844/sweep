//! Installing is a copy of this exe plus a handful of per-user registry
//! values. No administrator rights, no separate installer.

use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process,
};

use windows::Win32::UI::Shell::FOLDERID_LocalAppData;

use crate::{registry, shell, verb::Verb, Result};

/// A line in the right-click menu.
struct Entry {
    verb: Verb,
    text: &'static str,
    /// One key for each kind of thing the entry shows up on: folders, the
    /// empty space inside an open folder, and for duplicates, files.
    keys: &'static [&'static str],
    /// What the exe is started with when the entry is chosen.
    arguments: &'static str,
}

const ENTRIES: [Entry; 2] = [
    Entry {
        verb: Verb::Contents,
        text: "Move contents to Recycle Bin",
        keys: &[
            r"Software\Classes\Directory\shell\Sweep",
            r"Software\Classes\Directory\Background\shell\Sweep",
        ],
        arguments: "",
    },
    Entry {
        verb: Verb::Duplicates,
        text: "Move duplicates to Recycle Bin",
        keys: &[
            r"Software\Classes\Directory\shell\SweepDuplicates",
            r"Software\Classes\Directory\Background\shell\SweepDuplicates",
            r"Software\Classes\*\shell\SweepDuplicates",
        ],
        arguments: " --duplicates",
    },
];

const CLASSES: &str = r"Software\Classes\CLSID";
const APP_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Sweep";

pub fn installed() -> bool {
    registry::has(APP_KEY, "UninstallString")
}

pub fn install() -> Result<()> {
    let exe = place()?;

    for entry in ENTRIES {
        let class = class(entry.verb);
        for key in entry.keys {
            registry::set(key, "", entry.text)?;
            registry::set(key, "Icon", "imageres.dll,-54")?;
            registry::set(key, "MultiSelectModel", "Player")?;
            registry::set(&format!(r"{key}\command"), "DelegateExecute", &class)?;
        }
        registry::set(
            &format!(r"{CLASSES}\{class}\LocalServer32"),
            "",
            quoted(&exe, entry.arguments),
        )?;
    }

    registry::set(APP_KEY, "DisplayName", "Sweep")?;
    registry::set(APP_KEY, "DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    registry::set(APP_KEY, "DisplayIcon", &exe)?;
    registry::set(APP_KEY, "InstallLocation", home()?)?;
    registry::set(APP_KEY, "UninstallString", quoted(&exe, " --uninstall"))?;
    registry::set_number(APP_KEY, "NoModify", 1)?;
    registry::set_number(APP_KEY, "NoRepair", 1)?;

    shell::refresh_menus();
    Ok(())
}

pub fn uninstall() -> Result<()> {
    for entry in ENTRIES {
        for key in entry.keys {
            registry::remove(key)?;
        }
        registry::remove(&format!(r"{CLASSES}\{}", class(entry.verb)))?;
    }
    registry::remove(APP_KEY)?;
    shell::refresh_menus();

    let home = home()?;
    step_aside(&home);
    match fs::remove_dir_all(&home) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn home() -> io::Result<PathBuf> {
    shell::known_folder(&FOLDERID_LocalAppData)
        .map(|data| data.join("Programs").join("Sweep"))
        .ok_or_else(|| io::Error::other("Couldn’t find your AppData folder."))
}

/// The COM class behind an entry, the way the registry spells it.
fn class(verb: Verb) -> String {
    format!("{{{:?}}}", verb.class())
}

fn quoted(exe: &Path, arguments: &str) -> OsString {
    let mut command = OsString::from("\"");
    command.push(exe);
    command.push("\"");
    command.push(arguments);
    command
}

/// Copies the running exe into place, unless it is already running from there.
fn place() -> io::Result<PathBuf> {
    let home = home()?;
    let target = home.join("sweep.exe");
    let source = env::current_exe()?;
    if fs::canonicalize(&source).ok() != fs::canonicalize(&target).ok() {
        fs::create_dir_all(&home)?;
        fs::copy(&source, &target)?;
    }
    Ok(target)
}

/// Windows won't delete a running exe but will let it be moved, so when the
/// installed copy uninstalls itself it first moves out to the temp folder.
fn step_aside(home: &Path) {
    let Ok(exe) = env::current_exe() else { return };
    if exe.starts_with(home) {
        let parked = env::temp_dir().join(format!("sweep-{}.old", process::id()));
        let _ = fs::rename(exe, parked);
    }
}

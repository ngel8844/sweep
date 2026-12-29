use std::ptr;

use sweep::{setup, shell::Item, Result};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, WindowsAndMessaging::*},
    },
};

/// The app icon, by its id in this exe's resources.
const ICON: PCWSTR = PCWSTR(ptr::without_provenance(1));

const INSTALL: i32 = 100;
const REMOVE: i32 = 101;

const PITCH: &str =
    "Sweep empties a folder into the Recycle Bin and leaves the folder where it is.";
const USAGE: &str = "Right-click a folder and choose “Move contents to Recycle Bin”. \
    On Windows 11 it sits under “Show more options”.\n\n\
    Press Ctrl+Z in File Explorer to put everything back.";

/// The whole installer: one question, one confirmation.
pub fn setup() -> Result<()> {
    let choice = if setup::installed() {
        ask(
            "Sweep is installed",
            USAGE,
            &[
                button(INSTALL, w!("Reinstall")),
                button(REMOVE, w!("Remove")),
            ],
        )?
    } else {
        ask(
            "Add “Move contents to Recycle Bin” to the right-click menu?",
            PITCH,
            &[button(INSTALL, w!("Install"))],
        )?
    };
    match choice {
        INSTALL => {
            setup::install()?;
            ask("Sweep is ready", USAGE, &[])?;
        }
        REMOVE => {
            setup::uninstall()?;
            ask("Sweep has been removed", "", &[])?;
        }
        _ => {}
    }
    Ok(())
}

/// What `--dry-run` shows instead of sweeping.
pub fn preview(items: &[Item]) -> Result<()> {
    const SHOWN: usize = 12;

    let headline = match items.len() {
        0 => "Nothing to move".to_owned(),
        1 => "Sweep would move 1 item".to_owned(),
        count => format!("Sweep would move {count} items"),
    };
    let mut names: Vec<String> = items
        .iter()
        .take(SHOWN)
        .filter_map(|item| Some(item.path()?.file_name()?.to_string_lossy().into_owned()))
        .collect();
    if items.len() > SHOWN {
        names.push(format!("and {} more", items.len() - SHOWN));
    }
    ask(&headline, &names.join("\n"), &[])?;
    Ok(())
}

pub fn alert(text: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("Sweep"),
            MB_OK | MB_ICONWARNING,
        )
    };
}

fn button(id: i32, label: PCWSTR) -> TASKDIALOG_BUTTON {
    TASKDIALOG_BUTTON {
        nButtonID: id,
        pszButtonText: label,
    }
}

/// Shows a dialog and returns the id of the button pressed. With no buttons
/// of its own it is a plain notice with OK.
fn ask(headline: &str, detail: &str, buttons: &[TASKDIALOG_BUTTON]) -> windows::core::Result<i32> {
    let (headline, detail) = (HSTRING::from(headline), HSTRING::from(detail));
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: unsafe { GetModuleHandleW(None)? }.into(),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: ICON },
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: if buttons.is_empty() {
            TDCBF_OK_BUTTON
        } else {
            TDCBF_CANCEL_BUTTON
        },
        pszWindowTitle: w!("Sweep"),
        pszMainInstruction: PCWSTR(headline.as_ptr()),
        pszContent: PCWSTR(detail.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        ..Default::default()
    };
    let mut pressed = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, None)? };
    Ok(pressed)
}

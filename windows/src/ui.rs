use std::{
    cell::OnceCell,
    path::{Path, PathBuf},
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
};

use sweep::{
    duplicates::{self, Duplicate},
    protected::Protected,
    setup,
    shell::Item,
    size, Result, Then,
};
use windows::{
    core::{w, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, S_OK, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, Shell::StrFormatByteSizeW, WindowsAndMessaging::*},
    },
};

/// The app icon, by its id in this exe's resources.
const ICON: PCWSTR = PCWSTR(ptr::without_provenance(1));

const INSTALL: i32 = 100;
const REMOVE: i32 = 101;
const MOVE: i32 = 102;

const PITCH: &str =
    "Sweep empties a folder into the Recycle Bin and leaves the folder where it is. \
    It can also clear out duplicate files and keep one copy of each.";
const USAGE: &str = "Right-click a folder and choose “Move contents to Recycle Bin”. \
    To clear out repeats, select files or folders and choose “Move duplicates to Recycle Bin”.\n\n\
    On Windows 11 both sit under “Show more options”. \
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
    let paths: Vec<PathBuf> = items.iter().filter_map(Item::path).collect();
    let headline = if items.is_empty() {
        "Nothing to move".to_owned()
    } else {
        let size = paths.iter().map(|path| size::of(path)).sum();
        format!(
            "Sweep would move {} ({})",
            counted(items.len(), "item"),
            amount(size)
        )
    };
    let names = paths
        .iter()
        .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
    ask(&headline, &listing(names), &[])?;
    Ok(())
}

/// Looks for duplicates among `paths` behind a dialog that can be cancelled,
/// then shows what turned up. Returns the files to move: the ones found if
/// the user agreed, none otherwise.
pub fn search(paths: Vec<PathBuf>, then: Then) -> Result<Vec<Duplicate>> {
    let stop = Arc::new(AtomicBool::new(false));
    let (report, found) = mpsc::channel();
    thread::spawn({
        let stop = stop.clone();
        move || {
            let _ = report.send(duplicates::find(&paths, &Protected::system(), &stop));
        }
    });

    let search = Search {
        then,
        found,
        outcome: OnceCell::new(),
        verdict: OnceCell::new(),
    };
    let looking = Page::new("Looking for duplicates…", "", &[]);
    let mut config = looking.config();
    config.dwFlags = config.dwFlags | TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER;
    config.dwCommonButtons = TDCBF_CANCEL_BUTTON;
    config.pfCallback = Some(Search::notified);
    config.lpCallbackData = &raw const search as isize;
    let pressed = show(&config);
    stop.store(true, Ordering::Relaxed);

    match (search.outcome.into_inner(), pressed?) {
        (Some(Ok(found)), MOVE) => Ok(found),
        (Some(Err(error)), _) => Err(error),
        _ => Ok(Vec::new()),
    }
}

/// A search for duplicates and the dialog waiting on it.
struct Search {
    then: Then,
    found: Receiver<Result<Vec<Duplicate>>>,
    outcome: OnceCell<Result<Vec<Duplicate>>>,
    /// The page shown once the search is over. The dialog keeps pointing at
    /// it, so it lives as long as the search does.
    verdict: OnceCell<(Page, TASKDIALOGCONFIG)>,
}

impl Search {
    unsafe extern "system" fn notified(
        dialog: HWND,
        event: TASKDIALOG_NOTIFICATIONS,
        _: WPARAM,
        _: LPARAM,
        search: isize,
    ) -> HRESULT {
        let search = &*(search as *const Self);
        if event == TDN_CREATED {
            send(dialog, TDM_SET_PROGRESS_BAR_MARQUEE, 1, 0);
        } else if event == TDN_TIMER && search.outcome.get().is_none() {
            search.check(dialog);
        }
        S_OK
    }

    /// Turns the page once the search has reported back. A search that
    /// failed closes the dialog instead, and its error is shown on its own.
    fn check(&self, dialog: HWND) {
        let Ok(outcome) = self.found.try_recv() else {
            return;
        };
        match self.outcome.get_or_init(|| outcome) {
            Ok(found) => {
                let (_, config) = self.verdict.get_or_init(|| {
                    let page = verdict(found, self.then);
                    let config = page.config();
                    (page, config)
                });
                send(dialog, TDM_NAVIGATE_PAGE, 0, ptr::from_ref(config) as isize);
            }
            Err(_) => send(dialog, TDM_CLICK_BUTTON, IDCANCEL.0 as usize, 0),
        }
    }
}

/// What the dialog says once the search is over.
fn verdict(found: &[Duplicate], then: Then) -> Page {
    if found.is_empty() {
        return Page::new(
            "No duplicates found",
            "No two files here have the same contents.",
            &[],
        );
    }
    let count = counted(found.len(), "duplicate");
    let size = amount(found.iter().map(|file| file.size).sum());
    let names = listing(found.iter().map(|file| nearby(&file.path)));
    if then == Then::Show {
        return Page::new(&format!("Sweep would move {count} ({size})"), &names, &[]);
    }
    Page::new(
        &format!("Move {count} to the Recycle Bin?"),
        &format!("One copy of each file stays. The rest take up {size}.\n\n{names}"),
        &[button(MOVE, w!("Move to Recycle Bin"))],
    )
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

fn counted(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        _ => format!("{count} {noun}s"),
    }
}

/// A size the way Explorer writes it, like “1.2 GB”.
fn amount(bytes: u64) -> String {
    let mut text = [0u16; 32];
    unsafe { StrFormatByteSizeW(bytes as i64, &mut text) };
    let length = text.iter().position(|&unit| unit == 0).unwrap_or(0);
    String::from_utf16_lossy(&text[..length])
}

/// The first few names, one to a line.
fn listing(mut names: impl Iterator<Item = String>) -> String {
    const SHOWN: usize = 12;

    let mut lines: Vec<String> = names.by_ref().take(SHOWN).collect();
    match names.count() {
        0 => {}
        more => lines.push(format!("and {more} more")),
    }
    lines.join("\n")
}

/// A file's name with the folder it sits in, enough to tell copies apart.
fn nearby(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match path.parent().and_then(Path::file_name) {
        Some(folder) => format!("{}\\{name}", folder.to_string_lossy()),
        None => name.into_owned(),
    }
}

fn button(id: i32, label: PCWSTR) -> TASKDIALOG_BUTTON {
    TASKDIALOG_BUTTON {
        nButtonID: id,
        pszButtonText: label,
    }
}

/// One screen of a dialog. It owns the text its config points at.
struct Page {
    headline: HSTRING,
    detail: HSTRING,
    buttons: Vec<TASKDIALOG_BUTTON>,
}

impl Page {
    /// With no buttons of its own a page is a plain notice with OK.
    fn new(headline: &str, detail: &str, buttons: &[TASKDIALOG_BUTTON]) -> Self {
        Self {
            headline: headline.into(),
            detail: detail.into(),
            buttons: buttons.to_vec(),
        }
    }

    fn config(&self) -> TASKDIALOGCONFIG {
        TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            hInstance: unsafe { GetModuleHandleW(None) }.unwrap_or_default().into(),
            Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: ICON },
            dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
            dwCommonButtons: if self.buttons.is_empty() {
                TDCBF_OK_BUTTON
            } else {
                TDCBF_CANCEL_BUTTON
            },
            pszWindowTitle: w!("Sweep"),
            pszMainInstruction: PCWSTR(self.headline.as_ptr()),
            pszContent: PCWSTR(self.detail.as_ptr()),
            cButtons: self.buttons.len() as u32,
            pButtons: self.buttons.as_ptr(),
            ..Default::default()
        }
    }
}

/// Shows a dialog and returns the id of the button pressed.
fn ask(headline: &str, detail: &str, buttons: &[TASKDIALOG_BUTTON]) -> windows::core::Result<i32> {
    show(&Page::new(headline, detail, buttons).config())
}

fn show(config: &TASKDIALOGCONFIG) -> windows::core::Result<i32> {
    let mut pressed = 0;
    unsafe { TaskDialogIndirect(config, Some(&mut pressed), None, None)? };
    Ok(pressed)
}

fn send(dialog: HWND, message: TASKDIALOG_MESSAGES, wparam: usize, lparam: isize) {
    unsafe { SendMessageW(dialog, message.0 as u32, WPARAM(wparam), LPARAM(lparam)) };
}

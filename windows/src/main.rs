#![windows_subsystem = "windows"]

mod ui;

use std::{env, process::ExitCode, sync::atomic::AtomicBool};

use sweep::{
    duplicates, plan,
    protected::Protected,
    recycle, setup,
    shell::{Apartment, Item},
    verb, Mode, Request, Result, Then,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            ui::alert(&error.to_string());
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let _apartment = Apartment::enter()?;
    match Mode::parse(env::args_os().skip(1))? {
        Mode::Setup => ui::setup(),
        Mode::Install => setup::install(),
        Mode::Uninstall => setup::uninstall(),
        Mode::Serve(entry) => sweep(Request::from_menu(entry, verb::serve(entry)?)),
        Mode::Sweep(request) => sweep(request),
    }
}

fn sweep(request: Request) -> Result<()> {
    if request.duplicates {
        return sweep_duplicates(request);
    }
    let items = plan::contents(&request.paths, &Protected::system(), &request.filter())?;
    match request.then {
        Then::Show => ui::preview(&items),
        _ => recycle::recycle(&items),
    }
}

fn sweep_duplicates(request: Request) -> Result<()> {
    if request.paths.is_empty() {
        return Ok(());
    }
    let found = match request.then {
        Then::Move => {
            let never = AtomicBool::new(false);
            duplicates::find(&request.paths, &Protected::system(), &never)?
        }
        then => ui::search(request.paths, then)?,
    };
    let items: Vec<Item> = found
        .iter()
        .filter_map(|file| Item::at(&file.path))
        .collect();
    recycle::recycle(&items)
}

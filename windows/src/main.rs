#![windows_subsystem = "windows"]

mod ui;

use std::{env, process::ExitCode};

use sweep::{
    plan, protected::Protected, recycle, setup, shell::Apartment, verb, Mode, Request, Result,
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
        Mode::Serve => sweep(&Request::everything_in(verb::serve()?)),
        Mode::Sweep(request) => sweep(&request),
    }
}

fn sweep(request: &Request) -> Result<()> {
    let items = plan::contents(&request.folders, &Protected::system(), request.cutoff())?;
    if request.dry_run {
        ui::preview(&items)
    } else {
        recycle::recycle(&items)
    }
}

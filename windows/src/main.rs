#![windows_subsystem = "windows"]

mod ui;

use std::{env, path::PathBuf, process::ExitCode};

use sweep::{plan, protected::Protected, recycle, setup, shell::Apartment, verb, Mode, Result};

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
    match Mode::parse(env::args_os().skip(1)) {
        Mode::Setup => ui::setup(),
        Mode::Install => setup::install(),
        Mode::Uninstall => setup::uninstall(),
        Mode::Serve => sweep(&verb::serve()?),
        Mode::Sweep(folders) => sweep(&folders),
    }
}

fn sweep(folders: &[PathBuf]) -> Result<()> {
    recycle::recycle(&plan::contents(folders, &Protected::system())?)
}

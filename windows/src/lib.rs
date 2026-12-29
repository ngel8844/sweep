//! Sweep empties folders into the Recycle Bin and leaves the folders in place.
//! It can also take just the extra copies of identical files.

pub mod duplicates;
pub mod keep;
pub mod plan;
pub mod protected;
pub mod recycle;
pub mod setup;
pub mod shell;
pub mod size;
pub mod verb;

mod error;
mod mode;
mod registry;

pub use error::{Error, Result};
pub use mode::{Mode, Request, Then};

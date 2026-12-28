//! Sweep empties folders into the Recycle Bin and leaves the folders in place.

pub mod plan;
pub mod protected;
pub mod recycle;
pub mod setup;
pub mod shell;
pub mod verb;

mod error;
mod mode;
mod registry;

pub use error::{Error, Result};
pub use mode::{Mode, Request};

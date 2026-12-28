//! Sweep empties folders into the Recycle Bin and leaves the folders in place.

pub mod plan;
pub mod protected;
pub mod recycle;
pub mod shell;

mod error;

pub use error::{Error, Result};

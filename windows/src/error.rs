use std::{ffi::OsString, fmt, io, path::PathBuf};

#[derive(Debug)]
pub enum Error {
    Protected(PathBuf),
    Age(OsString),
    Count(OsString),
    /// `--duplicates` was combined with an option that narrows a sweep.
    Mixed,
    Io(io::Error),
    Shell(windows::core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protected(path) => {
                let name = path.file_name().unwrap_or(path.as_os_str());
                write!(
                    f,
                    "“{}” is part of the system. Sweep leaves it alone.",
                    name.to_string_lossy()
                )
            }
            Self::Age(text) => write!(
                f,
                "“{}” isn’t an age Sweep understands. Use a number and a unit, like 12h, 30d or 2w.",
                text.to_string_lossy()
            ),
            Self::Count(text) => write!(
                f,
                "“{}” isn’t a count Sweep understands. --keep-newest takes a whole number, like 5.",
                text.to_string_lossy()
            ),
            Self::Mixed => f.write_str(
                "--duplicates works on its own. Leave out --older-than and --keep-newest.",
            ),
            Self::Io(error) => error.fmt(f),
            Self::Shell(error) => f.write_str(&error.message()),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<windows::core::Error> for Error {
    fn from(error: windows::core::Error) -> Self {
        Self::Shell(error)
    }
}

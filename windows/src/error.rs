use std::{ffi::OsString, fmt, io, path::PathBuf};

#[derive(Debug)]
pub enum Error {
    Protected(PathBuf),
    Age(OsString),
    Io(io::Error),
    Shell(windows::core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protected(folder) => {
                let name = folder.file_name().unwrap_or(folder.as_os_str());
                write!(
                    f,
                    "“{}” is a system folder. Sweep leaves those alone.",
                    name.to_string_lossy()
                )
            }
            Self::Age(text) => write!(
                f,
                "“{}” isn’t an age Sweep understands. Use a number and a unit, like 12h, 30d or 2w.",
                text.to_string_lossy()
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

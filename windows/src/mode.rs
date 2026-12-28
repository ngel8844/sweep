use std::{
    ffi::{OsStr, OsString},
    path::PathBuf,
    time::{Duration, SystemTime},
};

use crate::{Error, Result};

/// What a launch of the exe is asking for.
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    Setup,
    Install,
    Uninstall,
    /// Started by COM to answer the right-click verb.
    Serve,
    Sweep(Request),
}

/// A sweep asked for on the command line.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub folders: Vec<PathBuf>,
    /// Only take items last modified at least this long ago.
    pub older_than: Option<Duration>,
    /// Show what would be moved without moving it.
    pub dry_run: bool,
}

impl Mode {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self> {
        let args: Vec<OsString> = args.into_iter().collect();
        let Some(first) = args.first() else {
            return Ok(Self::Setup);
        };
        Ok(match first.to_str() {
            Some("--install") => Self::Install,
            Some("--uninstall") => Self::Uninstall,
            Some(flag) if is_embedding(flag) => Self::Serve,
            _ => Self::Sweep(Request::parse(args)?),
        })
    }
}

impl Request {
    pub fn everything_in(folders: Vec<PathBuf>) -> Self {
        Self {
            folders,
            ..Self::default()
        }
    }

    /// Items must have been last modified before this moment to be swept.
    pub fn cutoff(&self) -> Option<SystemTime> {
        self.older_than
            .and_then(|age| SystemTime::now().checked_sub(age))
    }

    fn parse(args: Vec<OsString>) -> Result<Self> {
        let mut request = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--dry-run") => request.dry_run = true,
                Some("--older-than") => {
                    let age = args.next().unwrap_or_default();
                    request.older_than = Some(parse_age(&age).ok_or(Error::Age(age))?);
                }
                _ => request.folders.push(arg.into()),
            }
        }
        Ok(request)
    }
}

/// COM appends `-Embedding` when it starts the exe as a server.
fn is_embedding(flag: &str) -> bool {
    flag.strip_prefix(['-', '/'])
        .is_some_and(|rest| rest.eq_ignore_ascii_case("embedding"))
}

/// Reads ages like `12h`, `30d` and `2w`.
fn parse_age(text: &OsStr) -> Option<Duration> {
    let text = text.to_str()?;
    let hours = match text.chars().last()? {
        'h' => 1,
        'd' => 24,
        'w' => 24 * 7,
        _ => return None,
    };
    let count: u64 = text[..text.len() - 1].parse().ok()?;
    count.checked_mul(hours * 3600).map(Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3600;

    fn parse(args: &[&str]) -> Result<Mode> {
        Mode::parse(args.iter().map(OsString::from))
    }

    fn request(args: &[&str]) -> Request {
        match parse(args) {
            Ok(Mode::Sweep(request)) => request,
            other => panic!("expected a sweep, got {other:?}"),
        }
    }

    #[test]
    fn no_arguments_opens_setup() {
        assert_eq!(parse(&[]).unwrap(), Mode::Setup);
    }

    #[test]
    fn setup_flags() {
        assert_eq!(parse(&["--install"]).unwrap(), Mode::Install);
        assert_eq!(parse(&["--uninstall"]).unwrap(), Mode::Uninstall);
    }

    #[test]
    fn com_launch_serves_the_verb() {
        assert_eq!(parse(&["-Embedding"]).unwrap(), Mode::Serve);
        assert_eq!(parse(&["/Embedding"]).unwrap(), Mode::Serve);
    }

    #[test]
    fn anything_else_is_a_folder_to_sweep() {
        let request = request(&[r"C:\a", r"C:\b"]);

        assert_eq!(request.folders, [PathBuf::from(r"C:\a"), r"C:\b".into()]);
        assert_eq!(request.older_than, None);
        assert!(!request.dry_run);
    }

    #[test]
    fn options_can_sit_anywhere_among_the_folders() {
        let request = request(&[r"C:\a", "--older-than", "30d", "--dry-run", r"C:\b"]);

        assert_eq!(request.folders, [PathBuf::from(r"C:\a"), r"C:\b".into()]);
        assert_eq!(
            request.older_than,
            Some(Duration::from_secs(30 * 24 * HOUR))
        );
        assert!(request.dry_run);
    }

    #[test]
    fn ages_come_in_hours_days_and_weeks() {
        let age = |text: &str| parse_age(OsStr::new(text)).map(|age| age.as_secs());

        assert_eq!(age("12h"), Some(12 * HOUR));
        assert_eq!(age("30d"), Some(30 * 24 * HOUR));
        assert_eq!(age("2w"), Some(14 * 24 * HOUR));
        assert_eq!(age("0d"), Some(0));
    }

    #[test]
    fn a_bad_age_is_an_error_not_a_folder() {
        for age in ["", "d", "30", "30m", "-3d", "é"] {
            assert!(
                matches!(parse(&[r"C:\a", "--older-than", age]), Err(Error::Age(_))),
                "{age:?}"
            );
        }
        assert!(matches!(parse(&["--older-than"]), Err(Error::Age(_))));
    }
}

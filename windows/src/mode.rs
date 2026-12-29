use std::{
    ffi::{OsStr, OsString},
    path::PathBuf,
    time::{Duration, SystemTime},
};

use crate::{plan::Filter, verb::Verb, Error, Result};

const DUPLICATES: &str = "--duplicates";

/// What a launch of the exe is asking for.
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    Setup,
    Install,
    Uninstall,
    /// Started by COM to answer a right-click entry.
    Serve(Verb),
    Sweep(Request),
}

/// What a sweep should take, and what to do once Sweep knows what that is.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub paths: Vec<PathBuf>,
    /// Take the extra copies of identical files instead of everything.
    pub duplicates: bool,
    /// Only take items last modified at least this long ago.
    pub older_than: Option<Duration>,
    /// Leave this many of the most recently modified items in each folder.
    pub keep_newest: usize,
    pub then: Then,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Then {
    /// Move the items straight away.
    #[default]
    Move,
    /// Show the items and move them if the user agrees.
    Ask,
    /// Only show the items.
    Show,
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
            _ if args.iter().any(|arg| is_embedding(arg)) => {
                let duplicates = args.iter().any(|arg| arg.as_os_str() == DUPLICATES);
                Self::Serve(if duplicates {
                    Verb::Duplicates
                } else {
                    Verb::Contents
                })
            }
            _ => Self::Sweep(Request::parse(args)?),
        })
    }
}

impl Request {
    /// What choosing a right-click entry on `chosen` asks for. Duplicates
    /// are shown first, since nobody can tell at a glance which files match.
    pub fn from_menu(verb: Verb, chosen: Vec<PathBuf>) -> Self {
        let (duplicates, then) = match verb {
            Verb::Contents => (false, Then::Move),
            Verb::Duplicates => (true, Then::Ask),
        };
        Self {
            paths: chosen,
            duplicates,
            then,
            ..Self::default()
        }
    }

    pub fn filter(&self) -> Filter {
        let before = self
            .older_than
            .and_then(|age| SystemTime::now().checked_sub(age));
        Filter {
            before,
            keep_newest: self.keep_newest,
        }
    }

    fn parse(args: Vec<OsString>) -> Result<Self> {
        let mut request = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--dry-run") => request.then = Then::Show,
                Some(DUPLICATES) => request.duplicates = true,
                Some("--older-than") => {
                    let age = args.next().unwrap_or_default();
                    request.older_than = Some(parse_age(&age).ok_or(Error::Age(age))?);
                }
                Some("--keep-newest") => {
                    let count = args.next().unwrap_or_default();
                    request.keep_newest = parse_count(&count).ok_or(Error::Count(count))?;
                }
                _ => request.paths.push(arg.into()),
            }
        }
        if request.duplicates && (request.older_than.is_some() || request.keep_newest > 0) {
            return Err(Error::Mixed);
        }
        Ok(request)
    }
}

/// COM appends `-Embedding` when it starts the exe as a server.
fn is_embedding(arg: &OsStr) -> bool {
    arg.to_str()
        .and_then(|flag| flag.strip_prefix(['-', '/']))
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

fn parse_count(text: &OsStr) -> Option<usize> {
    text.to_str()?.parse().ok()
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
    fn com_launch_serves_the_entry_it_was_started_for() {
        let contents = Mode::Serve(Verb::Contents);
        let duplicates = Mode::Serve(Verb::Duplicates);

        assert_eq!(parse(&["-Embedding"]).unwrap(), contents);
        assert_eq!(parse(&["/Embedding"]).unwrap(), contents);
        assert_eq!(parse(&["--duplicates", "-Embedding"]).unwrap(), duplicates);
    }

    #[test]
    fn anything_else_is_a_folder_to_sweep() {
        let request = request(&[r"C:\a", r"C:\b"]);

        assert_eq!(request.paths, [PathBuf::from(r"C:\a"), r"C:\b".into()]);
        assert_eq!(
            request,
            Request::from_menu(Verb::Contents, request.paths.clone())
        );
    }

    #[test]
    fn options_can_sit_anywhere_among_the_folders() {
        let request = request(&[
            r"C:\a",
            "--older-than",
            "30d",
            "--dry-run",
            "--keep-newest",
            "5",
            r"C:\b",
        ]);

        assert_eq!(request.paths, [PathBuf::from(r"C:\a"), r"C:\b".into()]);
        assert_eq!(
            request.older_than,
            Some(Duration::from_secs(30 * 24 * HOUR))
        );
        assert_eq!(request.keep_newest, 5);
        assert_eq!(request.then, Then::Show);
    }

    #[test]
    fn duplicates_move_straight_away_from_a_terminal_and_ask_from_the_menu() {
        let typed = request(&["--duplicates", r"C:\a", r"C:\b.txt"]);
        let chosen = Request::from_menu(Verb::Duplicates, typed.paths.clone());

        assert!(typed.duplicates && chosen.duplicates);
        assert_eq!(typed.then, Then::Move);
        assert_eq!(chosen.then, Then::Ask);
    }

    #[test]
    fn duplicates_take_no_other_filter() {
        for filter in [["--older-than", "7d"], ["--keep-newest", "2"]] {
            let outcome = parse(&["--duplicates", filter[0], filter[1], r"C:\a"]);

            assert!(matches!(outcome, Err(Error::Mixed)), "{filter:?}");
        }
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

    #[test]
    fn a_bad_count_is_an_error_not_a_folder() {
        for count in ["", "few", "-1", "2.5"] {
            assert!(
                matches!(
                    parse(&[r"C:\a", "--keep-newest", count]),
                    Err(Error::Count(_))
                ),
                "{count:?}"
            );
        }
        assert!(matches!(parse(&["--keep-newest"]), Err(Error::Count(_))));
    }
}

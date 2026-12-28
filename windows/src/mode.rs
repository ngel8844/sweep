use std::{ffi::OsString, path::PathBuf};

/// What a launch of the exe is asking for.
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    Setup,
    Install,
    Uninstall,
    /// Started by COM to answer the right-click verb.
    Serve,
    Sweep(Vec<PathBuf>),
}

impl Mode {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Self {
        let args: Vec<OsString> = args.into_iter().collect();
        let Some(first) = args.first() else {
            return Self::Setup;
        };
        match first.to_str() {
            Some("--install") => Self::Install,
            Some("--uninstall") => Self::Uninstall,
            Some(flag) if is_embedding(flag) => Self::Serve,
            _ => Self::Sweep(args.into_iter().map(PathBuf::from).collect()),
        }
    }
}

/// COM appends `-Embedding` when it starts the exe as a server.
fn is_embedding(flag: &str) -> bool {
    flag.strip_prefix(['-', '/'])
        .is_some_and(|rest| rest.eq_ignore_ascii_case("embedding"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Mode {
        Mode::parse(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_opens_setup() {
        assert_eq!(parse(&[]), Mode::Setup);
    }

    #[test]
    fn setup_flags() {
        assert_eq!(parse(&["--install"]), Mode::Install);
        assert_eq!(parse(&["--uninstall"]), Mode::Uninstall);
    }

    #[test]
    fn com_launch_serves_the_verb() {
        assert_eq!(parse(&["-Embedding"]), Mode::Serve);
        assert_eq!(parse(&["/Embedding"]), Mode::Serve);
    }

    #[test]
    fn anything_else_is_a_folder_to_sweep() {
        assert_eq!(
            parse(&[r"C:\a", r"C:\b"]),
            Mode::Sweep(vec![r"C:\a".into(), r"C:\b".into()])
        );
    }
}

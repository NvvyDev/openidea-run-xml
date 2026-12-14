use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    UnknownMacro(String),
    Unsupported(String),
    OutsideProject(String),
    NothingToRun,
    HostLimit(&'static str),
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownMacro(name) => write!(f, "${name}$ has no value here"),
            Self::Unsupported(what) => write!(f, "{what} is not supported"),
            Self::OutsideProject(path) => write!(f, "{path} is outside the project"),
            Self::NothingToRun => write!(f, "nothing to run"),
            Self::HostLimit(limit) => write!(f, "beyond what OpenIDEA accepts: {limit}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_path_outside_the_project_without_calling_it_a_working_directory() {
        let reason = SkipReason::OutsideProject("/etc/compose.yml".into());

        assert_eq!(reason.to_string(), "/etc/compose.yml is outside the project");
    }

    #[test]
    fn says_nothing_to_run_without_naming_a_script() {
        assert_eq!(SkipReason::NothingToRun.to_string(), "nothing to run");
    }
}

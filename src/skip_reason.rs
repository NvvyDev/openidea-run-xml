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
            Self::OutsideProject(path) => write!(f, "working directory {path} is outside the project"),
            Self::NothingToRun => write!(f, "no script to run"),
            Self::HostLimit(limit) => write!(f, "beyond what OpenIDEA accepts: {limit}"),
        }
    }
}

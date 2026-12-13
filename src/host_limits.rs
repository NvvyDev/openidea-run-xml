use crate::mapping::Launch;
use crate::skip_reason::SkipReason;
use std::collections::HashSet;

pub const NAME: &str = "a name has 1-128 characters and no control characters";
pub const ARGUMENT_COUNT: &str = "at most 256 arguments";
pub const ARGUMENT_LENGTH: &str = "an argument has at most 4096 bytes";
pub const ENV_COUNT: &str = "at most 64 environment variables";
pub const ENV_NAME: &str = "an environment variable name has 1-256 bytes and no '='";
pub const ENV_VALUE: &str = "an environment variable value has at most 4096 bytes";
pub const DUPLICATE_ENV: &str = "each environment variable is set once";

const MAX_NAME_UTF16: usize = 128;
const MAX_ARGUMENTS: usize = 256;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_VARIABLES: usize = 64;
const MAX_VARIABLE_NAME_BYTES: usize = 256;

pub fn check(name: &str, launch: &Launch) -> Result<(), SkipReason> {
    let broken = name_limit(name).or_else(|| argument_limit(&launch.args)).or_else(|| env_limit(&launch.env));
    broken.map_or(Ok(()), |limit| Err(SkipReason::HostLimit(limit)))
}

fn name_limit(name: &str) -> Option<&'static str> {
    let fits = !name.is_empty() && name.encode_utf16().count() <= MAX_NAME_UTF16;
    (!fits || name.chars().any(char::is_control)).then_some(NAME)
}

fn argument_limit(args: &[String]) -> Option<&'static str> {
    if args.len() > MAX_ARGUMENTS {
        return Some(ARGUMENT_COUNT);
    }
    args.iter().any(|arg| arg.len() > MAX_TEXT_BYTES).then_some(ARGUMENT_LENGTH)
}

fn env_limit(env: &[(String, String)]) -> Option<&'static str> {
    if env.len() > MAX_VARIABLES {
        return Some(ENV_COUNT);
    }
    env.iter().find_map(|(name, value)| variable_limit(name, value)).or_else(|| duplicate_limit(env))
}

fn variable_limit(name: &str, value: &str) -> Option<&'static str> {
    if name.is_empty() || name.len() > MAX_VARIABLE_NAME_BYTES || name.contains('=') {
        return Some(ENV_NAME);
    }
    (value.len() > MAX_TEXT_BYTES).then_some(ENV_VALUE)
}

fn duplicate_limit(env: &[(String, String)]) -> Option<&'static str> {
    let mut seen = HashSet::new();
    (!env.iter().all(|(name, _)| seen.insert(name))).then_some(DUPLICATE_ENV)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::Program;
    use openidea_plugin::OutputMode;

    fn launch_with(args: Vec<String>, env: Vec<(String, String)>) -> Launch {
        Launch { program: Program::Sh, args, cwd: None, env, output_mode: OutputMode::Pipes }
    }

    fn variable(name: &str, value: &str) -> Vec<(String, String)> {
        vec![(name.to_owned(), value.to_owned())]
    }

    fn broken(launch: &Launch) -> Result<(), SkipReason> {
        check("Unit Tests", launch)
    }

    #[test]
    fn accepts_a_launch_within_every_limit() {
        let launch = launch_with(vec!["x".repeat(4096); 256], variable("SAMPLE", &"v".repeat(4096)));

        assert_eq!(broken(&launch), Ok(()));
    }

    #[test]
    fn skips_more_than_256_arguments() {
        let launch = launch_with(vec!["x".into(); 257], Vec::new());

        assert_eq!(broken(&launch), Err(SkipReason::HostLimit(ARGUMENT_COUNT)));
    }

    #[test]
    fn skips_an_argument_longer_than_4096_bytes() {
        let launch = launch_with(vec!["ä".repeat(2049)], Vec::new());

        assert_eq!(broken(&launch), Err(SkipReason::HostLimit(ARGUMENT_LENGTH)));
    }

    #[test]
    fn skips_more_than_64_environment_variables() {
        let env = (0..65).map(|n| (format!("SAMPLE_{n}"), String::new())).collect();

        assert_eq!(broken(&launch_with(Vec::new(), env)), Err(SkipReason::HostLimit(ENV_COUNT)));
    }

    #[test]
    fn skips_an_empty_environment_variable_name() {
        let launch = launch_with(Vec::new(), variable("", "v"));

        assert_eq!(broken(&launch), Err(SkipReason::HostLimit(ENV_NAME)));
    }

    #[test]
    fn skips_an_environment_variable_name_with_an_equals_sign() {
        let launch = launch_with(Vec::new(), variable("A=B", "v"));

        assert_eq!(broken(&launch), Err(SkipReason::HostLimit(ENV_NAME)));
    }

    #[test]
    fn skips_an_environment_variable_name_longer_than_256_bytes() {
        let launch = launch_with(Vec::new(), variable(&"N".repeat(257), "v"));

        assert_eq!(broken(&launch), Err(SkipReason::HostLimit(ENV_NAME)));
    }

    #[test]
    fn skips_an_environment_variable_value_longer_than_4096_bytes() {
        let launch = launch_with(Vec::new(), variable("SAMPLE", &"v".repeat(4097)));

        assert_eq!(broken(&launch), Err(SkipReason::HostLimit(ENV_VALUE)));
    }

    #[test]
    fn skips_an_environment_variable_set_twice() {
        let env = [variable("SAMPLE", "a"), variable("SAMPLE", "b")].concat();

        assert_eq!(broken(&launch_with(Vec::new(), env)), Err(SkipReason::HostLimit(DUPLICATE_ENV)));
    }
}

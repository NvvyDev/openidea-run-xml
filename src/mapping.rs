use crate::macros::expand_path;
use crate::model::{Configuration, Kind};
use crate::params::split;
use crate::skip_reason::SkipReason;
use crate::{gradle, host_limits, shell};
use openidea_plugin::OutputMode;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub program: Program,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
    pub output_mode: OutputMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Sh,
    Bash,
}

impl Program {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sh => "sh",
            Self::Bash => "bash",
        }
    }
}

pub fn launch(configuration: &Configuration, project_root: &str) -> Result<Launch, SkipReason> {
    let launch = by_kind(configuration, project_root)?;
    host_limits::check(&configuration.name, &launch)?;
    Ok(launch)
}

fn by_kind(configuration: &Configuration, project_root: &str) -> Result<Launch, SkipReason> {
    match &configuration.kind {
        Kind::Gradle => gradle::launch(configuration, project_root),
        Kind::Shell => shell::launch(configuration, project_root),
        Kind::Other(kind) => Err(SkipReason::Unsupported(format!("type {kind}"))),
    }
}

pub fn working_directory(
    configuration: &Configuration,
    option: &str,
    project_root: &str,
) -> Result<Option<String>, SkipReason> {
    let Some(directory) = configuration.option(option) else { return Ok(None) };
    inside_project(&expand_path(directory, project_root)?, project_root)
}

pub fn words(configuration: &Configuration, option: &str, project_root: &str) -> Result<Vec<String>, SkipReason> {
    Ok(split(&expanded(configuration, option, project_root)?))
}

pub fn expanded(configuration: &Configuration, option: &str, project_root: &str) -> Result<String, SkipReason> {
    expand_path(configuration.option(option).unwrap_or_default(), project_root)
}

fn inside_project(path: &str, project_root: &str) -> Result<Option<String>, SkipReason> {
    let outside = || SkipReason::OutsideProject(path.to_owned());
    let relative = path.strip_prefix(project_root).ok_or_else(outside)?;
    if !(relative.is_empty() || relative.starts_with('/')) || relative.split('/').any(|part| part == "..") {
        return Err(outside());
    }
    let relative = relative.trim_matches('/');
    Ok((!relative.is_empty()).then(|| relative.to_owned()))
}

#[cfg(test)]
pub mod fixtures {
    use crate::model::Configuration;
    use crate::run_xml::parse;

    pub const PROJECT_ROOT: &str = "/work/demo";

    pub fn configuration(xml: &str) -> Configuration {
        parse(xml).unwrap().remove(0)
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{PROJECT_ROOT, configuration};
    use super::*;

    #[test]
    fn skips_an_unsupported_type_and_names_it() {
        let spring = configuration(include_str!("../tests/fixtures/spring-boot.run.xml"));

        let skipped = launch(&spring, PROJECT_ROOT);

        assert_eq!(skipped, Err(SkipReason::Unsupported("type SpringBootApplicationConfigurationType".into())));
    }

    #[test]
    fn skips_a_configuration_without_a_name() {
        let template = configuration(include_str!("../tests/fixtures/idea-template.xml"));

        assert_eq!(launch(&template, PROJECT_ROOT), Err(SkipReason::HostLimit(host_limits::NAME)));
    }

    #[test]
    fn skips_a_name_longer_than_the_ide_shows() {
        let mut long = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        long.name = "x".repeat(129);

        assert_eq!(launch(&long, PROJECT_ROOT), Err(SkipReason::HostLimit(host_limits::NAME)));
    }

    #[test]
    fn skips_a_name_with_a_tab() {
        let xml = include_str!("../tests/fixtures/gradle-tasks.run.xml").replace("Unit Tests", "Unit&#9;Tests");

        assert_eq!(launch(&configuration(&xml), PROJECT_ROOT), Err(SkipReason::HostLimit(host_limits::NAME)));
    }

    #[test]
    fn runs_in_the_project_root_when_the_working_directory_ends_with_a_slash() {
        let mut gradle = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        gradle.options.insert("externalProjectPath".into(), "$PROJECT_DIR$/".into());

        assert_eq!(working_directory(&gradle, "externalProjectPath", PROJECT_ROOT), Ok(None));
    }

    #[test]
    fn skips_a_working_directory_that_climbs_out_with_dot_dot() {
        let cwd = inside_project("/work/demo/app/../../other", PROJECT_ROOT);

        assert_eq!(cwd, Err(SkipReason::OutsideProject("/work/demo/app/../../other".into())));
    }

    #[test]
    fn runs_in_the_project_root_when_the_working_directory_is_the_root() {
        let gradle = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));

        let cwd = working_directory(&gradle, "externalProjectPath", PROJECT_ROOT);

        assert_eq!(cwd, Ok(None));
    }

    #[test]
    fn gives_a_subdirectory_relative_to_the_project_root() {
        let gradle = configuration(include_str!("../tests/fixtures/gradle-subproject.run.xml"));

        let cwd = working_directory(&gradle, "externalProjectPath", PROJECT_ROOT);

        assert_eq!(cwd, Ok(Some("app".into())));
    }

    #[test]
    fn skips_a_working_directory_that_only_shares_the_root_prefix() {
        let cwd = inside_project("/work/demo-old/app", PROJECT_ROOT);

        assert_eq!(cwd, Err(SkipReason::OutsideProject("/work/demo-old/app".into())));
    }
}

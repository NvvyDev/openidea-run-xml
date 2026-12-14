use crate::mapping::{self, Launch};
use crate::model::Configuration;
use crate::run_xml;
use openidea_plugin::{
    LogLevel, PluginExecutionConfiguration, PluginLaunchConfiguration, PluginRunConfiguration, Project, host,
};
use std::collections::HashSet;

const SOURCES: [&str; 2] = [".run/*.run.xml", ".idea/runConfigurations/*.xml"];
const MAX_FILES_PER_SOURCE: u32 = 1000;
const MAX_ID_SLUG: usize = 55;
const MAX_CONFIGURATIONS: usize = 1000;

pub fn configurations(project_root: &str) -> Vec<PluginExecutionConfiguration> {
    let Some(project) = host::project_of(project_root) else { return Vec::new() };
    let mut names = HashSet::new();
    let files = SOURCES.iter().flat_map(|source| files_of(&project, source));
    let offered = files.flat_map(|file| offered_in(&project, &file, project_root));
    offered.filter(|offer| names.insert(offer.launch.config.name.clone())).take(MAX_CONFIGURATIONS).collect()
}

fn files_of(project: &Project, source: &str) -> Vec<String> {
    project.find_files(source, MAX_FILES_PER_SOURCE).unwrap_or_else(|error| {
        host::log(LogLevel::Warn, &format!("cannot list {source}: {error}"));
        Vec::new()
    })
}

fn offered_in(project: &Project, file: &str, project_root: &str) -> Vec<PluginExecutionConfiguration> {
    match read_configurations(project, file) {
        Ok(configurations) => configurations.iter().filter_map(|c| offer(c, project, file, project_root)).collect(),
        Err(reason) => skipped(file, &reason),
    }
}

fn read_configurations(project: &Project, file: &str) -> Result<Vec<Configuration>, String> {
    let xml = project.read_file(file).map_err(|error| error.to_string())?;
    run_xml::parse(&xml).map_err(|error| error.to_string())
}

fn offer(
    configuration: &Configuration,
    project: &Project,
    file: &str,
    project_root: &str,
) -> Option<PluginExecutionConfiguration> {
    match mapping::launch(configuration, project, project_root) {
        Ok(launch) => Some(execution_configuration(id(file, &configuration.name), &configuration.name, launch)),
        Err(reason) => skipped(&format!("{file} ({})", configuration.name), &reason.to_string()),
    }
}

fn skipped<T: Default>(source: &str, reason: &str) -> T {
    host::log(LogLevel::Info, &format!("skipped {source}: {reason}"));
    T::default()
}

fn execution_configuration(id: String, name: &str, launch: Launch) -> PluginExecutionConfiguration {
    let Launch { program, args, cwd, env, output_mode } = launch;
    let program = program.name().to_owned();
    let config = PluginRunConfiguration { id, name: name.to_owned(), program, args, cwd, ..Default::default() };
    let launch = PluginLaunchConfiguration { config, env, debugger: None };
    PluginExecutionConfiguration { launch, output_mode }
}

fn id(file: &str, name: &str) -> String {
    let slug: String = name.chars().map(slug_char).take(MAX_ID_SLUG).collect();
    format!("{:08x}-{slug}", fingerprint(&format!("{file}\0{name}")))
}

fn slug_char(c: char) -> char {
    if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }
}

fn fingerprint(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    const ROOT: &str = "/work/demo";
    const UNIT_TESTS: &str = include_str!("../tests/fixtures/gradle-tasks.run.xml");
    const RUN_SETUP: &str = include_str!("../tests/fixtures/shell-file.run.xml");

    fn project_with(files: &[(&str, &str)]) -> MockHost {
        let host = MockHost::install().with_capabilities(&["project.read"]);
        host.set_project_root(Some(ROOT));
        files.iter().for_each(|(path, xml)| host.add_file(path, xml));
        host
    }

    fn names() -> Vec<String> {
        configurations(ROOT).into_iter().map(|c| c.launch.config.name).collect()
    }

    fn ids() -> Vec<String> {
        configurations(ROOT).into_iter().map(|c| c.launch.config.id).collect()
    }

    #[test]
    fn offers_the_configurations_of_the_run_folder() {
        let _host = project_with(&[(".run/Unit Tests.run.xml", UNIT_TESTS), (".run/Run Setup.run.xml", RUN_SETUP)]);

        assert_eq!(names(), ["Run Setup", "Unit Tests"]);
    }

    #[test]
    fn offers_the_configurations_of_the_idea_folder() {
        let _host = project_with(&[(".idea/runConfigurations/Unit_Tests.xml", UNIT_TESTS)]);

        assert_eq!(names(), ["Unit Tests"]);
    }

    #[test]
    fn prefers_the_run_folder_when_both_folders_hold_the_same_name() {
        let gradle_named_run_setup = UNIT_TESTS.replace("Unit Tests", "Run Setup");
        let _host =
            project_with(&[(".idea/runConfigurations/a.xml", &gradle_named_run_setup), (".run/b.run.xml", RUN_SETUP)]);

        let programs: Vec<String> = configurations(ROOT).into_iter().map(|c| c.launch.config.program).collect();

        assert_eq!(programs, ["bash"]);
    }

    #[test]
    fn hands_the_mapped_launch_to_the_host() {
        let _host = project_with(&[(".run/Unit Tests.run.xml", UNIT_TESTS)]);

        let config = configurations(ROOT).remove(0).launch.config;

        assert_eq!((config.program.as_str(), config.args[0].as_str()), ("sh", "./gradlew"));
    }

    #[test]
    fn hands_a_docker_compose_launch_to_the_host_as_docker() {
        let _host = project_with(&[(".run/Compose.run.xml", include_str!("../tests/fixtures/docker-compose.run.xml"))]);

        let config = configurations(ROOT).remove(0).launch.config;

        assert_eq!((config.program.as_str(), config.args[0].as_str()), ("docker", "compose"));
    }

    fn is_accepted_id(id: &str) -> bool {
        let first_ok = id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit());
        let rest_ok = id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c));
        first_ok && rest_ok && id.len() <= 64
    }

    fn unit_tests_named(name: &str) -> String {
        UNIT_TESTS.replace("Unit Tests", name)
    }

    #[test]
    fn gives_a_long_non_ascii_name_an_id_the_host_accepts() {
        let _host = project_with(&[(".run/long.run.xml", &unit_tests_named(&"ä".repeat(120)))]);

        let id = ids().remove(0);

        assert!(is_accepted_id(&id), "{id}");
    }

    #[test]
    fn gives_the_same_id_on_every_listing() {
        let _host = project_with(&[(".run/Unit Tests.run.xml", UNIT_TESTS)]);

        assert_eq!(ids(), ids());
    }

    #[test]
    fn gives_names_with_the_same_slug_different_ids() {
        let underscored = RUN_SETUP.replace("Run Setup", "Run_Setup");
        let _host = project_with(&[(".run/a.run.xml", RUN_SETUP), (".run/b.run.xml", &underscored)]);

        let ids = ids();

        assert_ne!(ids[0], ids[1]);
    }

    #[test]
    fn offers_at_most_1000_configurations() {
        let files: Vec<(String, String)> =
            (0..1001).map(|n| (numbered_path(n), unit_tests_named(&format!("Unit {n}")))).collect();
        let _host = project_with(&files.iter().map(|(path, xml)| (path.as_str(), xml.as_str())).collect::<Vec<_>>());

        assert_eq!(configurations(ROOT).len(), 1000);
    }

    fn numbered_path(n: usize) -> String {
        if n < 600 { format!(".run/{n}.run.xml") } else { format!(".idea/runConfigurations/{n}.xml") }
    }

    #[test]
    fn logs_a_skipped_configuration_with_its_reason() {
        let host = project_with(&[(".run/Run App.run.xml", include_str!("../tests/fixtures/spring-boot.run.xml"))]);

        configurations(ROOT);

        assert!(host.logs().iter().any(|(_, line)| line.contains("Run App") && line.contains("not supported")));
    }

    #[test]
    fn offers_the_other_files_when_one_is_not_valid_xml() {
        let invalid = include_str!("../tests/fixtures/invalid.run.xml");
        let _host = project_with(&[(".run/Broken.run.xml", invalid), (".run/Unit Tests.run.xml", UNIT_TESTS)]);

        assert_eq!(names(), ["Unit Tests"]);
    }

    #[test]
    fn offers_nothing_for_a_root_that_is_no_open_project() {
        let _host = project_with(&[(".run/Unit Tests.run.xml", UNIT_TESTS)]);

        assert!(configurations("/work/unknown").is_empty());
    }
}

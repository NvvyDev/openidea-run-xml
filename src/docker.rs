use crate::mapping::{Launch, Program, project_file};
use crate::model::Configuration;
use crate::skip_reason::SkipReason;
use openidea_plugin::OutputMode;
use std::collections::HashSet;

const COMPOSE_DEPLOYMENT: &str = "docker-compose.yml";

pub fn launch(
    configuration: &Configuration,
    deployment: Option<&str>,
    project_root: &str,
) -> Result<Launch, SkipReason> {
    match deployment {
        Some(COMPOSE_DEPLOYMENT) => compose(configuration, project_root),
        Some(other) => Err(SkipReason::Unsupported(format!("docker deployment {other}"))),
        None => Err(SkipReason::Unsupported("docker configuration without a deployment".to_owned())),
    }
}

fn compose(configuration: &Configuration, project_root: &str) -> Result<Launch, SkipReason> {
    let source = configuration.option("sourceFilePath").ok_or(SkipReason::NothingToRun)?;
    let compose_file = vec!["-f".to_owned(), project_file(source, project_root)?];
    let env_files = env_file_args(configuration, project_root)?;
    let args = [vec!["compose".to_owned()], env_files, compose_file, up_args(configuration)?].concat();
    Ok(Launch { program: Program::Docker, args, cwd: None, env: Vec::new(), output_mode: OutputMode::Pipes })
}

fn env_file_args(configuration: &Configuration, project_root: &str) -> Result<Vec<String>, SkipReason> {
    let listed = configuration.list("envFilePaths").iter().map(String::as_str).filter(|file| !file.trim().is_empty());
    let configured = listed.chain(configuration.option("envFilePath"));
    let files = configured.map(|file| project_file(file, project_root)).collect::<Result<Vec<_>, _>>()?;
    let mut seen = HashSet::new();
    let unique = files.into_iter().filter(|file| seen.insert(file.clone()));
    Ok(unique.flat_map(|file| ["--env-file".to_owned(), file]).collect())
}

fn up_args(configuration: &Configuration) -> Result<Vec<String>, SkipReason> {
    let remove_orphans = configuration.option("upRemoveOrphans") == Some("true");
    let up = ["up", "-d"].into_iter().chain(remove_orphans.then_some("--remove-orphans")).map(str::to_owned);
    Ok(up.chain(services(configuration)?).collect())
}

fn services(configuration: &Configuration) -> Result<Vec<String>, SkipReason> {
    let services: Vec<String> =
        configuration.list("services").iter().filter(|service| !service.trim().is_empty()).cloned().collect();
    if let Some(flag) = services.iter().find(|service| service.starts_with('-')) {
        return Err(SkipReason::Unsupported(format!("service name {flag}")));
    }
    Ok(services)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::fixtures::{PROJECT_ROOT, configuration};

    fn docker_compose() -> Configuration {
        configuration(include_str!("../tests/fixtures/docker-compose.run.xml"))
    }

    fn compose_args(configuration: &Configuration) -> Result<Vec<String>, SkipReason> {
        launch(configuration, Some(COMPOSE_DEPLOYMENT), PROJECT_ROOT).map(|launch| launch.args)
    }

    fn with_option(name: &str, value: &str) -> Configuration {
        let mut changed = docker_compose();
        changed.options.insert(name.into(), value.into());
        changed
    }

    #[test]
    fn runs_docker_compose_up_detached_with_the_configured_files() {
        let args = compose_args(&docker_compose()).unwrap();

        assert_eq!(
            args,
            ["compose", "--env-file", "dev/local.env", "-f", "docker-compose.yml", "up", "-d", "--remove-orphans"]
        );
    }

    #[test]
    fn runs_docker_in_the_project_root_without_environment_through_pipes() {
        let launch = launch(&docker_compose(), Some(COMPOSE_DEPLOYMENT), PROJECT_ROOT).unwrap();

        assert_eq!(
            (launch.program, launch.cwd, launch.env, launch.output_mode),
            (Program::Docker, None, Vec::new(), OutputMode::Pipes)
        );
    }

    #[test]
    fn keeps_orphan_containers_unless_asked_to_remove_them() {
        let args = compose_args(&with_option("upRemoveOrphans", "false")).unwrap();

        assert_eq!(args, ["compose", "--env-file", "dev/local.env", "-f", "docker-compose.yml", "up", "-d"]);
    }

    #[test]
    fn passes_no_env_file_when_none_is_configured() {
        let mut without_env_files = docker_compose();
        without_env_files.options.remove("envFilePath");
        without_env_files.lists.remove("envFilePaths");

        assert_eq!(compose_args(&without_env_files).unwrap()[..3], ["compose", "-f", "docker-compose.yml"]);
    }

    #[test]
    fn passes_each_env_file_once_in_the_order_configured() {
        let mut several = with_option("envFilePath", "dev/extra.env");
        several.lists.insert(
            "envFilePaths".into(),
            vec!["$PROJECT_DIR$/dev/local.env".into(), "dev/extra.env".into(), "dev/local.env".into()],
        );

        let args = compose_args(&several).unwrap();

        assert_eq!(args[..5], ["compose", "--env-file", "dev/local.env", "--env-file", "dev/extra.env"]);
    }

    #[test]
    fn reads_the_single_env_file_when_the_list_is_empty() {
        let mut single = with_option("envFilePath", "$PROJECT_DIR$/dev/other.env");
        single.lists.remove("envFilePaths");

        assert_eq!(compose_args(&single).unwrap()[..3], ["compose", "--env-file", "dev/other.env"]);
    }

    #[test]
    fn gives_a_compose_file_with_the_project_macro_relative_to_the_project_root() {
        let args = compose_args(&with_option("sourceFilePath", "$PROJECT_DIR$/dev/compose.yml")).unwrap();

        assert_eq!(args[3..5], ["-f", "dev/compose.yml"]);
    }

    #[test]
    fn skips_a_compose_file_outside_the_project() {
        let skipped = compose_args(&with_option("sourceFilePath", "/etc/compose.yml"));

        assert_eq!(skipped, Err(SkipReason::OutsideProject("/etc/compose.yml".into())));
    }

    #[test]
    fn skips_a_relative_compose_file_that_climbs_out_of_the_project() {
        let skipped = compose_args(&with_option("sourceFilePath", "../compose.yml"));

        assert_eq!(skipped, Err(SkipReason::OutsideProject("/work/demo/../compose.yml".into())));
    }

    #[test]
    fn skips_a_compose_file_that_is_the_project_root() {
        let skipped = compose_args(&with_option("sourceFilePath", "$PROJECT_DIR$"));

        assert_eq!(skipped, Err(SkipReason::NothingToRun));
    }

    #[test]
    fn skips_an_env_file_outside_the_project() {
        let mut outside = docker_compose();
        outside.lists.insert("envFilePaths".into(), vec!["/home/someone/secrets.env".into()]);

        assert_eq!(compose_args(&outside), Err(SkipReason::OutsideProject("/home/someone/secrets.env".into())));
    }

    #[test]
    fn skips_an_env_file_with_an_unknown_macro() {
        let skipped = compose_args(&with_option("envFilePath", "$USER_HOME$/local.env"));

        assert_eq!(skipped, Err(SkipReason::UnknownMacro("USER_HOME".into())));
    }

    #[test]
    fn skips_a_docker_compose_configuration_without_a_compose_file() {
        let mut without_source = docker_compose();
        without_source.options.remove("sourceFilePath");

        assert_eq!(compose_args(&without_source), Err(SkipReason::NothingToRun));
    }

    #[test]
    fn skips_another_docker_deployment_and_names_it() {
        let skipped = launch(&docker_compose(), Some("dockerfile"), PROJECT_ROOT);

        assert_eq!(skipped, Err(SkipReason::Unsupported("docker deployment dockerfile".into())));
    }

    #[test]
    fn skips_a_docker_configuration_without_a_deployment() {
        let skipped = launch(&docker_compose(), None, PROJECT_ROOT);

        assert_eq!(skipped, Err(SkipReason::Unsupported("docker configuration without a deployment".into())));
    }

    #[test]
    fn starts_only_the_configured_services_in_order() {
        let services = r#"<option name="services"><list><option value="postgres-portal" /><option value="mailpit" /></list></option>"#;
        let xml = include_str!("../tests/fixtures/docker-compose.run.xml")
            .replace("<settings>", &format!("<settings>{services}"));

        let args = compose_args(&configuration(&xml)).unwrap();

        assert_eq!(args[5..], ["up", "-d", "--remove-orphans", "postgres-portal", "mailpit"]);
    }

    #[test]
    fn skips_a_service_name_that_would_read_as_a_flag() {
        let mut flag = docker_compose();
        flag.lists.insert("services".into(), vec!["postgres-portal".into(), "--build".into()]);

        assert_eq!(compose_args(&flag), Err(SkipReason::Unsupported("service name --build".into())));
    }

    #[test]
    fn ignores_a_blank_env_file_entry() {
        let mut blank = docker_compose();
        blank.lists.insert("envFilePaths".into(), vec![" ".into(), "dev/local.env".into()]);

        assert_eq!(compose_args(&blank).unwrap()[..4], ["compose", "--env-file", "dev/local.env", "-f"]);
    }

    #[test]
    fn ignores_a_blank_service_entry() {
        let mut blank = docker_compose();
        blank.lists.insert("services".into(), vec!["".into(), " ".into(), "mailpit".into()]);

        assert_eq!(compose_args(&blank).unwrap()[5..], ["up", "-d", "--remove-orphans", "mailpit"]);
    }

    #[test]
    fn skips_more_env_files_than_arguments_openidea_accepts() {
        let mut many = docker_compose();
        many.lists.insert("envFilePaths".into(), (0..126).map(|n| format!("dev/{n}.env")).collect());

        let skipped = crate::mapping::fixtures::launched(&many);

        assert_eq!(skipped, Err(SkipReason::HostLimit(crate::host_limits::ARGUMENT_COUNT)));
    }
}

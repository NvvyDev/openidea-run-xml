use crate::macros::expand_path;
use crate::mapping::{Launch, Program, expanded, working_directory};
use crate::model::Configuration;
use crate::params::split_allowing_single_quotes;
use crate::skip_reason::SkipReason;
use openidea_plugin::OutputMode;

const WRAPPER: &str = "./gradlew";

pub fn launch(configuration: &Configuration, project_root: &str) -> Result<Launch, SkipReason> {
    Ok(Launch {
        program: Program::Sh,
        args: arguments(configuration, project_root)?,
        cwd: working_directory(configuration, "externalProjectPath", project_root)?,
        env: environment(configuration, project_root)?,
        output_mode: OutputMode::Pipes,
    })
}

fn arguments(configuration: &Configuration, project_root: &str) -> Result<Vec<String>, SkipReason> {
    let parameters = split_allowing_single_quotes(&expanded(configuration, "scriptParameters", project_root)?);
    Ok([WRAPPER.to_owned()].into_iter().chain(task_words(configuration)).chain(parameters).collect())
}

fn task_words(configuration: &Configuration) -> impl Iterator<Item = String> + '_ {
    configuration.tasks.iter().flat_map(|task| split_allowing_single_quotes(task))
}

fn environment(configuration: &Configuration, project_root: &str) -> Result<Vec<(String, String)>, SkipReason> {
    let vm_options = configuration.option("vmOptions").map(|options| expand_path(options, project_root)).transpose()?;
    let gradle_opts = vm_options.map(|options| ("GRADLE_OPTS".to_owned(), options));
    Ok(configuration.env.iter().cloned().chain(gradle_opts).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_limits;
    use crate::mapping::fixtures::{PROJECT_ROOT, configuration};
    use openidea_plugin::OutputMode;

    fn unit_tests() -> Launch {
        launch(&configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml")), PROJECT_ROOT).unwrap()
    }

    #[test]
    fn runs_the_wrapper_through_sh() {
        let launch = unit_tests();

        assert_eq!((launch.program, launch.args[0].as_str()), (Program::Sh, "./gradlew"));
    }

    #[test]
    fn passes_the_task_names_before_the_script_parameters() {
        let launch = unit_tests();

        assert_eq!(launch.args[1..], ["test", "check", "--continue", "-Psuite=smoke tests"]);
    }

    fn tests_filter() -> Launch {
        launch(&configuration(include_str!("../tests/fixtures/gradle-tests-filter.run.xml")), PROJECT_ROOT).unwrap()
    }

    #[test]
    fn removes_the_quotes_around_a_task_name_entry() {
        let launch = tests_filter();

        assert_eq!(launch.args[1..4], [":unitTest", "--tests", "com.example.unit.*"]);
    }

    #[test]
    fn keeps_a_quoted_task_name_entry_with_a_space_as_one_argument() {
        let launch = tests_filter();

        assert_eq!(launch.args[4..6], ["--tests", "com.example.Sample test case"]);
    }

    #[test]
    fn removes_single_quotes_around_a_task_name_entry() {
        let launch = tests_filter();

        assert_eq!(launch.args[6..], ["--tests", "com.example.single.*"]);
    }

    #[test]
    fn removes_single_quotes_in_the_script_parameters() {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.options.insert("scriptParameters".into(), "-Pname='a b'".into());

        assert_eq!(launch(&unit_tests, PROJECT_ROOT).unwrap().args.last().map(String::as_str), Some("-Pname=a b"));
    }

    #[test]
    fn hands_the_vm_options_to_gradle_as_gradle_opts() {
        let launch = unit_tests();

        assert!(launch.env.contains(&("GRADLE_OPTS".into(), "-Xmx2g".into())));
    }

    #[test]
    fn keeps_the_configured_environment() {
        let launch = unit_tests();

        assert!(launch.env.contains(&("SAMPLE_MODE".into(), "fast".into())));
    }

    #[test]
    fn sets_no_gradle_opts_without_vm_options() {
        let subproject = configuration(include_str!("../tests/fixtures/gradle-subproject.run.xml"));

        let launch = launch(&subproject, PROJECT_ROOT).unwrap();

        assert!(launch.env.is_empty());
    }

    #[test]
    fn runs_in_the_external_project_path() {
        let subproject = configuration(include_str!("../tests/fixtures/gradle-subproject.run.xml"));

        let launch = launch(&subproject, PROJECT_ROOT).unwrap();

        assert_eq!(launch.cwd.as_deref(), Some("app"));
    }

    #[test]
    fn shows_the_output_through_pipes() {
        let launch = unit_tests();

        assert_eq!(launch.output_mode, OutputMode::Pipes);
    }

    #[test]
    fn skips_gradle_opts_set_in_the_environment_and_by_vm_options() {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.env.push(("GRADLE_OPTS".into(), "-Xms1g".into()));

        assert_eq!(
            crate::mapping::launch(&unit_tests, PROJECT_ROOT),
            Err(SkipReason::HostLimit(host_limits::DUPLICATE_ENV))
        );
    }

    #[test]
    fn skips_a_project_path_under_the_user_home() {
        let elsewhere = configuration(include_str!("../tests/fixtures/gradle-user-home.run.xml"));

        let skipped = launch(&elsewhere, PROJECT_ROOT);

        assert_eq!(skipped, Err(SkipReason::UnknownMacro("USER_HOME".into())));
    }
}

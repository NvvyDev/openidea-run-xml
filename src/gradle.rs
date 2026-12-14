use crate::gradle_properties;
use crate::macros::{expand_known_macros, expand_path};
use crate::mapping::{Launch, Program, environment, expanded, working_directory};
use crate::model::Configuration;
use crate::params::split_allowing_single_quotes;
use crate::skip_reason::SkipReason;
use openidea_plugin::{OutputMode, Project};

const WRAPPER: &str = "./gradlew";
const WRAPPER_FILE: &str = "gradlew";
const PROPERTIES: &str = "gradle.properties";

pub fn launch(configuration: &Configuration, project: &Project, project_root: &str) -> Result<Launch, SkipReason> {
    let (cwd, subproject) = wrapper_location(configuration, project, project_root)?;
    let jvmargs = gradle_jvmargs(configuration, project_jvmargs(project, cwd.as_deref()), project_root)?;
    let args = [vec![WRAPPER.to_owned()], project_option(subproject), jvmargs, commands(configuration, project_root)?];
    let env = environment(configuration, project_root);
    Ok(Launch { program: Program::Sh, args: args.concat(), cwd, env, output_mode: OutputMode::Pipes })
}

fn wrapper_location(
    configuration: &Configuration,
    project: &Project,
    project_root: &str,
) -> Result<(Option<String>, Option<String>), SkipReason> {
    let directory = working_directory(configuration, "externalProjectPath", project_root)?;
    let own_wrapper = directory.as_ref().is_some_and(|directory| has_wrapper(project, directory));
    Ok(if own_wrapper { (directory, None) } else { (None, directory) })
}

fn has_wrapper(project: &Project, directory: &str) -> bool {
    project.exists(&format!("{directory}/{WRAPPER_FILE}")).unwrap_or(false)
}

fn project_option(subproject: Option<String>) -> Vec<String> {
    subproject.map(|directory| vec!["-p".to_owned(), directory]).unwrap_or_default()
}

fn project_jvmargs(project: &Project, gradle_root: Option<&str>) -> Option<String> {
    let properties = gradle_root.map_or_else(|| PROPERTIES.to_owned(), |directory| format!("{directory}/{PROPERTIES}"));
    project.read_file(&properties).ok().and_then(|text| gradle_properties::jvmargs(&text))
}

fn gradle_jvmargs(
    configuration: &Configuration,
    project_jvmargs: Option<String>,
    project_root: &str,
) -> Result<Vec<String>, SkipReason> {
    let Some(vm_options) = configuration.option("vmOptions") else { return Ok(Vec::new()) };
    let jvmargs: Vec<String> = project_jvmargs.into_iter().chain([expand_path(vm_options, project_root)?]).collect();
    Ok(vec![format!("-Dorg.gradle.jvmargs={}", jvmargs.join(" "))])
}

fn commands(configuration: &Configuration, project_root: &str) -> Result<Vec<String>, SkipReason> {
    let parameters = split_allowing_single_quotes(&expanded(configuration, "scriptParameters", project_root)?);
    Ok([task_words(configuration, project_root), parameters].concat())
}

fn task_words(configuration: &Configuration, project_root: &str) -> Vec<String> {
    let tasks = configuration.list("taskNames").iter().map(|task| expand_known_macros(task, project_root));
    tasks.flat_map(|task| split_allowing_single_quotes(&task)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::fixtures::{PROJECT_ROOT, configuration, mock_project};

    fn launched_with(files: &[(&str, &str)], configuration: &Configuration) -> Result<Launch, SkipReason> {
        let (_mock, project) = mock_project(files);
        launch(configuration, &project, PROJECT_ROOT)
    }

    fn launched(configuration: &Configuration) -> Result<Launch, SkipReason> {
        launched_with(&[], configuration)
    }
    use openidea_plugin::OutputMode;

    fn unit_tests() -> Launch {
        launched(&configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"))).unwrap()
    }

    #[test]
    fn runs_the_wrapper_through_sh() {
        let launch = unit_tests();

        assert_eq!((launch.program, launch.args[0].as_str()), (Program::Sh, "./gradlew"));
    }

    #[test]
    fn passes_the_task_names_before_the_script_parameters() {
        let launch = unit_tests();

        assert_eq!(launch.args[2..], ["test", "check", "--continue", "-Psuite=smoke tests"]);
    }

    fn tests_filter() -> Launch {
        launched(&configuration(include_str!("../tests/fixtures/gradle-tests-filter.run.xml"))).unwrap()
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

        assert_eq!(launched(&unit_tests).unwrap().args.last().map(String::as_str), Some("-Pname=a b"));
    }

    #[test]
    fn hands_the_vm_options_to_the_build_jvm_as_one_gradle_jvmargs_argument() {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.options.insert("vmOptions".into(), "-Xmx2g -Dsample=on".into());

        assert_eq!(launched(&unit_tests).unwrap().args[1], "-Dorg.gradle.jvmargs=-Xmx2g -Dsample=on");
    }

    #[test]
    fn sets_no_gradle_opts_for_the_vm_options() {
        let launch = unit_tests();

        assert_eq!(launch.env, [("SAMPLE_MODE".to_owned(), "fast".to_owned())]);
    }

    #[test]
    fn keeps_the_configured_environment() {
        let launch = unit_tests();

        assert!(launch.env.contains(&("SAMPLE_MODE".into(), "fast".into())));
    }

    #[test]
    fn passes_no_gradle_jvmargs_for_blank_vm_options() {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.options.insert("vmOptions".into(), " ".into());

        assert_eq!(launched(&unit_tests).unwrap().args[1], "test");
    }

    #[test]
    fn runs_the_root_wrapper_from_the_project_root_with_the_subproject_path() {
        let subproject = configuration(include_str!("../tests/fixtures/gradle-subproject.run.xml"));

        let launch = launched(&subproject).unwrap();

        assert_eq!(
            (launch.cwd, launch.args),
            (None, vec!["./gradlew".into(), "-p".into(), "app".into(), "build".into()])
        );
    }

    #[test]
    fn replaces_project_macros_in_a_task_name_entry() {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.lists.insert("taskNames".into(), vec!["-Prepository=$PROJECT_DIR$/repository".into()]);

        assert_eq!(launched(&unit_tests).unwrap().args[2], "-Prepository=/work/demo/repository");
    }

    #[test]
    fn keeps_other_dollar_sequences_in_a_task_name_entry() {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.lists.insert("taskNames".into(), vec!["--tests \"pkg.OuterTest$Inner$Deep\"".into()]);

        assert_eq!(launched(&unit_tests).unwrap().args[2..4], ["--tests", "pkg.OuterTest$Inner$Deep"]);
    }

    #[test]
    fn replaces_project_macros_in_an_environment_value() {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.env = vec![("SAMPLE_CACHE".into(), "$PROJECT_DIR$/cache".into())];

        assert_eq!(launched(&unit_tests).unwrap().env, [("SAMPLE_CACHE".into(), "/work/demo/cache".into())]);
    }

    #[test]
    fn runs_a_separate_build_with_its_own_wrapper_in_its_folder() {
        let subproject = configuration(include_str!("../tests/fixtures/gradle-subproject.run.xml"));

        let launch = launched_with(&[("app/gradlew", "")], &subproject).unwrap();

        assert_eq!((launch.cwd, launch.args), (Some("app".into()), vec!["./gradlew".into(), "build".into()]));
    }

    fn jvmargs_with(files: &[(&str, &str)]) -> String {
        let mut unit_tests = configuration(include_str!("../tests/fixtures/gradle-tasks.run.xml"));
        unit_tests.options.insert("vmOptions".into(), "-Dsample=on".into());
        launched_with(files, &unit_tests).unwrap().args.remove(1)
    }

    #[test]
    fn adds_the_vm_options_to_the_jvmargs_of_the_project_gradle_properties() {
        let properties = "# build JVM\norg.gradle.caching=true\norg.gradle.jvmargs = -Xmx4g -XX:MaxMetaspaceSize=1g\n";

        let jvmargs = jvmargs_with(&[("gradle.properties", properties)]);

        assert_eq!(jvmargs, "-Dorg.gradle.jvmargs=-Xmx4g -XX:MaxMetaspaceSize=1g -Dsample=on");
    }

    #[test]
    fn adds_the_vm_options_to_jvmargs_continued_over_several_lines() {
        let properties = "org.gradle.jvmargs=-Xmx400m \\\n    -Dfile.encoding=UTF-8\n";

        let jvmargs = jvmargs_with(&[("gradle.properties", properties)]);

        assert_eq!(jvmargs, "-Dorg.gradle.jvmargs=-Xmx400m -Dfile.encoding=UTF-8 -Dsample=on");
    }

    #[test]
    fn passes_only_the_vm_options_when_gradle_properties_set_no_jvmargs() {
        let jvmargs = jvmargs_with(&[("gradle.properties", "org.gradle.caching=true\n")]);

        assert_eq!(jvmargs, "-Dorg.gradle.jvmargs=-Dsample=on");
    }

    #[test]
    fn passes_only_the_vm_options_without_gradle_properties() {
        assert_eq!(jvmargs_with(&[]), "-Dorg.gradle.jvmargs=-Dsample=on");
    }

    #[test]
    fn reads_the_jvmargs_of_a_separate_build_from_its_own_folder() {
        let mut build = configuration(include_str!("../tests/fixtures/gradle-subproject.run.xml"));
        build.options.insert("vmOptions".into(), "-Dsample=on".into());
        let root_properties = ("gradle.properties", "org.gradle.jvmargs=-Xmx8g");
        let files = [("app/gradlew", ""), ("app/gradle.properties", "org.gradle.jvmargs=-Xmx1g"), root_properties];

        assert_eq!(launched_with(&files, &build).unwrap().args[1], "-Dorg.gradle.jvmargs=-Xmx1g -Dsample=on");
    }

    #[test]
    fn leaves_the_project_jvmargs_to_gradle_without_vm_options() {
        let tests_filter = configuration(include_str!("../tests/fixtures/gradle-tests-filter.run.xml"));

        let launch = launched_with(&[("gradle.properties", "org.gradle.jvmargs=-Xmx4g")], &tests_filter).unwrap();

        assert_eq!(launch.args[1], ":unitTest");
    }

    #[test]
    fn shows_the_output_through_pipes() {
        let launch = unit_tests();

        assert_eq!(launch.output_mode, OutputMode::Pipes);
    }

    #[test]
    fn skips_a_project_path_under_the_user_home() {
        let elsewhere = configuration(include_str!("../tests/fixtures/gradle-user-home.run.xml"));

        let skipped = launched(&elsewhere);

        assert_eq!(skipped, Err(SkipReason::UnknownMacro("USER_HOME".into())));
    }
}

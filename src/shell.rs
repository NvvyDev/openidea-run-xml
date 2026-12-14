use crate::macros::{expand_known_macros, expand_path};
use crate::mapping::{Launch, Program, environment, words, working_directory};
use crate::model::Configuration;
use crate::skip_reason::SkipReason;
use openidea_plugin::OutputMode;

pub fn launch(configuration: &Configuration, project_root: &str) -> Result<Launch, SkipReason> {
    let (program, args) = command(configuration, project_root)?;
    let cwd = working_directory(configuration, "SCRIPT_WORKING_DIRECTORY", project_root)?;
    let env = environment(configuration, project_root);
    Ok(Launch { program, args, cwd, env, output_mode: output_mode(configuration) })
}

fn command(configuration: &Configuration, project_root: &str) -> Result<(Program, Vec<String>), SkipReason> {
    match configuration.option("EXECUTE_SCRIPT_FILE") {
        Some("false") => script_text(configuration, project_root),
        _ => script_file(configuration, project_root),
    }
}

fn output_mode(configuration: &Configuration) -> OutputMode {
    match configuration.option("EXECUTE_IN_TERMINAL") {
        Some("false") => OutputMode::Pipes,
        _ => OutputMode::Pty,
    }
}

fn script_file(configuration: &Configuration, project_root: &str) -> Result<(Program, Vec<String>), SkipReason> {
    let script = configuration.option("SCRIPT_PATH").ok_or(SkipReason::NothingToRun)?;
    let mut args = words(configuration, "INTERPRETER_OPTIONS", project_root)?;
    args.push(expand_path(script, project_root)?);
    args.extend(words(configuration, "SCRIPT_OPTIONS", project_root)?);
    Ok((interpreter(configuration)?, args))
}

fn script_text(configuration: &Configuration, project_root: &str) -> Result<(Program, Vec<String>), SkipReason> {
    let text = configuration.option("SCRIPT_TEXT").ok_or(SkipReason::NothingToRun)?;
    Ok((Program::Sh, vec!["-c".to_owned(), expand_known_macros(text, project_root)]))
}

fn interpreter(configuration: &Configuration) -> Result<Program, SkipReason> {
    let Some(path) = configuration.option("INTERPRETER_PATH") else { return Ok(Program::Sh) };
    match path.rsplit('/').next() {
        Some("sh") => Ok(Program::Sh),
        Some("bash") => Ok(Program::Bash),
        _ => Err(SkipReason::Unsupported(format!("interpreter {path}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::fixtures::{PROJECT_ROOT, configuration};
    use openidea_plugin::OutputMode;

    fn script_file() -> Configuration {
        configuration(include_str!("../tests/fixtures/shell-file.run.xml"))
    }

    fn script_text() -> Configuration {
        configuration(include_str!("../tests/fixtures/shell-text.run.xml"))
    }

    #[test]
    fn runs_a_script_file_with_its_interpreter() {
        let launch = launch(&script_file(), PROJECT_ROOT).unwrap();

        assert_eq!(launch.program, Program::Bash);
    }

    #[test]
    fn passes_interpreter_options_then_script_then_script_options() {
        let launch = launch(&script_file(), PROJECT_ROOT).unwrap();

        assert_eq!(launch.args, ["-e", "/work/demo/scripts/setup.sh", "--fresh", "two words"]);
    }

    #[test]
    fn runs_a_script_file_with_sh_when_no_interpreter_is_set() {
        let mut without_interpreter = script_file();
        without_interpreter.options.remove("INTERPRETER_PATH");

        let launch = launch(&without_interpreter, PROJECT_ROOT).unwrap();

        assert_eq!(launch.program, Program::Sh);
    }

    #[test]
    fn runs_a_script_file_with_sh_when_the_interpreter_is_sh() {
        let mut sh = script_file();
        sh.options.insert("INTERPRETER_PATH".into(), "/bin/sh".into());

        assert_eq!(launch(&sh, PROJECT_ROOT).unwrap().program, Program::Sh);
    }

    #[test]
    fn skips_script_text_mode_without_script_text() {
        let mut without_text = script_text();
        without_text.options.remove("SCRIPT_TEXT");

        assert_eq!(launch(&without_text, PROJECT_ROOT), Err(SkipReason::NothingToRun));
    }

    #[test]
    fn skips_script_text_longer_than_an_argument_may_be() {
        let mut long_text = script_text();
        long_text.options.insert("SCRIPT_TEXT".into(), "x".repeat(4097));

        let skipped = crate::mapping::fixtures::launched(&long_text);

        assert_eq!(skipped, Err(SkipReason::HostLimit(crate::host_limits::ARGUMENT_LENGTH)));
    }

    #[test]
    fn skips_an_interpreter_other_than_sh_or_bash() {
        let zsh = configuration(include_str!("../tests/fixtures/shell-zsh.run.xml"));

        let skipped = launch(&zsh, PROJECT_ROOT);

        assert_eq!(skipped, Err(SkipReason::Unsupported("interpreter /usr/bin/zsh".into())));
    }

    #[test]
    fn skips_a_script_file_configuration_without_a_script() {
        let mut without_script = script_file();
        without_script.options.remove("SCRIPT_PATH");

        let skipped = launch(&without_script, PROJECT_ROOT);

        assert_eq!(skipped, Err(SkipReason::NothingToRun));
    }

    #[test]
    fn runs_in_the_script_working_directory() {
        let launch = launch(&script_file(), PROJECT_ROOT).unwrap();

        assert_eq!(launch.cwd.as_deref(), Some("scripts"));
    }

    #[test]
    fn keeps_the_configured_environment() {
        let launch = launch(&script_file(), PROJECT_ROOT).unwrap();

        assert_eq!(launch.env, [("SAMPLE_LEVEL".to_owned(), "debug".to_owned())]);
    }

    #[test]
    fn replaces_project_macros_in_an_environment_value() {
        let mut with_macro = script_file();
        with_macro.env = vec![("SAMPLE_CACHE".into(), "$ProjectFileDir$/cache".into())];

        assert_eq!(
            launch(&with_macro, PROJECT_ROOT).unwrap().env,
            [("SAMPLE_CACHE".into(), "/work/demo/cache".into())]
        );
    }

    #[test]
    fn keeps_other_dollar_sequences_in_an_environment_value() {
        let mut with_hash = script_file();
        with_hash.env = vec![("ADMIN_HASH".into(), "$2a$10$N9qo8uLOickgx2ZMRZoMye".into())];

        assert_eq!(
            launch(&with_hash, PROJECT_ROOT).unwrap().env,
            [("ADMIN_HASH".into(), "$2a$10$N9qo8uLOickgx2ZMRZoMye".into())]
        );
    }

    #[test]
    fn shows_the_output_through_pipes_when_not_run_in_a_terminal() {
        let launch = launch(&script_file(), PROJECT_ROOT).unwrap();

        assert_eq!(launch.output_mode, OutputMode::Pipes);
    }

    #[test]
    fn emulates_a_terminal_by_default() {
        let launch = launch(&script_text(), PROJECT_ROOT).unwrap();

        assert_eq!(launch.output_mode, OutputMode::Pty);
    }

    #[test]
    fn runs_script_text_with_sh_and_only_project_macros_replaced() {
        let launch = launch(&script_text(), PROJECT_ROOT).unwrap();

        assert_eq!(launch.program, Program::Sh);
        assert_eq!(launch.args, ["-c", "echo \"$HOME\" in /work/demo with $MAVEN_REPOSITORY$"]);
    }
}

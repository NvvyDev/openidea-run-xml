# openidea-run-xml

An [OpenIDEA](https://github.com/l0ng-ai/openidea) plugin that offers the JetBrains run configurations of a project
as OpenIDEA run configurations, read from the files every time the IDE lists them:

- `.run/*.run.xml`
- `.idea/runConfigurations/*.xml`

A name found in both folders is taken from `.run/`. OpenIDEA's own importer copies these files once and skips Gradle
configurations; this plugin keeps the files as the source.

Requires plugin API 1.22 (OpenIDEA 0.1.59) or later. Plugin id: `nvvy.run-xml`.

## Supported types

| JetBrains type | Runs as |
|---|---|
| Gradle (`GradleRunConfiguration`) | `sh ./gradlew <taskNames> <scriptParameters>` in `externalProjectPath`; `vmOptions` as `GRADLE_OPTS`; the configured environment |
| Shell Script file (`ShConfigurationType`, `EXECUTE_SCRIPT_FILE` true or missing) | `<interpreter> <INTERPRETER_OPTIONS> <SCRIPT_PATH> <SCRIPT_OPTIONS>` in `SCRIPT_WORKING_DIRECTORY`; interpreter `sh` or `bash` (none set: `sh`); the configured environment |
| Shell Script text (`EXECUTE_SCRIPT_FILE` false) | `sh -c <SCRIPT_TEXT>` |

Shell Script configurations emulate a terminal unless `EXECUTE_IN_TERMINAL` is false, as in IntelliJ IDEA. Gradle
configurations show their output through pipes.

Parameter fields are split like IntelliJ's `ParametersListUtil.parse`: words at whitespace, double quotes group a
word and are dropped, a backslash escapes only a quote. Shell Script options use this mode, as IntelliJ does
(`ParametersListUtil.parse(options)` in `plugins/sh/execution/src/com/intellij/sh/run/ShRunConfigurationProfileState.java`).

Each Gradle `taskNames` entry and the Gradle `scriptParameters` are split the same way, except that single quotes
group a word too, as in IntelliJ's Gradle tokenizer (`ParametersListUtil.parse(commandLine, true, true)` in
`plugins/gradle/settings/src/util/cmd/GradleCommandLineTokenizer.kt`). IntelliJ stores the entries with their quotes;
passed on as written, `"com.example.*"` reaches Gradle with the quotes and Gradle answers "No tests found for given
includes". So `"com.example.*"` and `'com.example.*'` reach Gradle as `com.example.*`. Inside one kind of quote the
other is kept as written.

`$PROJECT_DIR$`, `$ProjectFileDir$` and `$ContentRoot$` become the project directory. Script text keeps every other
`$NAME$` for the shell; in any other field another macro (for example `$USER_HOME$`) skips the configuration.

## Skipped configurations

Every other type (Spring Boot, Docker, Application, ...) is skipped. So is a configuration with an interpreter other
than `sh` or `bash`, an unknown macro, a working directory outside the project or no script, and one beyond what
OpenIDEA accepts: a name that is empty (IntelliJ templates), longer than 128 characters or holds control characters;
more than 256 arguments or one over 4096 bytes; more than 64 environment variables, a variable name that is empty,
over 256 bytes or holds `=`, a value over 4096 bytes, or a variable set twice (for example `GRADLE_OPTS` in the
environment and `vmOptions`). At most 1000 configurations are offered.

Each skipped configuration, and each file that is not valid XML, is written to the plugin log with its reason. The
other configurations are still offered.

## Capabilities

| Capability | Kind | Why |
|---|---|---|
| `project.read` | required | Lists and reads the two folders above. |
| `process:sh` | optional | Runs Gradle configurations (`sh ./gradlew`) and Shell Script configurations with `sh`. |
| `process:bash` | optional | Runs Shell Script configurations whose interpreter is `bash`. |

OpenIDEA only accepts a program name or an absolute path as a `process:` capability, so `./gradlew` runs through
`sh`. A configuration is listed only while its program is granted.

The plugin asks for no `ide.commands` and does not watch files: calling `run.reloadConfigs` from the plugin blocks
the plugin against its own configuration export, which OpenIDEA calls on the same plugin instance (see
[l0ng-ai/openidea#8404](https://github.com/l0ng-ai/openidea/issues/8404)).

## Reloading

- Automatic when the project opens, and whenever OpenIDEA reloads the run configurations for another reason.
- Manual: **Run › Reload Run Configurations** after editing a `.run` file.
- Live once OpenIDEA reloads on changes to `.run/*.run.xml` and `.idea/runConfigurations/*.xml`, which is proposed
  upstream; [l0ng-ai/openidea#8404](https://github.com/l0ng-ai/openidea/issues/8404) describes the limitation.

## Install

Download `openidea-run-xml-v<version>.zip` from the [releases](https://github.com/NvvyDev/openidea-run-xml/releases)
and unpack it; the folder `openidea-run-xml` holds `plugin.toml` and `dist/plugin.wasm`. Or build it yourself (needs Rust with the `wasm32-wasip2` target):

```sh
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
mkdir -p dist && cp target/wasm32-wasip2/release/openidea_run_xml.wasm dist/plugin.wasm
```

Load the folder in OpenIDEA, either with the `openidea-plugin` CLI (`openidea-plugin build && openidea-plugin link`)
or by adding the absolute path of this folder to `paths` in `links.json` in OpenIDEA's plugins directory
(`~/.local/share/ai.l0ng.openidea/plugins/links.json` on Linux):

```json
{ "paths": ["/path/to/openidea-run-xml"] }
```

Then open **Settings › Plugins**: OpenIDEA loads the linked folder. Open **Review Permissions** for the plugin
and grant `project.read`, `process:sh` and `process:bash`, and trust the project. Until these are granted, no
configuration appears: without `project.read` the plugin cannot read the files, and a configuration is listed only
while its program (`sh` or `bash`) is granted.

The plugin offers configurations in projects that contain one of `gradlew`, `settings.gradle(.kts)`,
`build.gradle(.kts)`, `.idea/workspace.xml`, `.idea/misc.xml` or `.idea/modules.xml` at the root.

## Known limits

- OpenIDEA accepts only marker files, not folders, to decide where a plugin lists configurations; a project without
  one of the files above shows none.
- OpenIDEA refuses an environment variable its own environment already has (for example `GRADLE_OPTS` when it is
  set); one such configuration makes OpenIDEA drop the whole list. Remove the variable from the configuration or
  from OpenIDEA's environment.
- `.idea/runConfigurations` is found through OpenIDEA's project file search, which leaves out git-ignored folders.
- `./gradlew` runs from `externalProjectPath`; a subproject path without its own wrapper fails.
- A Shell Script file without an interpreter runs with `sh`, not through its shebang line.
- Configurations run without a debugger; the Gradle test flag (`RunAsTest`) is not carried over.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo build --release --target wasm32-wasip2
```

Tests run against the SDK's mock host. Fixtures in `tests/fixtures` follow the structure IntelliJ IDEA writes, with
synthetic names and paths.

CI runs these four commands on every push to `main` and every pull request. To release, raise `version` in
`Cargo.toml` and `plugin.toml`, then push a tag `v<version>`: the release workflow checks that the versions match and
attaches the zip to a GitHub release.

## License

MIT, see [LICENSE](LICENSE).

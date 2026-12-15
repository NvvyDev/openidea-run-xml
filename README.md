# openidea-run-xml

An [OpenIDEA](https://github.com/l0ng-ai/openidea) plugin that offers the JetBrains run configurations of a project
as OpenIDEA run configurations, read from the files every time the IDE lists them:

- `.run/*.run.xml`
- `.idea/runConfigurations/*.xml`

A name found in both folders is taken from `.run/`. OpenIDEA's own importer copies these files once and skips Gradle
configurations; this plugin keeps the files as the source.

Requires plugin API 1.22 (OpenIDEA 0.1.59) or later. Plugin id: `nvvy.run-xml`.

This plugin is not affiliated with or endorsed by JetBrains.

## Supported types

| JetBrains type | Runs as |
|---|---|
| Gradle (`GradleRunConfiguration`) | `sh ./gradlew [-p <externalProjectPath>] [-Dorg.gradle.jvmargs=<jvmargs>] <taskNames> <scriptParameters>`: in `externalProjectPath` when it holds its own `gradlew`, otherwise in the project directory with `-p` for a subfolder; the configured environment |
| Shell Script file (`ShConfigurationType`, `EXECUTE_SCRIPT_FILE` true or missing) | `<interpreter> <INTERPRETER_OPTIONS> <SCRIPT_PATH> <SCRIPT_OPTIONS>` in `SCRIPT_WORKING_DIRECTORY`; interpreter `sh` or `bash` (none set: `sh`); the configured environment |
| Shell Script text (`EXECUTE_SCRIPT_FILE` false) | `sh -c <SCRIPT_TEXT>` |
| Docker Compose (`docker-deploy` with deployment `docker-compose.yml`) | `docker compose [--env-file <file>]... -f <sourceFilePath> up -d [--remove-orphans] [<services>]` in the project directory: one `--env-file` per file of `envFilePaths` and `envFilePath` (each once, in that order, blank entries ignored; docker reads them, the plugin does not), `--remove-orphans` when `upRemoveOrphans` is true, the `services` in their order (blank entries ignored; none: the whole stack); detached, as IntelliJ starts it |

Shell Script configurations emulate a terminal unless `EXECUTE_IN_TERMINAL` is false, as in IntelliJ IDEA. Gradle and
Docker Compose configurations show their output through pipes. A Compose file or env file path without a macro is
relative to the project directory; it is passed relative to the project directory and must lie inside it.

`vmOptions` reach the JVM that runs the build (the Gradle daemon) and are added to the build's own JVM arguments, as
IntelliJ does: the plugin reads `org.gradle.jvmargs` from `gradle.properties` in the folder the wrapper runs in and
passes one argument `-Dorg.gradle.jvmargs=<that value> <vmOptions>`. Without `vmOptions` it passes nothing and
Gradle reads `gradle.properties` itself. Measured with Gradle 9.7.1: `-Dorg.gradle.jvmargs` replaces the value from
`gradle.properties` and Gradle's default daemon arguments (for example `-Xmx512m`), hence the merge.
`GRADLE_OPTS` would only reach the Gradle client JVM, so the plugin does not use it.

Parameter fields are split like IntelliJ's `ParametersListUtil.parse`: words at whitespace, double quotes group a
word and are dropped, a backslash escapes only a quote. Shell Script options use this mode, as IntelliJ does
(`ParametersListUtil.parse(options)` in `plugins/sh/execution/src/com/intellij/sh/run/ShRunConfigurationProfileState.java`).

Each Gradle `taskNames` entry and the Gradle `scriptParameters` are split the same way, except that single quotes
group a word too, as in IntelliJ's Gradle tokenizer (`ParametersListUtil.parse(commandLine, true, true)` in
`plugins/gradle/settings/src/util/cmd/GradleCommandLineTokenizer.kt`). IntelliJ stores the entries with their quotes;
passed on as written, `"com.example.*"` reaches Gradle with the quotes and Gradle answers "No tests found for given
includes". So `"com.example.*"` and `'com.example.*'` reach Gradle as `com.example.*`. Inside one kind of quote the
other is kept as written.

`$PROJECT_DIR$`, `$ProjectFileDir$` and `$ContentRoot$` become the project directory, in every path, parameter, task
name, `vmOptions` and environment value. Script text, Gradle task names and environment values keep every other
`$...$` as written (a shell variable, a nested class `Outer$Inner$Test`, a bcrypt hash `$2a$10$...`); in any other
field another macro (for example `$USER_HOME$`) skips the configuration.

## Skipped configurations

Every other type (Spring Boot, Application, ...) is skipped, and so is every Docker deployment other than Docker
Compose (Dockerfile, Docker Image, ...). So is a configuration with an interpreter other than `sh` or `bash`, an
unknown macro, a working directory, Compose file or env file outside the project, no script or no Compose file
(`sourceFilePath`), a Compose service name that starts with `-`, and one beyond what
OpenIDEA accepts: a name that is empty (IntelliJ templates), longer than 128 characters or holds control characters;
more than 256 arguments or one over 4096 bytes; more than 64 environment variables, a variable name that is empty,
over 256 bytes or holds `=`, a value over 4096 bytes, or a variable set twice. At most 1000 configurations are
offered.

Each skipped configuration, and each file that is not valid XML, is written to the plugin log with its reason. The
other configurations are still offered.

## Capabilities

| Capability | Kind | Why |
|---|---|---|
| `project.read` | required | Lists and reads the two folders above. |
| `process:sh` | optional | Runs Gradle configurations (`sh ./gradlew`) and Shell Script configurations with `sh`. |
| `process:bash` | optional | Runs Shell Script configurations whose interpreter is `bash`. |
| `process:docker` | optional | Runs Docker Compose configurations (`docker compose up`). |

OpenIDEA only accepts a program name or an absolute path as a `process:` capability, so `./gradlew` runs through
`sh`. A configuration is listed only while its program is granted.

`process:docker` lets every Docker Compose configuration of a trusted project start the compose file it names with
your Docker daemon's rights (with a rootful daemon or the `docker` group, root on this machine); the plugin does not
inspect the compose file, and `up -d` leaves the containers running.

The plugin asks for no `ide.commands` and does not watch files: calling `run.reloadConfigs` from the plugin blocks
the plugin against its own configuration export, which OpenIDEA calls on the same plugin instance (see
[l0ng-ai/openidea#8404](https://github.com/l0ng-ai/openidea/issues/8404)).

## Reloading

- Automatic when the project opens, and whenever OpenIDEA reloads the run configurations for another reason.
- Manual: **Run › Reload Run Configurations** after editing a `.run` file.
- Live once OpenIDEA reloads on changes to `.run/*.run.xml` and `.idea/runConfigurations/*.xml`, which is proposed
  upstream; [l0ng-ai/openidea#8404](https://github.com/l0ng-ai/openidea/issues/8404) describes the limitation.

## Install

Download `nvvy.run-xml-<version>.oiplugin` from the [releases](https://github.com/NvvyDev/openidea-run-xml/releases)
and install it in OpenIDEA with **Settings › Plugins › Install Plugin from Package File…**. The package is signed
by publisher `nvvy` and holds `plugin.toml`, `icon.svg`, `dist/plugin.wasm`, `LICENSE` and `NOTICE`. The install page lists every capability before anything is copied. Grant `project.read`,
`process:sh`, `process:bash` and `process:docker` (later: **Review Permissions** for the plugin) and trust the project. Until these
are granted, no configuration appears: without `project.read` the plugin cannot read the files, and a configuration
is listed only while its program (`sh`, `bash` or `docker`) is granted.

For development, build it yourself (the Rust version comes from `rust-toolchain.toml`):

```sh
cargo build --release --target wasm32-wasip2
mkdir -p dist && cp target/wasm32-wasip2/release/openidea_run_xml.wasm dist/plugin.wasm
```

Then link the folder instead of installing it, either with the `openidea-plugin` CLI
(`openidea-plugin build && openidea-plugin link`) or by adding the absolute path of this folder to `paths` in
`links.json` in OpenIDEA's plugins directory (`~/.local/share/ai.l0ng.openidea/plugins/links.json` on Linux):

```json
{ "paths": ["/path/to/openidea-run-xml"] }
```

Then open **Settings › Plugins**: OpenIDEA loads the linked folder; grant the capabilities as above.

The plugin offers configurations in projects that contain one of `gradlew`, `settings.gradle(.kts)`,
`build.gradle(.kts)`, `.idea/workspace.xml`, `.idea/misc.xml` or `.idea/modules.xml` at the root.

## Known limits

- OpenIDEA accepts only marker files, not folders, to decide where a plugin lists configurations; a project without
  one of the files above shows none.
- OpenIDEA refuses an environment variable its own environment already has (for example `JAVA_HOME` when it is
  set); one such configuration makes OpenIDEA drop the whole list. Remove the variable from the configuration or
  from OpenIDEA's environment.
- `.idea/runConfigurations` is found through OpenIDEA's project file search, which leaves out git-ignored folders.
- `org.gradle.jvmargs` in `~/.gradle/gradle.properties` is outside the project, so the plugin cannot read it, and
  with `vmOptions` set it no longer applies.
- A Shell Script file without an interpreter runs with `sh`, not through its shebang line.
- Configurations run without a debugger; the Gradle test flag (`RunAsTest`) is not carried over.
- Before-launch tasks (the `<method v="2">` entries, for example "Build" or another configuration) are not run.
- Docker Compose maps only `envFilePath`, `envFilePaths`, `sourceFilePath`, `upRemoveOrphans` and `services`; every
  other Docker Compose option is ignored.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo build --release --target wasm32-wasip2
```

Tests run against the SDK's mock host. Fixtures in `tests/fixtures` follow the structure IntelliJ IDEA writes, with
synthetic names and paths.

CI runs these four commands (`--locked` where cargo takes it) on every push to `main` and every pull request, and
checks that the crates listed in `NOTICE` are the ones linked into the wasm; after a dependency change,
update that file with the license texts of the new crates; after a toolchain change, its standard library and
wasi-libc sections. To release, raise `version` in `Cargo.toml` and
`plugin.toml`, then push a tag `v<version>`: the release workflow checks that the versions match and packs the package, signs it with
the publisher key from the repository secret `OPENIDEA_PLUGIN_KEY` and attaches `nvvy.run-xml-<version>.oiplugin` to a
GitHub release.

## License

MIT, see [LICENSE](LICENSE). `dist/plugin.wasm` also holds the crates it depends on, the Rust standard library and
wasi-libc; their licenses are in [NOTICE](NOTICE).

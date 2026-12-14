# Environment variables the IDE already has

Date: 2026-12-13. Status: accepted.

## Context

OpenIDEA refuses a dynamic run configuration whose environment sets a variable the IDE's own environment already
has (`inherited_env`, `crates/ide-host/src/plugins/execution.rs` at `v0.1.59`), for example `JAVA_HOME`, `LANG` or
`GRADLE_OPTS`. One refused configuration drops the plugin's whole list. The plugin runs in the WebAssembly sandbox
and cannot read the IDE's environment, so it cannot skip such a configuration on its own.

## Options

1. Accept it as a known limit and document it in the README.
2. Start every configuration through `sh`, which exports the variables and then executes the real program, so the
   host never sees them as environment entries.

## Decision

Option 1. The shared configurations this plugin was built for set no such variable, and option 2 would add a
launcher, change how Bash scripts start (`sh` then `bash`) and hide the variables from the IDE's run view.

## Consequences

- A `.run` file that sets an inherited variable empties the list; the README's "Known limits" names the cause and
  the fix (remove the variable from the configuration or from the IDE's environment).
- Option 2 stays open if this hits real projects, or a host change lets plugins see or override inherited names.

## Amendment 2026-12-14

The plugin no longer sets `GRADLE_OPTS` itself: Gradle `vmOptions` now go to the build JVM as one argument
`-Dorg.gradle.jvmargs=<org.gradle.jvmargs of the build's gradle.properties> <vmOptions>`, because `GRADLE_OPTS`
only reached the Gradle client JVM, not the daemon that runs the build. Until then a Gradle configuration with
`vmOptions` emptied the list whenever the IDE's environment had `GRADLE_OPTS`; now only variables a `.run` file sets
itself can hit this limit. The decision above stands.

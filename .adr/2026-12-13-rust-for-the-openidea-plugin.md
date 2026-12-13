# Rust for the OpenIDEA plugin

Date: 2026-12-13. Status: accepted.

## Context

OpenIDEA 0.1.59 imports JetBrains `.run/*.run.xml` files once and skips Gradle configurations. This plugin offers
the Gradle and Shell Script configurations of `.run/*.run.xml` and `.idea/runConfigurations/*.xml` as run
configurations every time the IDE lists them.

OpenIDEA plugins are WebAssembly components (`wasm32-wasip2`) that implement the WIT interfaces of
[l0ng-ai/openidea](https://github.com/l0ng-ai/openidea) (`wit/*.wit`). The only SDK is the Rust crate
`sdk/rust/openidea-plugin`: typed host API, plugin trait, export macros and a mock host for `cargo test`. The
`openidea-plugin` CLI scaffolds and builds Rust plugins only.

Our language rule allows Kotlin, TypeScript and Go. None of them has an OpenIDEA SDK.

## Options

1. Rust with the official SDK, pinned to the release tag of the installed IDE.
2. Go via TinyGo: TinyGo can target WASI preview 2, but we would write the WIT bindings ourselves, keep them in step
   with every API release, and test without the SDK's mock host.
3. No plugin: run the configurations by hand or wait for the IDE to import Gradle configurations.

## Decision

Option 1, Rust with `openidea-plugin` from the `v0.1.59` tag, as an approved exception to the language rule for this
repository only.

## Consequences

- The plugin follows the SDK's conventions: `register_plugin!`, `ExecutionConfigurations`, `MockHost` tests.
- Rust becomes a language to review and maintain for this one repository; the code stays small (parser, mapping,
  export) to keep that cost low.
- An SDK update is a tag bump in `Cargo.toml` and a rerun of `cargo test` and the `wasm32-wasip2` build.
- Option 2 stays open if OpenIDEA ever ships a Go SDK.

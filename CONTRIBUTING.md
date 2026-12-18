# Contributing to TabascoUI

Thanks for taking the time. Bug reports, fixes, tests, translations and docs are all welcome. This page explains how to build the plugin, run the tests and send a pull request.

A picture of your server goes to the [community gallery](community/README.md), which has its own short steps.

Found a security problem? Don't open an issue, see [SECURITY.md](SECURITY.md).

## What you need

- **Rust** through [rustup](https://rustup.rs): `rust-toolchain.toml` pins the version and the WebAssembly targets, and rustup installs them on the first build
- **git** that can reach GitHub: Cargo fetches the shared Pumbo libraries (`pumbo-common`, `pumbo-text`) from [PumboProx](https://github.com/PumboMC/PumboProx)
- [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) for the license and source check: `cargo install cargo-deny --locked`
- To try the plugin: a [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) server, 0.3.0

## Layout

```
crates/tabasco-core        all the rules, no platform code, tested natively
plugins/tabasco-pumpkin    the plugin for a Pumpkin server
```

Rules belong in the core crate; the Pumpkin crate only connects it to the server.

## Building

```sh
plugins/tabasco-pumpkin/build.sh
```

The script builds `dist/TabascoUI-26.4.wasm`, the file for Pumpkin 0.3.0 (target `wasm32-wasip3`, plugin API 0.2), and refuses a file built against another plugin API or one that imports WASI 0.2, which Pumpkin 0.3.0 does not provide.

## Tests and checks

Run these before you open a pull request; CI runs the same:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy -p tabasco-pumpkin --target wasm32-wasip3 -- -D warnings
cargo test --workspace --all-features
cargo deny check bans licenses sources
```

`--all-features` turns on the feature `testing`: the fake host and the model of a vanilla client that the tests of the Pumpkin crate use.

## Code style

- `cargo fmt --all` before you commit (`rustfmt.toml`: lines up to 120 characters).
- Clippy must be clean with `-D warnings`. The workspace denies `unwrap`, `expect`, `panic!`, `unreachable!`, indexing that can panic and `unsafe` outside tests: return an error or handle the case instead.
- Comments and docs are in English and say why, not what.
- Player-facing texts live in the language files; keep English and Polish in step when you add or change a message.
- New dependencies must pass `cargo deny check`. Say in the pull request why the dependency is needed.

## Commits and pull requests

1. Fork the repository and branch off `main`: `feat/<topic>` for something new, `fix/<topic>` for a bug, `chore/<topic>` for the rest.
2. Keep one topic per pull request.
3. Commit titles and pull request titles have the form `type(scope): description` (Conventional Commits; the type is `feat`, `fix`, `docs`, `refactor`, `test`, `ci`, `chore`, `perf` or `build`), start with a lowercase letter, have no full stop and at most 72 characters, for example `fix(config): keep comments on reload`. The body is one plain sentence about what changes for the user or the reader of the code.
4. Add or update tests for what you change and run the checks above.
5. Open the pull request against `main`: what changes, why, and how you tested it (with the Pumpkin and client versions if you tried it in the game).

Changes to the shared libraries go to [PumboProx](https://github.com/PumboMC/PumboProx).

## License of contributions

TabascoUI (the core and every build) is licensed under GPL-3.0-only. By sending a pull request you agree that your contribution is licensed under GPL-3.0-only too. There is no separate contributor agreement. Pictures in the [community gallery](community/README.md) are the exception: they stay yours, and the gallery says how they are shown.

## Questions

Open an [issue](https://github.com/PumboMC/TabascoUI/issues) for bugs and ideas. For a bigger change, open an issue first and describe what you have in mind.

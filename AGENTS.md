# Guidelines for agents (and contributors)

legifrance-mcp: an MCP server (stdio, Rust) for the public Légifrance API of the PISTE
portal. **Public repository.** French version: [`AGENTS.fr.md`](AGENTS.fr.md).

## Rules

1. **SPDX header on every new file**
   <!-- REUSE-IgnoreStart -->
   (`SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)`,
   `SPDX-License-Identifier: GPL-3.0-or-later`);
   <!-- REUSE-IgnoreEnd -->
   a file that cannot hold one goes into `REUSE.toml`. `reuse lint` must pass.
2. **Public repository**: no secret, key, credential, host name or address of a real
   machine, in code, tests, docs or commit messages. Tests use made-up values.
3. **Credentials only through the environment** (`LEGIFRANCE_CLIENT_ID`,
   `LEGIFRANCE_CLIENT_SECRET`): never in code, settings files, tests or logs.
4. **The server keeps nothing**: no file, no cache on disk, no log line with the text of
   a request or an answer. Logs hold the route, the status and the duration only.
5. **The tools only read.** A tool that changes data, or a route outside the read routes
   of the API, needs the owner's decision first.
6. **No hard-coded assumption about what the project does not control** (addresses,
   routes, funds, limits and formats of the API; what a model reads): it is a setting
   with a stated default in `defaults/settings.toml`, or the code states its source and a
   test fails when it changes. Claude Code runs its agent `code-quality` before each push
   of code.
7. **Texts for the model** (instructions, tool descriptions, messages) are in
   `defaults/texts.toml`, never in the Rust code.
8. Repository language: English (UK), STE style; a French version sits next to a
   document (`name.fr.md`).
9. **Tests run without network nor credentials** (`tests/server.rs`: a fake PISTE on the
   loopback address). A test with the real API is `#[ignore]` (`tests/real.rs`).
10. **No warnings**: `cargo fmt` and `cargo clippy --all-targets -- -D warnings` clean.
    Rust 1.92 minimum.
11. **No GitHub-hosted runner.** A workflow runs only on the owner's self-hosted runner,
    started by hand, never for a pull request.
12. The tool sheet [`docs/tools/legifrance-mcp.md`](docs/tools/legifrance-mcp.md) stays
    true when the program changes.

## Commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
reuse lint
```

## Git

One branch per topic, pull request to `main`, opened as a draft. The owner merges.

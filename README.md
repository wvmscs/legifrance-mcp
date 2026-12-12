<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# legifrance-mcp

An MCP server that lets an AI agent search and read French law through the official
**Légifrance API** of the DILA, published on the PISTE portal. Its collections
("fonds") hold the codes, laws and decrees,
the Journal officiel, case law, collective agreements, CNIL decisions.
French version: [`README.fr.md`](README.fr.md).

It is one program, written in Rust, that speaks MCP over stdio. Any MCP client can start
it: [ouroboros-rs](https://github.com/wvmscs/ouroboros-rs),
[Ouroboros](https://github.com/razzant/ouroboros), Claude Desktop, and others.
How to connect it to Ouroboros and ouroboros-rs: [`docs/INTEGRATION.md`](docs/INTEGRATION.md).

## Tools

All three tools only read. They are marked read-only (`readOnlyHint`).

| Tool | What it does |
| --- | --- |
| `legifrance_search` | Searches a collection of documents (fonds) with words (`fund`, `page`, `page_size`, `date`, `field`, `match`, `sort`, `filters`) and gives a page of results with their identifiers |
| `legifrance_get` | Reads an article or a text by its identifier (`LEGIARTI…`, `LEGITEXT…`, `JORFTEXT…`, `JURITEXT…`, `KALITEXT…`…); the route comes from the start of the identifier |
| `legifrance_call` | Calls another route of the API with a JSON body (lists of codes, table of contents, versions, suggestions), within the allowed routes |

## Install

1. Get the credentials of the API.
   1. Create an account on [PISTE](https://piste.gouv.fr).
   2. Accept the terms of use (CGU) of the Légifrance API.
   3. Create an application, and give it the Légifrance API.
   4. Copy its OAuth `client_id` and `client_secret`.
2. Build the program (Rust 1.92 or later):

   ```sh
   cargo install --locked --git https://github.com/wvmscs/legifrance-mcp
   ```

3. Put the credentials in the environment of the MCP client, never in a file of a
   repository:

   ```sh
   export LEGIFRANCE_CLIENT_ID="…"
   export LEGIFRANCE_CLIENT_SECRET="…"
   ```

   Spaces and line ends around the values are removed.

4. Check the credentials. The program gets a token and lists one code. On failure, it
   prints the answer of PISTE:

   ```sh
   legifrance-mcp --check
   ```

## Settings

The program works without a settings file. Every setting has a default value, written and
explained in [`defaults/settings.toml`](defaults/settings.toml) (`legifrance-mcp
--print-settings` prints it). To change a value, write a TOML file with only that key and
give it with `--settings <file>`. Examples:

```toml
# Use the sandbox of PISTE.
token_url = "https://sandbox-oauth.piste.gouv.fr/api/oauth/token"
api_url = "https://sandbox-api.piste.gouv.fr/dila/legifrance/lf-engine-app"

# A model with a small context: shorter answers.
max_answer_chars = 15000
```

The texts that the model reads (instructions, tool descriptions, messages) are in
[`defaults/texts.toml`](defaults/texts.toml). Change them the same way, with
`--texts <file>`. No build is necessary.

## Limits and licence of the data

- PISTE limits the number of calls by second, minute and day for each application. The
  quotas of your application are on the PISTE portal (Applications, your application,
  View quotas). When a quota is used up, the tool tells the model to wait.
- The data of Légifrance is under the Etalab open licence 2.0: say that it comes from
  Légifrance, with the date of the version.
- The server keeps nothing: no file, no cache on disk. Its log (standard error) holds the
  route, the HTTP status and the duration of each call, never what was asked or answered.

## Development

```sh
cargo test                          # without network: a fake PISTE on the loopback address
cargo test --test real -- --ignored # with the network and real credentials
reuse lint
```

Rules for contributors and agents: [`AGENTS.md`](AGENTS.md). Tool sheet:
[`docs/tools/legifrance-mcp.md`](docs/tools/legifrance-mcp.md).

## Licence

GPL-3.0-or-later. See [`LICENSE`](LICENSE).

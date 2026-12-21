<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# legifrance-mcp: tool sheet

An MCP server over stdio that gives an AI agent three read-only tools on the Légifrance
API of the PISTE portal.

## Inputs

The server reads only what its MCP client sends on standard input: requests `tools/list`
and `tools/call` with the arguments that the model chose. For each call it sends one
request to the Légifrance API: `search` for `legifrance_search`, the route of the
`[[get]]` table whose prefix is the longest match of the identifier for
`legifrance_get`, and the route given by the model for `legifrance_call` when it starts
with one of `call_routes` and holds only letters, digits, `/`, `_` and `-`. The command
`legifrance-mcp --check` calls `check_route` with `check_body` (`list/code` by default).
Addresses, routes, collections (`funds`) and limits come from
`defaults/settings.toml`, which the operator changes with `--settings <file>`. The
credentials come only from the two environment variables named in the settings
(`LEGIFRANCE_CLIENT_ID` and `LEGIFRANCE_CLIENT_SECRET` by default).

## Data kept

The server keeps one OAuth token in memory, for the life of the process. It renews the
token `token_margin_secs` (60 s by default) before the end that PISTE gives
(`expires_in`), and once more when the API answers HTTP 401. It writes no file, keeps no
cache on disk and keeps no request or answer after the call. It stops with its client.

## Metrics

The server exposes no metrics endpoint. For each HTTP request it writes one line on
standard error: `legifrance-mcp: <route> HTTP <status> <duration> ms` (route `token` for
the token request). The route is a setting, or the route that the model gave to
`legifrance_call` after the check of its characters; it holds no text of the request.
The MCP client keeps or shows these lines (ouroboros-rs: its log;
Ouroboros: the log of the server row). A run works when `legifrance-mcp --check` prints
`check passed`, and when the lines show HTTP 200. On failure, `--check` prints the error
answer of PISTE (at most 500 characters), for example `{"error":"invalid_client"}`. HTTP 400 or 401 on `token` means
wrong credentials (RFC 6749, section 5.2); HTTP 429 means the quota of the PISTE application is used up.

## Manual

Install, credentials and settings: [`README.md`](../../README.md). Connection to
ouroboros-rs, Ouroboros and other MCP clients: [`INTEGRATION.md`](../INTEGRATION.md).
Commands: `legifrance-mcp` (serve over stdio; the MCP client starts it and stops it by
closing its input), `legifrance-mcp --check` (get a token, list one code, stop),
`--print-settings`, `--print-texts`, `--settings <file>`, `--texts <file>`, `--help`.

## Data management

Not applicable: the server keeps no data. The token lives in memory and goes with the
process. The log lines go to the MCP client, whose retention rules apply; they hold no
text of a request or answer. The answers of the API stay in the context of the model,
under the rules of the agent. The data of Légifrance is under the Etalab open licence
2.0; an agent that quotes it gives the source and the date of the version.

## Recommendations and estimates

Start one server per agent; its MCP client starts and stops it. Keep `max_answer_chars`
below about a quarter of the context of the model (40,000 characters by default, roughly
10,000 tokens). Ask for small pages (`page_size` 10) and read documents by article
rather than whole codes.

Estimates: the release program measures 10 MB on disk and holds about 8 MB of memory
when it waits (measured on Linux amd64, version 0.1.0). While it handles an answer, it
holds several times the size of that answer: the body, its copy as text, the JSON
values, then the JSON text for the model. `max_response_bytes` (20 MB by default) limits
the body only, not the memory. Peaks measured with made-up answers of 20 MB: 68 MB for
one long text, 94 MB for a list of articles of 300 characters, 1.4 GB for a list of very
small objects (the worst case of the three). To use less memory, decrease
`max_response_bytes`. Other estimates: processor negligible (JSON only); network one
token request per token life (PISTE gives `expires_in`, typically 3,600 s) and one
request per tool call, each answer up to a few MB for a whole text, cut to
`max_answer_chars` before it reaches the model.

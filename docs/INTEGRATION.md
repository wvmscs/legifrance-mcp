<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Connect legifrance-mcp to an agent

French version: [`INTEGRATION.fr.md`](INTEGRATION.fr.md).

Before you start:

1. Install `legifrance-mcp` on the computer of the agent ([`README.md`](../README.md),
   Install).
2. Have the `client_id` and the `client_secret` of your PISTE application.

The tools only read. An MCP client that asks before a tool that changes something does
not ask for them.

## ouroboros-rs

ouroboros-rs starts the server as a local MCP server.

1. Put the credentials in the environment of `ouroboros serve` (for a systemd service:
   an `Environment=` line, or an `EnvironmentFile=` that only the account can read):

   ```sh
   LEGIFRANCE_CLIENT_ID=…
   LEGIFRANCE_CLIENT_SECRET=…
   ```

2. Add the server to `config.toml`. The values in comments are the defaults:

   ```toml
   [mcp.servers.legifrance]
   command = "legifrance-mcp"        # the program, as found in PATH, or its full path
   env_from = ["LEGIFRANCE_CLIENT_ID", "LEGIFRANCE_CLIENT_SECRET"]
   # args = []                        # e.g. ["--settings", "/path/to/legifrance.toml"]
   # timeout_secs = 60
   # pinned = []                      # e.g. ["legifrance_search"] to offer it in every task
   # correspondents = []              # e.g. ["legifrance_search", "legifrance_get"] for b2 correspondents
   ```

   `env_from` is necessary: a local server gets only the basic variables of the system
   and those named there.

3. Check:

   ```sh
   ouroboros mcp check
   ouroboros mcp list
   ```

   The tools are named `legifrance__legifrance_search`, `legifrance__legifrance_get` and
   `legifrance__legifrance_call`.

Only the owner's tasks get the tools. To give them to b2 correspondents, the owner names
them in `correspondents`.

## Ouroboros (razzant/ouroboros)

Ouroboros starts the server as a stdio MCP server of its settings (`MCP_SERVERS`).

1. Add the credentials as two settings of Ouroboros, named `LEGIFRANCE_CLIENT_ID` and
   `LEGIFRANCE_CLIENT_SECRET`. Ouroboros masks a setting whose name is in capital letters
   and that it does not know, as a secret.
2. Add the server in Extensions, MCP servers, with these values (the same row as JSON,
   in `MCP_SERVERS`):

   ```json
   {
     "id": "legifrance",
     "name": "Légifrance",
     "enabled": true,
     "transport": "stdio",
     "command": "legifrance-mcp",
     "args": [],
     "env_from_settings": {
       "LEGIFRANCE_CLIENT_ID": "LEGIFRANCE_CLIENT_ID",
       "LEGIFRANCE_CLIENT_SECRET": "LEGIFRANCE_CLIENT_SECRET"
     }
   }
   ```

   In `env_from_settings`, the key is the name of the variable that the server gets, and
   the value is the name of the setting that holds it. Give the full path of the program
   in `command` if it is not in the `PATH` of Ouroboros.
3. Turn MCP on (`MCP_ENABLED`), then use Test on the row of the server.

The tools are named `mcp_legifrance__legifrance_search`, and so on. A task finds them in
Connections and calls them with `call_tool`.

## Other MCP clients

Any client that starts a stdio server works the same way: the command
`legifrance-mcp`, and the two variables in its environment. Example for Claude Desktop
(`claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "legifrance": {
      "command": "legifrance-mcp",
      "env": {"LEGIFRANCE_CLIENT_ID": "…", "LEGIFRANCE_CLIENT_SECRET": "…"}
    }
  }
}
```

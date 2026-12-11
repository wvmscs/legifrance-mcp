<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Brancher legifrance-mcp dans un agent

Version de référence en anglais : [`INTEGRATION.md`](INTEGRATION.md).

Avant de commencer :

1. Installez `legifrance-mcp` sur l'ordinateur de l'agent ([`README.fr.md`](../README.fr.md),
   Installation).
2. Ayez le `client_id` et le `client_secret` de votre application PISTE.

Les outils ne font que lire. Un client MCP qui demande confirmation avant un outil qui
modifie quelque chose ne la demande pas pour eux.

## ouroboros-rs

ouroboros-rs lance le serveur comme serveur MCP local.

1. Mettez les identifiants dans l'environnement de `ouroboros serve` (pour un service
   systemd : une ligne `Environment=`, ou un `EnvironmentFile=` lisible par le seul
   compte) :

   ```sh
   LEGIFRANCE_CLIENT_ID=…
   LEGIFRANCE_CLIENT_SECRET=…
   ```

2. Ajoutez le serveur dans `config.toml`. Les valeurs en commentaire sont les valeurs par
   défaut :

   ```toml
   [mcp.servers.legifrance]
   command = "legifrance-mcp"        # le programme, trouvé dans le PATH, ou son chemin complet
   env_from = ["LEGIFRANCE_CLIENT_ID", "LEGIFRANCE_CLIENT_SECRET"]
   # args = []                        # ex. ["--settings", "/chemin/legifrance.toml"]
   # timeout_secs = 60
   # pinned = []                      # ex. ["legifrance_search"] pour l'offrir à chaque tâche
   # correspondents = []              # ex. ["legifrance_search", "legifrance_get"] pour les correspondants b2
   ```

   `env_from` est nécessaire : un serveur local ne reçoit que les variables de base du
   système et celles qui y sont nommées.

3. Vérifiez :

   ```sh
   ouroboros mcp check
   ouroboros mcp list
   ```

   Les outils s'appellent `legifrance__legifrance_search`, `legifrance__legifrance_get`
   et `legifrance__legifrance_call`.

Seules les tâches du propriétaire reçoivent les outils. Pour les donner aux
correspondants b2, le propriétaire les nomme dans `correspondents`.

## Ouroboros (razzant/ouroboros)

Ouroboros lance le serveur comme serveur MCP stdio de ses réglages (`MCP_SERVERS`).

1. Ajoutez les identifiants comme deux réglages d'Ouroboros, nommés
   `LEGIFRANCE_CLIENT_ID` et `LEGIFRANCE_CLIENT_SECRET`. Ouroboros masque comme un secret
   un réglage dont le nom est en majuscules et qu'il ne connaît pas.
2. Ajoutez le serveur dans Extensions, serveurs MCP, avec ces valeurs (la même ligne en
   JSON, dans `MCP_SERVERS`) :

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

   Dans `env_from_settings`, la clé est le nom de la variable que reçoit le serveur, et la
   valeur le nom du réglage qui la contient. Donnez le chemin complet du programme dans
   `command` s'il n'est pas dans le `PATH` d'Ouroboros.
3. Activez MCP (`MCP_ENABLED`), puis utilisez Test sur la ligne du serveur.

Les outils s'appellent `mcp_legifrance__legifrance_search`, etc. Une tâche les trouve
dans Connections et les appelle avec `call_tool`.

## Autres clients MCP

Tout client qui lance un serveur stdio marche de la même façon : la commande
`legifrance-mcp` et les deux variables dans son environnement. Exemple pour Claude
Desktop (`claude_desktop_config.json`) :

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

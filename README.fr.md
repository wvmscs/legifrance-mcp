<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# legifrance-mcp

Un serveur MCP qui permet à un agent d'IA de chercher et de lire le droit français avec
l'**API Légifrance** officielle de la DILA, publiée sur le portail PISTE : codes, lois et
décrets, Journal officiel, jurisprudence, conventions collectives, délibérations de la
CNIL. Version de référence en anglais : [`README.md`](README.md).

C'est un seul programme, écrit en Rust, qui parle MCP sur stdio. Tout client MCP peut le
lancer : [ouroboros-rs](https://github.com/wvmscs/ouroboros-rs),
[Ouroboros](https://github.com/razzant/ouroboros), Claude Desktop, etc.
Branchement dans Ouroboros et ouroboros-rs : [`docs/INTEGRATION.fr.md`](docs/INTEGRATION.fr.md).

## Outils

Les trois outils ne font que lire. Ils sont marqués en lecture seule (`readOnlyHint`).

| Outil | Ce qu'il fait |
| --- | --- |
| `legifrance_search` | Cherche des mots dans un fonds (`fund`, `page`, `page_size`, `date`, `field`, `match`, `sort`, `filters`) et donne une page de résultats avec leurs identifiants |
| `legifrance_get` | Lit un article ou un texte par son identifiant (`LEGIARTI…`, `LEGITEXT…`, `JORFTEXT…`, `JURITEXT…`, `KALITEXT…`…) ; la route dépend du début de l'identifiant |
| `legifrance_call` | Appelle une autre route de l'API avec un corps JSON (listes de codes, tables des matières, versions, suggestions), parmi les routes permises |

## Installation

1. Obtenez les identifiants de l'API.
   1. Créez un compte sur [PISTE](https://piste.gouv.fr).
   2. Acceptez les conditions d'utilisation (CGU) de l'API Légifrance.
   3. Créez une application et donnez-lui l'API Légifrance.
   4. Copiez son `client_id` et son `client_secret` OAuth.
2. Compilez le programme (Rust 1.92 ou plus) :

   ```sh
   cargo install --locked --git https://github.com/wvmscs/legifrance-mcp
   ```

3. Mettez les identifiants dans l'environnement du client MCP, jamais dans un fichier
   d'un dépôt :

   ```sh
   export LEGIFRANCE_CLIENT_ID="…"
   export LEGIFRANCE_CLIENT_SECRET="…"
   ```

   Les espaces et fins de ligne autour des valeurs sont retirés.

4. Vérifiez les identifiants. Le programme obtient un jeton et liste un code. En cas
   d'échec, il affiche la réponse de PISTE :

   ```sh
   legifrance-mcp --check
   ```

## Réglages

Le programme marche sans fichier de réglages. Chaque réglage a une valeur par défaut,
écrite et expliquée dans [`defaults/settings.toml`](defaults/settings.toml)
(`legifrance-mcp --print-settings` l'affiche). Pour changer une valeur, écrivez un fichier
TOML avec seulement cette clé et donnez-le avec `--settings <fichier>`. Exemples :

```toml
# Utiliser le bac à sable de PISTE.
token_url = "https://sandbox-oauth.piste.gouv.fr/api/oauth/token"
api_url = "https://sandbox-api.piste.gouv.fr/dila/legifrance/lf-engine-app"

# Un modèle à petit contexte : réponses plus courtes.
max_answer_chars = 15000
```

Les textes que lit le modèle (consignes, descriptions des outils, messages) sont dans
[`defaults/texts.toml`](defaults/texts.toml). Changez-les de la même façon, avec
`--texts <fichier>`. Aucune compilation n'est nécessaire.

## Limites et licence des données

- PISTE limite le nombre d'appels par seconde, minute et jour pour chaque application.
  Les quotas de votre application sont sur le portail PISTE (Applications, votre
  application, voir les quotas). Quand un quota est épuisé, l'outil dit au modèle
  d'attendre.
- Les données de Légifrance sont sous licence ouverte Etalab 2.0 : citez Légifrance comme
  source, avec la date de la version.
- Le serveur ne garde rien : aucun fichier, aucun cache sur disque. Son journal (sortie
  d'erreur) contient la route, le statut HTTP et la durée de chaque appel, jamais ce qui a
  été demandé ou répondu.

## Développement

```sh
cargo test                          # sans réseau : un faux PISTE sur l'adresse de bouclage
cargo test --test real -- --ignored # avec le réseau et de vrais identifiants
reuse lint
```

Règles pour les contributeurs et les agents : [`AGENTS.fr.md`](AGENTS.fr.md). Fiche
outil : [`docs/tools/legifrance-mcp.md`](docs/tools/legifrance-mcp.md).

## Licence

GPL-3.0-or-later. Voir [`LICENSE`](LICENSE).

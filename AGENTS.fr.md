# Consignes pour les agents (et les contributeurs)

legifrance-mcp : un serveur MCP (stdio, Rust) pour l'API publique Légifrance du portail
PISTE. **Dépôt public.** Version de référence en anglais : [`AGENTS.md`](AGENTS.md).

## Règles

1. **En-tête SPDX dans chaque nouveau fichier** ; un fichier qui ne peut pas en porter va
   dans `REUSE.toml`. `reuse lint` doit passer.
2. **Dépôt public** : aucun secret, clé, identifiant, nom d'hôte ni adresse d'une machine
   réelle, dans le code, les tests, la doc ou les messages de commit. Les tests utilisent
   des valeurs inventées.
3. **Identifiants par l'environnement seulement** (`LEGIFRANCE_CLIENT_ID`,
   `LEGIFRANCE_CLIENT_SECRET`) : jamais dans le code, un fichier de réglages, les tests ou
   les journaux.
4. **Le serveur ne garde rien** : aucun fichier, aucun cache sur disque, aucune ligne de
   journal avec le texte d'une requête ou d'une réponse. Les journaux ne contiennent que
   la route, le statut et la durée.
5. **Les outils ne font que lire.** Un outil qui modifie des données, ou une route hors
   des routes de lecture de l'API, demande d'abord la décision du propriétaire.
6. **Aucune hypothèse en dur sur ce que le projet ne maîtrise pas** (adresses, routes,
   fonds, limites et formats de l'API ; ce que lit un modèle) : c'est un réglage avec sa
   valeur par défaut dans `defaults/settings.toml`, ou le code donne sa source et un test
   échoue quand elle change. Claude Code lance son agent `code-quality` avant chaque push
   de code.
7. **Les textes pour le modèle** (consignes, descriptions d'outils, messages) sont dans
   `defaults/texts.toml`, jamais dans le code Rust.
8. Langue du dépôt : anglais (UK), style STE ; une version française se place à côté
   (`nom.fr.md`).
9. **Les tests tournent sans réseau ni identifiants** (`tests/server.rs` : un faux PISTE
   sur l'adresse de bouclage). Un test avec la vraie API est `#[ignore]`
   (`tests/real.rs`).
10. **Aucun avertissement** : `cargo fmt` et `cargo clippy --all-targets -- -D warnings`
    propres. Rust 1.92 minimum.
11. **Aucun runner hébergé par GitHub.** Un workflow ne tourne que sur le runner
    auto-hébergé du propriétaire, lancé à la main, jamais pour une pull request.
12. La fiche outil [`docs/tools/legifrance-mcp.md`](docs/tools/legifrance-mcp.md) reste
    exacte quand le programme change.

## Commandes

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
reuse lint
```

## Git

Une branche par sujet, pull request vers `main`, ouverte en brouillon. Le propriétaire
fusionne.

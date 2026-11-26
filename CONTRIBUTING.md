# Contribuer à Followgrid

Merci de votre intérêt. Lisez d'abord [`AGENTS.md`](AGENTS.md) et [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## Prérequis

Rust (toolchain épinglée dans `rust-toolchain.toml`), Node.js ≥ 22.12, pnpm, et les prérequis système de Tauri v2.

## Vérifications avant une PR

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p followgrid-protocol export_bindings   # puis vérifier `git diff` sur packages/protocol-ts
pnpm install && pnpm -r typecheck
```

## Règles

- Graphe de crates acyclique : `followgrid-domain` reste sans dépendance OS/UI/DB/réseau.
- Pas de `unwrap()` / `expect()` dans le code des crates bibliothèques.
- Les types de `packages/protocol-ts/src/generated/` sont générés : ne pas les éditer à la main.
- Ne modifiez jamais le Bundle Identifier, le service Keychain ni le schéma `followgrid://`.
- Les contributions sont placées sous licence Apache-2.0.

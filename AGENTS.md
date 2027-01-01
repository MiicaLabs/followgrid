# AGENTS.md — Followgrid

Guide d'ingénierie et conventions techniques destinés aux contributeurs et aux agents IA travaillant sur le dépôt **`followgrid/followgrid`** (licence Apache-2.0).

---

## 1. Identité technique & invariants

Followgrid est un assistant de réunion **local-first** et **sans bot**, construit autour du modèle **Démon Résident (*in-process*) + UI Éphémère**.

| Paramètre | Valeur figée |
| :--- | :--- |
| **Bundle Identifier** | `sh.followgrid.desktop` |
| **Service Keychain OS** | `sh.followgrid.desktop` |
| **Protocole Deep Link** | `followgrid://` |
| **Binaires CLI / Pont** | `followgrid` · `followgrid-nmh` |
| **Répertoire de données** | `~/Library/Application Support/Followgrid` (macOS) · `%LOCALAPPDATA%\Followgrid` (Windows) |

**Ne jamais modifier** le Bundle Identifier, le service Keychain ni le schéma `followgrid://` : ils conditionnent les permissions OS (TCC macOS) et l'accès au trousseau utilisateur.

---

## 2. Architecture & graphe de dépendances

Le workspace est organisé en **7 crates Rust** au graphe de dépendances **strictement acyclique**, accompagnés de packages TypeScript partagés et des applications clientes.

```text
followgrid/
├── Cargo.toml
├── pnpm-workspace.yaml
├── crates/
│   ├── followgrid-domain/     # Entités métier pures, règles, erreurs & traits d'extension (aucune dépendance OS/UI/DB)
│   ├── followgrid-protocol/   # Contrats IPC, événements & enveloppes de sync annotés #[derive(TS)] (ts-rs)
│   ├── followgrid-store/      # Persistance rusqlite (acteur single-writer WAL), FTS5, CAS audio, sync_outbox, passages vectorisés (cosinus en Rust)
│   ├── followgrid-audio/      # Capture Dual-Stream (CoreAudio Tap / WASAPI loopback) & encodage (Opus non lié à ce stade, repli PCM étiqueté)
│   ├── followgrid-ai/         # Traits SttProvider/LlmProvider, vérification des modèles, adaptateurs BYOK (sherpa-onnx lié pour le STT local ; runtime ONNX des embeddings non lié à ce stade)
│   ├── followgrid-os/         # System Tray, raccourcis, Keychain (keyring), Sleep/Wake, réseau TLS entreprise
│   └── followgrid-daemon/     # Orchestration locale, machines à états, serveur MCP & boucle d'événements
├── packages/
│   ├── protocol-ts/           # Types TypeScript générés automatiquement depuis followgrid-protocol (ne pas éditer à la main)
│   ├── editor-core/           # Adaptateur headless ProseMirror / TipTap Core (JSON + export Markdown horodaté)
│   └── design-tokens/         # Tokens CSS (site web) et polices ; le thème de l'app est dans apps/desktop/src/styles.css
├── site/                      # Site et documentation (Astro + Starlight)
└── apps/
    ├── desktop/               # Application Tauri v2 (src-tauri/) + UI SolidJS v2 + ui-sdk
    ├── cli/                   # Binaire `followgrid` (mcp, doctor) & Native Messaging Host `followgrid-nmh`
    └── chrome-ext/            # Extension Chrome compagnon
```

---

## 3. Invariants d'exécution

- **Un seul process écrivain** : l'application desktop est le seul process qui écrit dans SQLite, purge les blobs et exécute l'outbox. `followgrid mcp`, `followgrid doctor` et `followgrid-nmh` sont des clients en lecture seule et ne lancent ni capture, ni purge, ni exécution d'outbox. `--data-dir` change le répertoire de données (tests, profils isolés).
- **Approbation humaine** : seule la source `ApprovalSource::DesktopUi` peut approuver une carte d'action. MCP et les autres clients ne peuvent que proposer.
- **Atomicité** : une carte est approuvée si et seulement si son entrée d'outbox `action_dispatch` existe, créée dans la même transaction.
- **Nouvelle `Command`** : toute nouvelle commande du protocole doit être classée dans `is_allowed` (`apps/desktop/src-tauri/src/commands.rs`) pour chaque fenêtre ; le défaut est le refus.
- **`dispatch_from`** : tout appelant autre que l'UI desktop passe par `DaemonHandle::dispatch_from(ApprovalSource, Command)` avec sa vraie source.
- **Événements par fenêtre** : émettre avec `emit_to` vers la fenêtre concernée. Les transcripts ne doivent jamais atteindre le popover.
- **Local Strict** : tout accès réseau passe par `GuardedTransport`. Un nouvel adaptateur qui contourne ce garde-fou est refusé en revue.
- **Modèles locaux** : aucun modèle n'est chargé sans `VerifiedModel` (SHA-256 et signature Ed25519 d'une clé de confiance).
- **Effacement** : supprimer une réunion supprime ses lignes, ses index et ses blobs audio orphelins ; tout nouveau stockage lié à une réunion doit être couvert par `delete_meeting`.
- **`unsafe`** : interdit par les lints du workspace, sauf le chargement d'extension SQLite dans `followgrid-store` (module `vec`) et les appels CoreAudio et WASAPI de `followgrid-audio` (modules `capture/macos.rs` et `capture/windows.rs`, via `#![allow(unsafe_code)]` limité à chacun de ces fichiers). Chaque bloc `unsafe` y porte un commentaire `// SAFETY:`, le callback IOProc reste temps réel (aucune allocation, aucun verrou, aucun log, aucune E/S) et le thread de lecture WASAPI n'alloue pas à chaque itération.

---

## 4. Contrôles avant commit

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p followgrid-protocol export_bindings && git diff --exit-code packages/protocol-ts
pnpm install --frozen-lockfile && pnpm -r typecheck
```

La CI (`.github/workflows/ci.yml`) rejoue ces contrôles et ajoute `cargo deny check` ainsi qu'un job MSRV (Rust 1.91).

---

## 5. Code de l'interface

Ces règles valent pour le TypeScript et le CSS de `apps/desktop` et de `packages/`.

- **400 lignes au plus par fichier**, commentaires, tests et galerie compris, fichiers générés exclus. C'est un plafond, pas un objectif. `packages/design-tokens/tests/file-length.test.ts` le vérifie ; sa liste d'exceptions ne peut que raccourcir. On découpe par rôle que l'on peut nommer, jamais au milieu d'une logique ni dans un fichier fourre-tout.
- **Simple d'abord (KISS)** : la plateforme et les dépendances installées passent avant du code nouveau. En cas de conflit, cette règle l'emporte.
- **Une règle produit s'écrit une fois (DRY)** : elle se centralise dès son deuxième usage. Du code qui se ressemble mais change pour des raisons différentes reste séparé ; on ne le réunit qu'au troisième usage réel.
- **Rien d'inutilisé (YAGNI)** : pas d'option, de propriété, de variante ni de token sans usage.
- **Cohésion forte, couplage faible** : l'affichage, l'état et ses effets, la logique pure et les styles vivent dans des fichiers distincts ; la logique pure est testée. Un composant ne reçoit que ce qu'il affiche. Les écrans utilisent `components/`, jamais l'inverse, et aucun import ne tourne en rond.

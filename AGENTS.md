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
│   ├── followgrid-store/      # Persistance rusqlite (acteur single-writer WAL), FTS5, sqlite-vec, CAS Opus, sync_outbox
│   ├── followgrid-audio/      # Capture Dual-Stream (CoreAudio Tap / WASAPI loopback) & encodage Opus
│   ├── followgrid-ai/         # Traits SttProvider/LlmProvider, sherpa-onnx, embeddings ONNX (ort), adaptateurs BYOK
│   ├── followgrid-os/         # System Tray, raccourcis, Keychain (keyring), Sleep/Wake, réseau TLS entreprise
│   └── followgrid-daemon/     # Orchestration locale, machines à états, serveur MCP & boucle d'événements
├── packages/
│   ├── protocol-ts/           # Types TypeScript générés automatiquement depuis followgrid-protocol (ne pas éditer à la main)
│   └── editor-core/           # Adaptateur headless ProseMirror / TipTap Core (JSON + export Markdown horodaté)
└── apps/
    ├── desktop/               # Application Tauri v2 (src-tauri/) + UI SolidJS v2 + ui-sdk
    ├── cli/                   # Binaire `followgrid` (mcp, doctor) & Native Messaging Host `followgrid-nmh`
    └── chrome-ext/            # Extension Chrome compagnon

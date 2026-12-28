# Followgrid

> **Gardez vos appels humains. Automatisez la suite, sous votre contrôle.**  
> *Keep calls human. Automate what's next, on your terms.*

**Followgrid** est un assistant de réunion **open source**, **local-first** et **sans bot**. Il capture l'audio directement sur votre poste sans jamais inviter de robot dans vos visioconférences, combine vos notes humaines avec une synthèse structurée, indexe vos échanges en local et prépare des actions vérifiées en un clic vers vos outils (e-mail, gestion de tâches, CRM, webhooks et MCP).

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![Local-First](https://img.shields.io/badge/Architecture-Local--First-orange.svg)](#principes-fondamentaux)
[![Bot-Free](https://img.shields.io/badge/Meeting%20Bot-None%20(Zero%20Bot)-success.svg)](#principes-fondamentaux)

---

## Pourquoi Followgrid ?

* **Zéro bot intrusif :** pas de participant virtuel dans Google Meet, Zoom ou Teams qui perturbe vos clients, candidats ou partenaires.
* **Vos données restent chez vous :** base locale **SQLite WAL**, stockage audio **Opus** sur disque (ou mode **Zéro Audio** supprimant l'enregistrement dès la transcription terminée) et exécution locale possible de la transcription et des embeddings.
* **Notes hybrides, pas un mur de texte :** vous notez l'essentiel sur le vif ; Followgrid relie vos repères aux horodatages audio (`followgrid://`) et structure les décisions et suivis.
* **Actions validées en 1 clic :** aucune action externe (brouillon d'e-mail, tâche, note CRM, webhook) n'est déclenchée sans votre revue explicite.

---

## Principes fondamentaux

1. **Capture Dual-Stream sans bot :** séparation locale de votre microphone et de l'audio système (CoreAudio Tap sur macOS, WASAPI loopback sur Windows).
2. **Confidentialité par conception :** un mode **Local Strict** coupe tout appel réseau sortant ; les clés API (BYOK) et jetons restent dans le trousseau de l'OS (`Keychain` / `Credential Manager`), jamais dans la base de données.
3. **IA modulaire (Local & BYOK) :** transcription locale (`sherpa-onnx` avec détection d'activité vocale Silero VAD) et embeddings locaux ONNX, ou connexion à vos propres fournisseurs (Mistral, endpoints OpenAI-compatibles, etc.).
4. **Démon résident léger + UI réactive :** un Popover Tray instantané pendant l'appel et une fenêtre principale libérée à la fermeture pour préserver la mémoire.

---

## Fonctionnalités clés

* **Popover Tray instantané :** démarrage, pause et arrêt de capture, niveaux micro/système, sans quitter votre appel.
* **Éditeur hybride horodaté :** notes riches structurées (**ProseMirror / TipTap Core**) avec citations audio cliquables (`followgrid://play/<id>?t=<sec>`) et export Markdown propre (compatible Obsidian).
* **Recherche locale hybride :** recherche plein texte (**FTS5**) et sémantique locale (**`sqlite-vec`**) sur l'ensemble de vos réunions.
* **Gestion audio & mode Zéro Audio :** stockage adressé par contenu (**CAS**) en Opus (~10–15 Mo/h), purge automatique LRU configurable ou suppression immédiate post-transcription.
* **Cartes d'actions 1-clic :** préparation et validation humaine d'e-mails de suivi, tâches, notes CRM et webhooks.
* **Serveur MCP local & CLI :** exposez votre mémoire locale à vos outils compatibles Model Context Protocol (`followgrid mcp`) et vérifiez l'état du poste (`followgrid doctor`).
* **Compagnon navigateur :** extension Chrome communicant en local via Native Messaging (`followgrid-nmh`).

---

## Architecture du workspace

Construit en **Rust + Tauri v2** pour le cœur et le démon local, **SolidJS v2 + `ui-sdk`** pour l'interface, **ProseMirror / TipTap Core** pour l'éditeur et **`ts-rs`** pour le partage strict des contrats de types.

```text
followgrid/
├── Cargo.toml                  # Workspace Rust
├── pnpm-workspace.yaml         # Workspace TypeScript / SolidJS v2
├── crates/
│   ├── followgrid-domain/      # Entités métier pures, règles & traits d'extension
│   ├── followgrid-protocol/    # Contrats IPC, événements & sync annotés #[derive(TS)] (ts-rs)
│   ├── followgrid-store/       # rusqlite (acteur single-writer WAL), FTS5, sqlite-vec, CAS Opus, sync_outbox
│   ├── followgrid-audio/       # Capture Dual-Stream (CoreAudio Tap / WASAPI) & encodage Opus
│   ├── followgrid-ai/          # Traits SttProvider/LlmProvider, sherpa-onnx, embeddings ONNX (ort), BYOK
│   ├── followgrid-os/          # System Tray, raccourcis, Keychain, Sleep/Wake, TLS système
│   └── followgrid-daemon/      # Orchestration locale, machines à états & serveur MCP
├── packages/
│   ├── protocol-ts/            # Types TypeScript générés automatiquement par ts-rs
│   ├── editor-core/            # Adaptateur headless ProseMirror / TipTap Core
│   └── design-tokens/          # Tokens CSS partagés (couleurs, typo, formes, thème ui-sdk)
├── site/                       # Site et documentation (Astro + Starlight)
└── apps/
    ├── desktop/                # Application Tauri v2 + UI SolidJS v2 + ui-sdk
    ├── cli/                    # Binaire `followgrid` (doctor, mcp) & pont `followgrid-nmh`
    └── chrome-ext/             # Extension Chrome compagnon
```

---

## Conventions techniques

| Paramètre | Valeur | Rôle |
| :--- | :--- | :--- |
| **Bundle Identifier** | `sh.followgrid.desktop` | Identifiant applicatif macOS / Windows et permissions OS |
| **Service Keychain** | `sh.followgrid.desktop` | Stockage natif des clés BYOK et jetons |
| **Deep Link Scheme** | `followgrid://` | Lecture directe d'un passage horodaté (`followgrid://play/<id>?t=<sec>`) |
| **CLI & Native Messaging** | `followgrid` · `followgrid-nmh` | Commandes terminal, serveur MCP et pont Chrome |
| **Répertoire de données** | `~/Library/Application Support/Followgrid` (macOS)<br>`%LOCALAPPDATA%\Followgrid` (Windows) | Base `followgrid.db` (SQLite WAL) et blobs `blobs/sha256/` |

---

## Démarrage rapide (développement)

### Prérequis
* **Rust** (via `rustup`) et **Cargo**
* **Node.js** et **pnpm**
* Dépendances système requises par **Tauri v2** pour macOS ou Windows

### Installer et lancer

```bash
git clone [https://github.com/followgrid/followgrid.git](https://github.com/followgrid/followgrid.git)
cd followgrid

# Installer les dépendances frontend
pnpm install

# Vérifier le workspace Rust
cargo check --workspace

# Lancer l'application desktop Tauri v2 en développement
pnpm --filter desktop tauri dev
```

### Commandes utiles

```bash
# Vérifier les permissions audio, le stockage et la configuration locale
cargo run -p followgrid-cli -- doctor

# Démarrer le serveur MCP local
cargo run -p followgrid-cli -- mcp

# Régénérer les types TypeScript depuis followgrid-protocol (ts-rs)
cargo test -p followgrid-protocol export_bindings

# Suite complète de vérifications
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm -r typecheck
```

### Catalogue de modèles

Le catalogue des modèles installables est `crates/followgrid-ai/src/catalog.json` : chaque entrée épingle ses fichiers à un commit amont (taille, SHA-256, URL) et porte la signature Ed25519 de son manifeste, vérifiée contre la clé publique de `TrustAnchor::production()`. La clé privée reste hors du dépôt. Après toute modification d'une entrée, régénérer les signatures :

```bash
FOLLOWGRID_MODEL_SIGNING_KEY=$(openssl pkey -in key.pem -outform DER | tail -c 32 | xxd -p -c 64) \
  cargo run -p followgrid-ai --example sign_catalog
```

Les modèles ne se téléchargent jamais d'eux-mêmes : l'utilisateur les installe depuis l'application, qui les place dans `<modèles>/<id>/` et les vérifie (taille, SHA-256, signature) avant de les charger.

Les licences et attributions des modèles sont dans [NOTICE](NOTICE).

---

## Sécurité et vie privée

* **Aucune exfiltration silencieuse :** aucune donnée audio, transcription ou note ne quitte votre poste sans configuration ou validation explicite.
* **Secrets hors base de données :** les clés API et jetons sont délégués au trousseau natif de l'OS (`keyring`).
* **Intégrité des modèles locaux :** les modèles téléchargés sont vérifiés par empreinte **SHA-256** et signature **Ed25519** avant chargement.
* **Signaler une vulnérabilité :** ne pas ouvrir d'issue publique ; consulter [SECURITY.md](SECURITY.md) ou utiliser l'onglet *Security* du dépôt pour un signalement privé.

---

## Contribuer

Les contributions sont les bienvenues. Avant d'ouvrir une Pull Request, consultez [`AGENTS.md`](AGENTS.md) pour les règles d'architecture du workspace, les conventions Rust / SolidJS v2 et la liste des contrôles CI requis.

---

## Licence

Distribué sous licence **Apache-2.0**. Voir le fichier [LICENSE](LICENSE) pour le texte complet.

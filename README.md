# Followgrid

> **Gardez vos appels humains. Automatisez la suite, sous votre contrôle.**  
> *Keep calls human. Automate what's next, on your terms.*

**Followgrid** est un assistant de réunion open source pour Mac. Il enregistre l'appel directement sur votre ordinateur, sans inviter de bot, le transcrit et rédige un compte rendu relié à l'audio.

[![Licence : Apache-2.0](https://img.shields.io/badge/Licence-Apache--2.0-blue.svg)](LICENSE)

![La page d'accueil de Followgrid, avec la dernière réunion et le bouton Enregistrer](docs/images/accueil.png)

## Installer

Il faut un Mac à puce Apple et macOS 14.2 ou plus récent.

```bash
brew trust --cask miicalabs/tap/followgrid
brew install --cask miicalabs/tap/followgrid
```

Vous pouvez aussi télécharger le `.dmg` de la [dernière version](https://github.com/MiicaLabs/followgrid/releases/latest). L'application n'est pas encore notarisée par Apple : le [guide d'installation](site/src/content/docs/docs/premiers-pas.mdx) explique comment l'ouvrir la première fois.

## Ce que fait Followgrid

### Enregistrer sans bot

Votre micro et le son de l'appel sont captés à part, avec n'importe quel outil de visioconférence. Personne d'autre ne rejoint l'appel. L'enregistrement démarre dans la fenêtre, dans la barre des menus ou avec `⌥⌘R`.

![Le premier lancement : deux autorisations et un test du son](docs/images/premier-lancement.png)

### Lire un compte rendu qui cite ses sources

Décisions, prochaines étapes et questions ouvertes renvoient chacune au moment de l'appel d'où elles viennent. Un clic lance l'audio à cet endroit. Vos notes restent telles que vous les avez écrites.

![La page d'une réunion : qui a parlé quand, le compte rendu et ses horodatages](docs/images/compte-rendu.png)

### Retrouver ce qui a été dit

La transcription distingue votre voix de celles de l'appel. La recherche couvre les titres, les notes et les transcriptions, hors connexion, et aussi par le sens avec un modèle à télécharger.

![La transcription d'une réunion, réplique par réplique](docs/images/transcription.png)

### Exporter

En PDF, en Word ou en Markdown, avec un aperçu. L'export se fait sur votre Mac.

![La fenêtre d'export et son aperçu](docs/images/export.png)

### Choisir où passent vos réunions

Par défaut, la transcription se fait sur votre Mac et rien n'est envoyé. Vous pouvez choisir un fournisseur (Mistral, Scaleway, OVHcloud, OpenAI, Groq, Google Gemini, Claude ou toute API compatible OpenAI) avec votre propre clé, conservée dans le trousseau de macOS. Le mode **Local Strict** bloque les fournisseurs cloud.

![Les réglages IA montrent où passe chaque étape d'une réunion](docs/images/reglages-ia.png)

Le compte rendu demande un fournisseur, ou un serveur de modèles sur votre Mac comme Ollama.

La [documentation](site/src/content/docs/docs/index.mdx) détaille chaque fonction, et le [journal des versions](CHANGELOG.md) liste les limites connues. Les réunions de ces captures sont fictives.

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
│   ├── followgrid-store/       # rusqlite (acteur single-writer WAL), FTS5, stockage audio par empreinte, sync_outbox
│   ├── followgrid-audio/       # Capture du micro et du son de l'appel (CoreAudio Tap / WASAPI)
│   ├── followgrid-ai/          # Traits SttProvider/LlmProvider, sherpa-onnx, embeddings ONNX (ort), BYOK
│   ├── followgrid-os/          # System Tray, raccourcis, Keychain, Sleep/Wake, TLS système
│   └── followgrid-daemon/      # Orchestration locale, machines à états & serveur MCP
├── packages/
│   ├── protocol-ts/            # Types TypeScript générés automatiquement par ts-rs
│   ├── editor-core/            # Adaptateur headless ProseMirror / TipTap Core
│   └── design-tokens/          # Tokens CSS du site et polices partagées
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
git clone https://github.com/MiicaLabs/followgrid.git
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

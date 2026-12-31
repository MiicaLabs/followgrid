# Architecture

Followgrid suit le modèle **démon résident (in-process) + UI éphémère** : le cœur (capture, stockage, IA, orchestration) vit dans le processus Tauri, les fenêtres sont jetables.

## Identifiants figés

| Paramètre | Valeur |
| :--- | :--- |
| Bundle Identifier | `sh.followgrid.desktop` |
| Service Keychain | `sh.followgrid.desktop` |
| Deep link | `followgrid://` |
| Binaires | `followgrid`, `followgrid-nmh` |
| Données | `~/Library/Application Support/Followgrid` (macOS), `%LOCALAPPDATA%\Followgrid` (Windows) |

## Crates

```text
followgrid-domain      entités, erreurs, traits injectables (aucune dépendance OS/UI/DB/réseau)
followgrid-protocol    contrats IPC/événements/sync, types TypeScript via ts-rs
followgrid-store       rusqlite (acteur single-writer, WAL), FTS5, CAS disque, sync_outbox
followgrid-audio       capture Dual-Stream, ring buffers lock-free, encodage Opus
followgrid-ai          STT/embeddings/LLM (local + BYOK), routeur Local Strict, vérification des modèles
followgrid-os          Keychain, TLS système, Sleep/Wake, permissions, chemins applicatifs
followgrid-daemon      orchestration, boucle d'événements, serveur MCP local
```

`followgrid-store`, `-audio`, `-ai` et `-os` ne dépendent jamais les uns des autres : ils implémentent les traits de `followgrid-domain` et sont assemblés dans `followgrid-daemon`. `followgrid-protocol` ne dépend que de `followgrid-domain`.

## Packages et applications

- `packages/protocol-ts` : types générés depuis `followgrid-protocol` (`cargo test -p followgrid-protocol export_bindings`).
- `packages/editor-core` : adaptateur headless ProseMirror / TipTap Core.
- `packages/design-tokens` : tokens CSS du site et polices communes. Le thème de l'application de bureau (Tailwind v4 et mapping vers ui-sdk) tient dans `apps/desktop/src/styles.css`.
- `apps/desktop` : coquille Tauri v2 fine + UI SolidJS v2 (entrées `popover` et `main`).
- `apps/cli` : `followgrid` (`doctor`, `mcp`) et `followgrid-nmh` (Native Messaging Host).
- `apps/chrome-ext` : extension Manifest V3.

## Principes

- **Single-writer SQLite** : toutes les écritures passent par un thread dédié (WAL, `foreign_keys = ON`, garde `user_version` anti-downgrade, `wal_checkpoint(TRUNCATE)` à l'arrêt).
- **Audio temps réel** : les callbacks OS n'allouent pas, ne verrouillent pas, n'écrivent pas sur disque ; ils alimentent des ring buffers lock-free.
- **CAS audio** : `blobs/sha256/<prefix>/<hash>`, écriture atomique (`.tmp` sur le même volume, `sync_all`, rename avec nouvelles tentatives).
- **Humain dans la boucle** : une carte d'action ne peut être approuvée que depuis l'interface desktop ; MCP ne fait que proposer.
- **Local Strict** : le routeur réseau interne refuse tout appel sortant quand le mode est actif.
- **Tauri ACL v2** : une capability par fenêtre (`popover`, `main`), CSP stricte.

# Followgrid

> **Gardez vos appels humains. Automatisez la suite, sous votre contrôle.**  
> *Keep calls human. Automate what's next, on your terms.*

**Followgrid** est un assistant de réunion **open-core**, **local-first** et **sans bot**, conçu en **Rust + Tauri v2** avec une interface **React**. Il capture l'audio localement sans jamais inviter de bot intrusif dans vos visioconférences, croise vos repères humains avec une synthèse structurée, indexe vos échanges en local et prépare des actions vérifiées en un clic vers vos outils métier (CRM, e-mail, gestion de tâches, webhooks et MCP).

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![Built with Rust & Tauri v2](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-Local--First-orange.svg)](https://v2.tauri.app/)
[![Bot-Free](https://img.shields.io/badge/Meeting%20Bot-None%20(Zero%20Bot)-success.svg)](#principes-fondamentaux)

---

## Pourquoi Followgrid ?

Les assistants de réunion cloud posent un dilemme durable : **commodité** ou **maîtrise des données et de la relation**.

* **Les bots de réunion perturbent l'échange :** rejoindre un appel sous le nom d'un robot crée de la méfiance chez les clients, candidats ou partenaires et peut déclencher des blocages côté réunion.
* **Le tout-cloud centralise des échanges sensibles :** conversations commerciales, revues produit, entretiens RH ou décisions stratégiques quittent votre poste sans gouvernance fine.
* **Les résumés génériques noient l'essentiel :** un mur de texte ne remplace ni vos repères pris sur le vif, ni l'exécution concrète qui suit l'appel.

**Followgrid** renverse la logique : **capture locale sans bot**, **notes hybrides** (vos repères + la structure IA), **recherche locale instantanée** et **exécution validée par l'humain**.

---

## Principes fondamentaux

1. **Zéro bot, 100 % discret :** capture Dual-Stream (microphone + audio système via CoreAudio Tap sur macOS et WASAPI loopback sur Windows) sans participant virtuel dans la visio.
2. **Local-first & souverain :** les données vivent d'abord sur votre machine dans une base **SQLite WAL** et un stockage adressé par contenu (**CAS** en Opus), avec des options d'hébergement / gouvernance d'équipe maîtrisées (BYOK ou Cloud UE).
3. **Notes hybrides :** vous gardez la main sur ce qui compte pendant l'échange ; l'IA structure, relie aux horodatages et propose des suites claires sans effacer votre voix.
4. **Actions vérifiées en 1 clic :** aucune action externe (envoi d'e-mail, création de tâche, mise à jour CRM, webhook) ne part à l'aveugle sans revue et validation explicite.
5. **Architecture modulaire & pérenne :** séparation nette des responsabilités, graphe de dépendances acyclique, typage partagé et garde-fous qualité automatisés dès le jour 1.

---

## Fonctionnalités clés

* **Capture Dual-Stream sans bot :** séparation propre entre votre voix et celle des interlocuteurs, avec contrôle rapide depuis le **Popover Tray**.
* **Notes hybrides horodatées :** mêlez notes rapides humaines, marqueurs de moments clés et synthèses structurées reliées à l'audio (`followgrid://`).
* **Recherche locale hybride :** retrouvez un mot exact, un nom, une décision ou un sujet proche grâce à **SQLite WAL + FTS5** et recherche vectorielle locale (**`sqlite-vec`**).
* **Cartes d'actions 1-clic :** générez et validez des brouillons d'e-mails, tâches (ex. Linear), fiches/notes CRM (ex. HubSpot) ou déclencheurs webhook.
* **Serveur MCP local (`followgrid mcp`) :** exposez votre mémoire de réunions et vos actions contrôlées à vos agents et environnements compatibles Model Context Protocol.
* **Compagnon navigateur & CLI :** extension Chrome pour le contexte visio/métier et CLI (`followgrid`, `followgrid-nmh`) pour l'automatisation et le diagnostic (`followgrid doctor`).

---

## Architecture du workspace

Followgrid est structuré autour d'un modèle **Dual-Repo** :
* **Dépôt public (Open Source — Apache-2.0) :** client local-first, moteur audio, stockage local, serveur MCP, CLI et surfaces compagnon.
* **Dépôt privé (Open-Core — Source-Available) :** services d'équipe, gouvernance centralisée, politiques organisationnelles, connecteurs managés et fonctions collaboratives avancées.

### Organisation modulaire

```text
followgrid/
├── Cargo.toml
├── crates/
│   ├── followgrid-domain/     # Entités métier, règles et traits injectables
│   ├── followgrid-protocol/   # Contrats IPC / événements & types partagés (ts-rs)
│   ├── followgrid-store/      # Persistance SQLite WAL, FTS5, sqlite-vec, CAS & outbox
│   ├── followgrid-audio/      # Capture Dual-Stream (CoreAudio Tap / WASAPI) & encodage
│   ├── followgrid-ai/         # Transcription, structuration, embeddings & actions
│   ├── followgrid-os/         # Tray, raccourcis, Keychain, deep links & intégrations OS
│   └── followgrid-daemon/     # Orchestration locale, boucle d'événements & serveur MCP
└── apps/
    ├── desktop/               # Application Tauri v2 + UI React (Popover & vue post-appel)
    ├── cli/                   # Binaire CLI (`followgrid` & diagnostic)
    ├── web-ui/                # Interface web locale / compagnon
    └── chrome-ext/            # Extension Chrome + pont Native Messaging (`followgrid-nmh`)

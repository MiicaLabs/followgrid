# Politique de sécurité

## Signaler une vulnérabilité

N'ouvrez **pas** d'issue publique. Utilisez l'onglet *Security* du dépôt GitHub (signalement privé / *Private vulnerability reporting*) en décrivant :

- le composant concerné et sa version ;
- les étapes de reproduction ;
- l'impact estimé.

Nous accusons réception sous 5 jours ouvrés et visons un correctif ou un plan de mitigation sous 90 jours.

## Périmètre

Le client local (crates Rust, application desktop, CLI, pont Native Messaging, extension Chrome).

## Principes

- Secrets (clés API, jetons) uniquement dans le trousseau de l'OS (service `sh.followgrid.desktop`), jamais en base ni dans des fichiers.
- Aucune télémétrie activée par défaut.
- Mode *Local Strict* : aucun appel réseau sortant lorsqu'il est actif.
- Modèles locaux vérifiés par SHA-256 et signature Ed25519 avant chargement.

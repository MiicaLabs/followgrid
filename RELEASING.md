# Publier une version

Un tag `vX.Y.Z` posé sur `main` lance `.github/workflows/release.yml` : contrôles de la CI, construction du `.dmg`, release GitHub, puis mise à jour du cask dans `MiicaLabs/homebrew-tap`. Les PR ne construisent ni `.dmg` ni cask.

## Une seule fois

Ajouter au dépôt le secret `HOMEBREW_TAP_TOKEN` : un jeton GitHub limité à `MiicaLabs/homebrew-tap`, avec la permission *Contents: read and write*.

## À chaque version

1. Dans une PR, mettre le même numéro dans `Cargo.toml`, `apps/desktop/package.json` et `apps/desktop/src-tauri/tauri.conf.json`, puis ajouter la section `## [X.Y.Z]` à `CHANGELOG.md`. Cette section devient le texte de la release.
2. Fusionner la PR et attendre une CI verte sur `main`.
3. Pour un essai sans rien publier : Actions > release > Run workflow. Le `.dmg` reste dans les artefacts de l'exécution.
4. Poser le tag :

   ```bash
   git switch main && git pull
   git tag v0.1.0 && git push origin v0.1.0
   ```

5. Vérifier la release, puis installer avec `brew install --cask miicalabs/tap/followgrid` et lancer un enregistrement.
6. Fusionner les changements du site après la release : ils partent en ligne dès leur arrivée sur `main` (voir `site/README.md`), et ses boutons et son guide pointent vers elle.

Si une tâche échoue avant la release, rien n'est publié : corriger sur `main`, supprimer le tag et le reposer. Si seul le cask échoue, relancer la tâche `homebrew`.

## Signature

L'application est signée *ad hoc*, sans certificat Apple et sans notarisation. Son identité change donc à chaque version, et macOS redemande les autorisations et l'accès au trousseau après une mise à jour. Un certificat *Developer ID* réglerait ces deux points.

## Bibliothèque native

`scripts/build-release.sh` vérifie l'empreinte SHA-256 de l'archive sherpa-onnx. Quand la version de la crate change, calculer la nouvelle empreinte et la comparer à celle que GitHub affiche sur la release de sherpa-onnx.

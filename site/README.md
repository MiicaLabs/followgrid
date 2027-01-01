# Site

Site de Followgrid : page d'accueil et documentation, avec Astro et Starlight.

```bash
pnpm install     # depuis la racine du dépôt
pnpm dev         # http://localhost:4321
pnpm build       # sortie dans dist/
pnpm preview
pnpm typecheck   # types (astro check)
```

`@followgrid/design-tokens` vient de `packages/design-tokens`, dans le même workspace pnpm. Les autres commandes se lancent depuis `site/`.

## Routes

| Route | Source |
| :--- | :--- |
| `/` | `src/layouts/Landing.astro` (français, source unique) |
| `/en/` | la même page, traduite par `src/middleware.ts` |
| `/docs/` | `src/content/docs/docs/` (Starlight, français) |
| `/en/docs/` | `src/content/docs/en/docs/` (Starlight, anglais) |

## Structure

```text
astro.config.ts            Starlight, locales, thème clair forcé
src/layouts/Landing.astro  Page d'accueil en français
src/middleware.ts          Sert /en/ en traduisant la page française
src/i18n/
  en.ts                    Traductions anglaises, indexées par la phrase française
  localize.ts              Traduction du HTML nœud de texte par nœud de texte
src/scripts/landing.ts     Menu, sources du compte rendu, copie de la commande
src/styles/
  landing.css              Styles de la page d'accueil
  starlight.css            Variables Starlight branchées sur les tokens
src/components/starlight/  Remplacements Starlight (thème clair forcé, sans sélecteur)
src/content/docs/          Pages de documentation (MDX)
public/favicon.svg
```

## Design system

- Couleurs, typographie, espacements, rayons, ombres et polices viennent de `@followgrid/design-tokens`. Pour changer un token, modifiez `packages/design-tokens`, jamais ici.
- Le site est en thème clair uniquement, documentation comprise.
- Le bleu (`--color-audio-me`) et l'orange (`--color-audio-system`) restent réservés aux voix et à la sphère. Liens, boutons et états actifs sont en encre.

## Page d'accueil

- Les écrans viennent de `docs/images/`, comme ceux du README du dépôt. Le build en tire des versions légères pour chaque taille d'écran.
- Les choix « où passent vos réunions » et « écrans de l'application » sont des boutons radio, en CSS. Le reste de la page se lit aussi sans JavaScript.
- Avec `prefers-reduced-motion`, rien ne bouge.
- `compressHTML` est désactivé : la compression supprime les espaces autour des liens en ligne.

## Bilingue FR / EN

- `Landing.astro` reste en français. Pour `/en/`, chaque texte et chaque `aria-label`, `alt`, `title`, `placeholder` ou meta de description est cherché dans `src/i18n/en.ts`, avec la phrase française (espaces normalisés) comme clé. Les liens `/docs` deviennent `/en/docs`.
- Le build échoue en listant les phrases françaises sans traduction ; en dev, elles s'affichent en avertissement. Les textes identiques dans les deux langues vont dans `keep`.
- La documentation est traduite par Starlight : une page par langue sous `src/content/docs/`.

## Mise en ligne

Le site est statique et va sur Cloudflare Pages. Réglages du projet, relié au dépôt GitHub :

| Réglage | Valeur |
| :--- | :--- |
| Branche de production | `main` |
| Préréglage de framework | aucun |
| Répertoire racine | vide (la racine du dépôt) |
| Commande de build | `pnpm --filter followgrid-site build` |
| Répertoire de sortie | `site/dist` |
| Variable `PNPM_VERSION` | la version de `packageManager` dans `package.json` |
| Chemins surveillés | `site/*`, `packages/design-tokens/*`, `docs/images/*`, `pnpm-lock.yaml` |

Dans GitHub, l'application « Cloudflare Workers and Pages » doit avoir accès au dépôt. Sans cet accès, le premier déploiement réussit, mais les fusions suivantes ne republient pas le site.

Le répertoire racine reste vide, car le site utilise `packages/design-tokens` et `docs/images/`. Le site est publié sur `https://followgrid.pages.dev`. Pour un domaine personnalisé, ajoutez-le dans « Custom domains », puis mettez la même adresse dans `site` (`site/astro.config.ts`).

Chaque fusion dans `main` qui touche ces chemins remet le site en ligne. Ne fusionnez donc les textes d'une nouvelle version qu'après sa publication.

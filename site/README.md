# followgrid-site

Site de Followgrid : page d'accueil et documentation, avec Astro et Starlight. Dépôt privé.

```bash
pnpm install
pnpm dev         # http://localhost:4321
pnpm build       # sortie dans dist/
pnpm preview
pnpm check       # types (astro check)
```

`@followgrid/design-tokens` est lié depuis le dépôt public voisin (`link:../followgrid/packages/design-tokens`). Clonez `followgrid/` à côté de ce dépôt et lancez-y `pnpm install`.

## Routes

| Route | Source |
| :--- | :--- |
| `/` | `src/layouts/Landing.astro` (français, source unique) |
| `/en/` | la même page, traduite par `src/middleware.ts` |
| `/docs/` | `src/content/docs/docs/` (Starlight, français) |
| `/en/docs/` | `src/content/docs/en/docs/` (Starlight, anglais) |

## Structure

```text
astro.config.ts            Starlight, locales, thème clair forcé, contrôle de la liste d'attente
src/layouts/Landing.astro  Page d'accueil en français, sprite d'icônes SVG
src/middleware.ts          Sert /en/ en traduisant la page française
src/i18n/
  en.ts                    Traductions anglaises, indexées par la phrase française
  localize.ts              Traduction du HTML nœud de texte par nœud de texte
src/scripts/               Animations et interactions de la page d'accueil (TypeScript, GSAP, Lenis)
src/styles/
  base.css, sections.css, mockups.css   Styles de la page d'accueil
  starlight.css            Variables Starlight branchées sur les tokens
src/components/starlight/  Remplacements Starlight (thème clair forcé, sans sélecteur)
src/content/docs/          Pages de documentation (MDX)
public/favicon.svg
```

## Design system

- Couleurs, typographie, espacements, rayons, ombres et polices viennent de `@followgrid/design-tokens`. Pour changer un token, modifiez le paquet dans `followgrid/`, jamais ici.
- Le site est en thème clair uniquement, documentation comprise : `dark.css` n'est pas importé.
- Le violet (`--color-violet-spark`) et l'orange (`--color-ember-orange`) restent réservés aux visuels audio. Dans Starlight, liens et états actifs sont en encre.

## Page d'accueil

- Les animations passent par `gsap.matchMedia()` : `MQ.desktop` (épinglage, scrub), `MQ.compact` (révélations simples), `MQ.reduce` (états finaux, sans mouvement).
- Sans JavaScript ou avec `prefers-reduced-motion`, tout le contenu reste lisible : seuls les éléments `[data-intro]` sont masqués avant l'intro, avec un filet de sécurité de 4 s dans `Landing.astro`.
- `compressHTML` est désactivé : la compression supprime les espaces autour des liens en ligne.
- Les liens de téléchargement pointent vers la dernière release GitHub en attendant les URLs définitives.

## Bilingue FR / EN

- `Landing.astro` reste en français. Pour `/en/`, chaque texte et chaque `aria-label`, `alt`, `title`, `placeholder` ou meta de description est cherché dans `src/i18n/en.ts`, avec la phrase française (espaces normalisés) comme clé. Les liens `/docs` deviennent `/en/docs`.
- Le build échoue en listant les phrases françaises sans traduction ; en dev, elles s'affichent en avertissement. Les textes identiques dans les deux langues vont dans `keep`.
- Les textes écrits par le JS sont dans chaque module, sous la forme `pick({ fr, en })`.
- La documentation est traduite par Starlight : une page par langue sous `src/content/docs/`.

## Liste d'attente Followgrid Cloud

Le formulaire envoie `{ email, lang, source: 'landing' }` en JSON (POST) à l'adresse définie par `PUBLIC_WAITLIST_ENDPOINT` (voir `.env.example`) :

```bash
PUBLIC_WAITLIST_ENDPOINT=https://exemple.com/api/waitlist pnpm build
```

Sans cette variable, le formulaire affiche la confirmation mais l'adresse n'est envoyée nulle part ; le build l'annonce par un avertissement. À brancher avant toute mise en ligne.

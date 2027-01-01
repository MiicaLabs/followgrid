import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// Landing page at / and /en/, docs at /docs/ and /en/docs/.
export default defineConfig({
  site: 'https://followgrid.pages.dev',
  // Keep the landing page's whitespace: compression drops the spaces around inline links.
  compressHTML: false,
  // In dev, the tokens package and its fonts are served from the workspace root.
  vite: { server: { fs: { allow: ['..'] } } },
  integrations: [
    starlight({
      title: 'Followgrid',
      favicon: '/favicon.svg',
      defaultLocale: 'root',
      locales: {
        root: { label: 'Français', lang: 'fr' },
        en: { label: 'English', lang: 'en' },
      },
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/MiicaLabs/followgrid' }],
      sidebar: [{ label: 'Documentation', translations: { en: 'Documentation' }, items: [{ autogenerate: { directory: 'docs' } }] }],
      customCss: ['./src/styles/starlight.css'],
      // The site is light-only, like the landing page.
      components: {
        ThemeProvider: './src/components/starlight/ThemeProvider.astro',
        ThemeSelect: './src/components/starlight/ThemeSelect.astro',
      },
    }),
  ],
});

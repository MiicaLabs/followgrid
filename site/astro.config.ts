import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// Reads the env Vite resolved, .env files included. Astro builds twice (server, client): warn once.
let warned = false;
const waitlistCheck = () => ({
  name: 'followgrid-waitlist-check',
  apply: 'build' as const,
  configResolved({ env, logger }: { env: Record<string, unknown>; logger: { warn(message: string): void } }) {
    if (env.PUBLIC_WAITLIST_ENDPOINT || warned) return;
    warned = true;
    logger.warn('PUBLIC_WAITLIST_ENDPOINT is not set: Cloud waitlist sign-ups will not be sent anywhere.');
  },
});

// Landing page at / and /en/, docs at /docs/ and /en/docs/.
export default defineConfig({
  site: 'https://followgrid.sh',
  // Keep the landing page's whitespace: compression drops the spaces around inline links.
  compressHTML: false,
  // In dev, the linked tokens package serves its fonts from the followgrid checkout.
  vite: { server: { fs: { allow: ['.', '../followgrid'] } }, plugins: [waitlistCheck()] },
  integrations: [
    starlight({
      title: 'Followgrid',
      favicon: '/favicon.svg',
      defaultLocale: 'root',
      locales: {
        root: { label: 'Français', lang: 'fr' },
        en: { label: 'English', lang: 'en' },
      },
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/followgrid/followgrid' }],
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

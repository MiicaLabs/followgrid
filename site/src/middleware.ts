// Serves /en/ as the English translation of the French landing page (see src/i18n/localize.ts).
// The docs are translated by Starlight and never pass through here.
import { defineMiddleware } from 'astro:middleware';
import { localize, type Locale } from './i18n/localize.ts';
import { strings, keep } from './i18n/en.ts';

const EN: Locale = { lang: 'en', strings, keep };

export const onRequest = defineMiddleware(async (context, next) => {
  const response = await next();
  if (context.url.pathname !== '/en/' && context.url.pathname !== '/en') return response;

  const { html, missing } = localize(await response.text(), EN);
  if (missing.length) {
    const message = `Missing English copy in src/i18n/en.ts:\n  ${missing.join('\n  ')}`;
    if (import.meta.env.DEV) console.warn(message);
    else throw new Error(message);
  }
  return new Response(html, { status: response.status, headers: response.headers });
});

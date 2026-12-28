// Copy written by scripts at runtime. Page copy is translated at build time (see src/middleware.ts).
export type Lang = 'fr' | 'en';
export const LANG: Lang = document.documentElement.lang === 'en' ? 'en' : 'fr';

/** Picks the current language's entry from `{ fr, en }`. */
export const pick = <T>(copy: Record<Lang, T>): T => copy[LANG];

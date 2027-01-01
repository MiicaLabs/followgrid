/// <reference path="../.astro/types.d.ts" />

interface ImportMetaEnv {
  readonly PUBLIC_WAITLIST_ENDPOINT?: string;
}

interface Navigator {
  /** Chromium only. */
  readonly userAgentData?: { readonly platform: string };
}

interface Window {
  /** Set by main.ts once the page's motion is initialised. */
  __followgridReady?: boolean;
}

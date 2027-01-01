import { gsap, ScrollTrigger, initSmoothScroll } from './motion.ts';
import { initHero } from './hero.ts';
import { initScrollytelling } from './scrollytelling.ts';
import { initInteractions } from './interactions.ts';

const mm = gsap.matchMedia();
const lenis = initSmoothScroll();
const ui = initInteractions({ mm, lenis });

// Split text measures lines, so wait for the web fonts (bounded, never blocks long).
const fontsReady = Promise.race([
  document.fonts?.ready ?? Promise.resolve(),
  new Promise((resolve) => setTimeout(resolve, 900)),
]);

fontsReady.then(() => {
  initHero(mm);
  initScrollytelling(mm, ui);
  // Triggers were created by feature, not strictly by position: refresh them top to bottom
  // so the pinned sections' spacing is accounted for everywhere below them.
  ScrollTrigger.sort();
  ScrollTrigger.refresh();
  window.__followgridReady = true;
});

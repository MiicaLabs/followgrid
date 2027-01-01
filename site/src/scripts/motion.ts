// Shared animation setup: plugins, media queries and smooth scrolling.
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { SplitText } from 'gsap/SplitText';
import { ScrambleTextPlugin } from 'gsap/ScrambleTextPlugin';
import Lenis from 'lenis';

gsap.registerPlugin(ScrollTrigger, SplitText, ScrambleTextPlugin);

// Keep the 960px breakpoint in sync with sections.css.
export const MQ = {
  motion: '(prefers-reduced-motion: no-preference)',
  reduce: '(prefers-reduced-motion: reduce)',
  desktop: '(min-width: 960px) and (prefers-reduced-motion: no-preference)',
  compact: '(max-width: 959px) and (prefers-reduced-motion: no-preference)',
  finePointer: '(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)',
};

export const prefersReducedMotion = () => window.matchMedia(MQ.reduce).matches;

export const NAV_OFFSET = 64;

export type MediaScope = gsap.MatchMedia;

export function initSmoothScroll(): Lenis | null {
  if (prefersReducedMotion()) return null;

  const lenis = new Lenis({ lerp: 0.1, anchors: { offset: -NAV_OFFSET } });
  lenis.on('scroll', ScrollTrigger.update);
  gsap.ticker.add((time) => lenis.raf(time * 1000));
  gsap.ticker.lagSmoothing(0);
  return lenis;
}

/** Calls `onChange(isVisible)` as `el` enters or leaves the viewport; returns a disconnect function. */
export function whileVisible(el: Element, onChange: (visible: boolean) => void, rootMargin = '120px') {
  const io = new IntersectionObserver(([entry]) => onChange(entry.isIntersecting), { rootMargin });
  io.observe(el);
  return () => io.disconnect();
}

/** Plays looping animations only while `trigger` is in the viewport. */
export function playWhileVisible(trigger: gsap.DOMTarget, animations: gsap.core.Animation[]) {
  animations.forEach((a) => a.pause());
  return ScrollTrigger.create({
    trigger,
    start: 'top bottom',
    end: 'bottom top',
    onToggle: (self) => animations.forEach((a) => (self.isActive ? a.play() : a.pause())),
  });
}

export const formatTime = (seconds: number) => {
  const s = Math.max(0, Math.round(seconds));
  return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
};

export { gsap, ScrollTrigger, SplitText };

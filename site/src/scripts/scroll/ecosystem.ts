// Ecosystem: first tab plays on arrival; the tools marquee speeds up with scroll velocity.
import { gsap, ScrollTrigger, MQ, type MediaScope } from '../motion.ts';
import type { Controllers } from '../interactions.ts';

export function initEcosystem(mm: MediaScope, tabs: Controllers['tabs']) {
  const root = document.querySelector<HTMLElement>('[data-eco]');
  if (!root) return;
  const q = gsap.utils.selector(root);
  const track = q('[data-marquee-track]')[0];

  // A second copy makes the -50% loop seamless.
  track.append(
    ...[...track.children].map((item) => {
      const copy = item.cloneNode(true) as Element;
      copy.setAttribute('aria-hidden', 'true');
      return copy;
    }),
  );

  mm.add(MQ.motion, () => {
    ScrollTrigger.create({ trigger: q('[data-tabs]')[0], start: 'top 72%', once: true, onEnter: () => tabs.play() });

    const loop = gsap.to(track, { xPercent: -50, duration: 40, ease: 'none', repeat: -1, paused: true });
    ScrollTrigger.create({
      trigger: q('[data-marquee]')[0],
      start: 'top bottom',
      end: 'bottom top',
      onToggle: (self) => (self.isActive ? loop.play() : loop.pause()),
      onUpdate: (self) => {
        const boost = Math.min(4, Math.abs(self.getVelocity()) / 500);
        gsap.to(loop, { timeScale: 1 + boost, duration: 0.2, overwrite: true });
        gsap.to(loop, { timeScale: 1, duration: 1.4, delay: 0.25 });
      },
    });
  });
}

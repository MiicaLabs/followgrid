// Privacy bento: staggered cards, local map drawn on scroll, controls demoed on arrival.
import { gsap, ScrollTrigger, MQ, type MediaScope } from '../motion.ts';
import type { Controllers } from '../interactions.ts';

export function initPrivacy(mm: MediaScope, controls: Controllers['privacy']) {
  const root = document.querySelector<HTMLElement>('[data-privacy]');
  if (!root) return;
  const q = gsap.utils.selector(root);

  mm.add(MQ.motion, () => {
    gsap.from(q('[data-bento-card]'), {
      y: 64,
      scale: 0.97,
      autoAlpha: 0,
      duration: 1.2,
      stagger: 0.08,
      ease: 'expo.out',
      scrollTrigger: { trigger: q('[data-bento]')[0], start: 'top 82%', once: true },
    });

    const map = q('[data-local-map]')[0];
    gsap
      .timeline({ scrollTrigger: { trigger: map, start: 'top 88%', end: 'bottom 60%', scrub: 0.8 } })
      .fromTo(map.querySelectorAll('[data-draw]'), { strokeDashoffset: 1 }, { strokeDashoffset: 0, duration: 1, stagger: 0.08, ease: 'none' }, 0)
      .from(map.querySelectorAll('[data-node]'), { scale: 0.6, autoAlpha: 0, duration: 0.5, stagger: 0.07, ease: 'back.out(2)' }, 0.1);

    const onArrival = (selector: string, fn: () => void, delay: number) =>
      ScrollTrigger.create({
        trigger: q(selector)[0],
        start: 'top 75%',
        once: true,
        onEnter: () => gsap.delayedCall(delay, fn),
      });
    onArrival('.bento__card--strict', () => controls.setStrict(true), 0.6);
    onArrival('[data-zero]', controls.runZeroAudio, 0.5);
    onArrival('.bento__card--keys', controls.scrambleKey, 0.4);
  });

  mm.add(MQ.reduce, () => {
    controls.setStrict(true);
    controls.runZeroAudio();
  });
}

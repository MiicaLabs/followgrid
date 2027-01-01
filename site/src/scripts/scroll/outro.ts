// Final CTA sphere grows into view; the footer wordmark rises letter by letter.
import { gsap, SplitText, MQ, playWhileVisible, type MediaScope } from '../motion.ts';

export function initOutro(mm: MediaScope) {
  const final = document.querySelector<HTMLElement>('[data-final]');
  const wordmark = document.querySelector<HTMLElement>('[data-wordmark]');

  mm.add(MQ.motion, () => {
    if (final) {
      const [a, b] = final.querySelectorAll('[data-sphere-layer]');
      playWhileVisible(final, [
        gsap.to(a, { rotation: 360, duration: 56, repeat: -1, ease: 'none' }),
        gsap.to(b, { rotation: -360, duration: 72, repeat: -1, ease: 'none' }),
      ]);
      gsap.fromTo(
        final.querySelector('[data-final-sphere]'),
        { scale: 0.45, yPercent: 24 },
        { scale: 1, yPercent: 0, ease: 'none', scrollTrigger: { trigger: final, start: 'top bottom', end: 'center center', scrub: true } },
      );
    }

    if (!wordmark) return undefined;
    const split = SplitText.create(wordmark, { type: 'chars', mask: 'chars' });
    gsap.from(split.chars, {
      yPercent: 105,
      duration: 1.4,
      stagger: 0.045,
      ease: 'expo.out',
      scrollTrigger: { trigger: wordmark, start: 'top 95%', once: true },
    });
    return () => split.revert();
  });
}

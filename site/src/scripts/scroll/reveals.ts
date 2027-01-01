// Generic scroll reveals: split headings, fade-up blocks and expanding taupe bands.
import { gsap, ScrollTrigger, SplitText, MQ, type MediaScope } from '../motion.ts';

export function initReveals(mm: MediaScope) {
  mm.add(MQ.motion, () => {
    gsap.utils.toArray<HTMLElement>('[data-split]').forEach((heading) => {
      SplitText.create(heading, {
        type: 'lines',
        mask: 'lines',
        autoSplit: true,
        // Returning the tween lets SplitText rebuild it in sync after a re-split on resize.
        onSplit: (self) =>
          gsap.from(self.lines, {
            yPercent: 108,
            duration: 1.3,
            stagger: 0.1,
            ease: 'expo.out',
            scrollTrigger: { trigger: heading, start: 'top 86%', once: true },
          }),
      });
    });

    const blocks = gsap.utils.toArray<HTMLElement>('[data-reveal]');
    gsap.set(blocks, { autoAlpha: 0, y: 36 });
    ScrollTrigger.batch(blocks, {
      start: 'top 90%',
      once: true,
      onEnter: (batch) =>
        gsap.to(batch, { autoAlpha: 1, y: 0, duration: 1.2, stagger: 0.1, ease: 'expo.out', overwrite: true }),
    });

    // Taupe bands open from an inset card to full bleed as they arrive.
    gsap.utils.toArray<HTMLElement>('[data-band-bg]').forEach((bg) => {
      gsap.fromTo(
        bg,
        { scaleX: 0.94, borderRadius: 40 },
        {
          scaleX: 1,
          borderRadius: 0,
          ease: 'none',
          scrollTrigger: { trigger: bg.parentElement, start: 'top bottom', end: 'top 55%', scrub: true },
        },
      );
    });
  });
}

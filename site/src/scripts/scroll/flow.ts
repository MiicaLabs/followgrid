// Pinned 2-step scrollytelling: capture → hybrid notes.
import { gsap, ScrollTrigger, MQ, formatTime, type MediaScope } from '../motion.ts';
import type { Controllers } from '../interactions.ts';
import { createWaveform } from '../waveform.ts';

const FIRST_CITATION = 751; // "Pilote lancé avec trois équipes", 12:31

export function initFlow(mm: MediaScope, { player }: Controllers) {
  const root = document.querySelector<HTMLElement>('[data-flow]');
  if (!root) return;
  const q = gsap.utils.selector(root);
  const steps = q('[data-flow-step]');
  const panels = q('[data-flow-panel]');

  createWaveform(q('[data-capture-wave]')[0] as HTMLCanvasElement, { layout: 'rows', bar: 3, gap: 3 }).setGain(1, 1.5);
  const timer = q('[data-capture-timer]')[0];
  let elapsed = 42;
  setInterval(() => (timer.textContent = formatTime(++elapsed)), 1000);

  let active = -1;
  const setActive = (index: number) => {
    if (index === active) return;
    active = index;
    steps.forEach((step, i) => step.classList.toggle('is-active', i === index));
    if (index === 1) player.seek(FIRST_CITATION);
  };

  mm.add(MQ.desktop, () => {
    const clipFrom = 'inset(100% 0% 0% 0% round 24px)';
    const clipTo = 'inset(0% 0% 0% 0% round 24px)';
    const leave = { autoAlpha: 0, scale: 0.94, yPercent: -6, duration: 0.45 };

    const tl = gsap.timeline({
      defaults: { ease: 'power2.inOut' },
      scrollTrigger: {
        trigger: q('[data-flow-pin]')[0],
        start: 'top top',
        end: () => `+=${window.innerHeight * 1.9}`,
        pin: true,
        scrub: 0.6,
        invalidateOnRefresh: true,
        snap: { snapTo: 'labelsDirectional', duration: { min: 0.3, max: 0.8 }, delay: 0.08, ease: 'power2.inOut' },
        onUpdate: (self) => setActive(self.progress < 0.36 ? 0 : 1),
      },
    });

    // Timeline spans 2 units: one per step, labels at 0, 1 and the end at 2.
    tl.addLabel('capture', 0)
      .to(q('[data-flow-progress]'), { scaleY: 1, ease: 'none', duration: 2 }, 0)
      .to(panels[0], leave, 0.55)
      .fromTo(panels[1], { autoAlpha: 1, clipPath: clipFrom, yPercent: 8 }, { clipPath: clipTo, yPercent: 0, duration: 0.45 }, 0.55)
      // Inner reveals finish before their label, so a snapped step is always complete.
      .from(q('[data-editor-line]'), { y: 24, autoAlpha: 0, stagger: 0.06, duration: 0.25 }, 0.62)
      .addLabel('notes', 1)
      .to({}, { duration: 1 }, 1)
      .addLabel('end', 2);

    return () => {
      active = -1;
    };
  });

  mm.add(MQ.compact, () => {
    panels.forEach((panel) =>
      gsap.from(panel, {
        y: 60,
        autoAlpha: 0,
        duration: 1.2,
        ease: 'expo.out',
        scrollTrigger: { trigger: panel, start: 'top 88%', once: true },
      }),
    );
    ScrollTrigger.create({ trigger: panels[1], start: 'top 65%', once: true, onEnter: () => player.seek(FIRST_CITATION) });
  });
}

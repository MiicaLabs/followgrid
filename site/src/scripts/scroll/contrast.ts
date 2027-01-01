// "Sans bot": the note-taking bot leaves the call while Followgrid appears in the menu bar.
import { gsap, MQ, type MediaScope } from '../motion.ts';
import { createWaveform } from '../waveform.ts';

export function initContrast(mm: MediaScope) {
  const root = document.querySelector<HTMLElement>('[data-contrast]');
  if (!root) return;
  const q = gsap.utils.selector(root);

  createWaveform(q('[data-mini-wave]')[0] as HTMLCanvasElement, { layout: 'mirror', bar: 2, gap: 1.5, step: 60 }).setGain(1, 0.4);

  // CSS shows the "after" state by default (no-JS, reduced motion); motion replays the story.
  const build = (scrollTrigger: ScrollTrigger.Vars, { pinned }: { pinned: boolean }) => {
    const before = q('[data-state="before"]');
    const after = q('[data-state="after"]');
    gsap.set(q('.call [data-before]'), { autoAlpha: 1 });
    gsap.set(q('.call [data-after]'), { autoAlpha: 0 });
    gsap.set(after, { autoAlpha: 0 });

    const tl = gsap
      .timeline({ defaults: { duration: 0.4, ease: 'power2.inOut' }, scrollTrigger })
      .fromTo(q('[data-toast="before"]'), { yPercent: 140, autoAlpha: 0 }, { yPercent: 0, autoAlpha: 1, ease: 'expo.out' })
      .to(q('[data-bot]'), { scale: 0.94, duration: 0.15, repeat: 1, yoyo: true })
      .to(q('[data-bot] > *'), { autoAlpha: 0, duration: 0.2 })
      .to(q('[data-bot]'), { scale: 0.3, autoAlpha: 0, borderRadius: 60, duration: 0.45, ease: 'power3.in' })
      .addLabel('gone')
      .to(q('[data-toast="before"]'), { yPercent: -140, autoAlpha: 0, duration: 0.3 }, 'gone')
      .fromTo(q('[data-toast="after"]'), { yPercent: 140 }, { yPercent: 0, autoAlpha: 1, duration: 0.35, ease: 'expo.out' }, 'gone+=0.1')
      .to(q('.flip [data-before]'), { yPercent: -100, autoAlpha: 0, duration: 0.3 }, 'gone')
      .fromTo(q('.flip [data-after]'), { yPercent: 100 }, { yPercent: 0, autoAlpha: 1, duration: 0.3 }, 'gone')
      .fromTo(q('.tile-slot__empty'), { scale: 0.9 }, { scale: 1, autoAlpha: 1, duration: 0.35 }, 'gone+=0.1')
      .fromTo(q('.fg-pill'), { scaleX: 0.3 }, { scaleX: 1, autoAlpha: 1, duration: 0.5, ease: 'expo.out' }, 'gone+=0.15')
      .to(before, { autoAlpha: 0, y: -32 }, 0.5)
      .fromTo(after, { y: 32 }, { autoAlpha: 1, y: 0 }, 'gone');

    // Unpinned, the stats sit above the visual that drives the scrub: keep them static.
    if (pinned) {
      tl.fromTo(q('[data-contrast-stat]'), { autoAlpha: 0, y: 16 }, { autoAlpha: 1, y: 0, stagger: 0.08, duration: 0.3 }, '>-0.1');
    }
    return tl.to({}, { duration: 0.4 }); // hold the final state before unpinning
  };

  mm.add(MQ.desktop, () =>
    build(
      { trigger: q('[data-contrast-pin]')[0], start: 'top top', end: '+=150%', pin: true, scrub: 0.8 },
      { pinned: true },
    ),
  );
  mm.add(MQ.compact, () =>
    build(
      { trigger: q('[data-contrast-visual]')[0], start: 'top 80%', end: 'bottom 30%', scrub: 0.6 },
      { pinned: false },
    ),
  );
}

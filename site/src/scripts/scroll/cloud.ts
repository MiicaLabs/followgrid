// Solo → Team: the bridge draws between the local app and the optional Cloud, sync packets travel both ways.
import { gsap, MQ, type MediaScope } from '../motion.ts';

const WIDE = '(min-width: 900px) and (prefers-reduced-motion: no-preference)';
const NARROW = '(max-width: 899px) and (prefers-reduced-motion: no-preference)';

export function initCloud(mm: MediaScope) {
  const root = document.querySelector<HTMLElement>('[data-cloud]');
  if (!root) return;
  const q = gsap.utils.selector(root);

  const build = (vertical: boolean) => {
    const scale = vertical ? 'scaleY' : 'scaleX';
    const shift = vertical ? 'y' : 'x';
    const travel = vertical ? 'yPercent' : 'xPercent';

    gsap
      .timeline({ scrollTrigger: { trigger: q('[data-plans]')[0], start: 'top 82%', end: 'center 55%', scrub: 0.8 } })
      .from(q('[data-plan="solo"]'), { y: 48, autoAlpha: 0, duration: 0.6, ease: 'power2.out' }, 0)
      .fromTo(q('[data-bridge-line]'), { [scale]: 0 }, { [scale]: 1, duration: 0.6, ease: 'none' }, 0.3)
      .from(q('.bridge__label'), { scale: 0.8, autoAlpha: 0, duration: 0.3 }, 0.6)
      .from(q('[data-plan="team"]'), { [shift]: 90, scale: 0.96, autoAlpha: 0, duration: 0.6, ease: 'power2.out' }, 0.55);

    q('[data-bridge-packets]').forEach((packet, i) => {
      const [from, to] = i % 2 ? [100, 0] : [0, 100];
      gsap.fromTo(
        packet,
        { [travel]: from },
        {
          [travel]: to,
          duration: 2.8,
          delay: i * 1.4,
          repeat: -1,
          ease: 'power1.inOut',
          scrollTrigger: { trigger: q('[data-bridge]')[0], toggleActions: 'play pause resume pause' },
        },
      );
    });
  };

  mm.add(WIDE, () => build(false));
  mm.add(NARROW, () => build(true));
  mm.add(MQ.reduce, () => {
    gsap.set(q('[data-bridge-packets]'), { autoAlpha: 0 });
  });
}

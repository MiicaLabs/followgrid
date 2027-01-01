// Hero: entrance timeline, ambient sphere, pointer depth and scroll parallax.
import { gsap, SplitText, MQ, playWhileVisible, type MediaScope } from './motion.ts';
import { createWaveform } from './waveform.ts';
import { createLivePopover } from './live-popover.ts';

export function initHero(mm: MediaScope) {
  const hero = document.querySelector<HTMLElement>('[data-hero]');
  if (!hero) return;

  const q = gsap.utils.selector(hero);
  const popover = q('[data-hero-popover]')[0] as HTMLElement;
  const wave = createWaveform(popover.querySelector<HTMLCanvasElement>('[data-waveform]')!, { layout: 'mirror' });
  const live = createLivePopover(popover);

  mm.add(MQ.reduce, () => {
    wave.setGain(1, 0);
  });

  mm.add(MQ.motion, () => {
    const nav = document.querySelector('[data-nav]');
    const split = SplitText.create(q('[data-hero-title]')[0], { type: 'lines,words', mask: 'lines' });

    const intro = gsap.timeline({ defaults: { ease: 'expo.out' }, delay: 0.1 });
    intro
      .from(q('[data-sphere]'), { scale: 0.04, autoAlpha: 0, duration: 2.6 }, 0)
      .from(q('.hero__eyebrow > *'), { y: 14, autoAlpha: 0, duration: 0.9, stagger: 0.07 }, 0.3)
      .from(split.words, { yPercent: 118, duration: 1.5, stagger: 0.032 }, 0.38)
      .from(nav, { yPercent: -100, autoAlpha: 0, duration: 1.2 }, 0.55)
      .from(
        popover,
        { y: 140, rotationX: 32, rotationY: -18, rotationZ: 4, autoAlpha: 0, duration: 2, transformPerspective: 1400 },
        0.55,
      )
      .add(() => wave.setGain(1, 1.8), 0.9)
      .from(q('.hero__lede'), { y: 26, autoAlpha: 0, duration: 1.2 }, 0.95)
      .from(q('[data-hero-cta] > *'), { y: 20, autoAlpha: 0, duration: 1.1, stagger: 0.09 }, 1.05)
      .from(q('.hero__sub'), { autoAlpha: 0, duration: 1 }, 1.3)
      .from(q('[data-hero-float]'), { y: 24, scale: 0.7, autoAlpha: 0, duration: 1.2, stagger: 0.15, ease: 'back.out(1.6)' }, 1.35)
      .from(q('[data-hero-rule]'), { scaleX: 0, transformOrigin: '0 50%', duration: 1.8, ease: 'expo.inOut' }, 0.7)
      .from(q('[data-hero-meta] > *'), { y: 10, autoAlpha: 0, duration: 0.9, stagger: 0.06 }, 1.45)
      .add(() => live.start(), 1.8);

    // The intro owns the initial hidden state now; lift the CSS guard.
    gsap.set('[data-intro]', { visibility: 'visible' });

    // Ambient sphere: two layers drift in opposite directions and breathe.
    const [layerA, layerB] = q('[data-sphere-layer]');
    playWhileVisible(hero, [
      gsap.to(layerA, { rotation: 360, duration: 48, repeat: -1, ease: 'none' }),
      gsap.to(layerB, { rotation: -360, duration: 64, repeat: -1, ease: 'none' }),
      gsap.to(layerB, { scale: 1.08, duration: 4.5, repeat: -1, yoyo: true, ease: 'sine.inOut' }),
    ]);

    // Scroll: layers separate at different speeds for depth.
    gsap
      .timeline({ scrollTrigger: { trigger: hero, start: 'top top', end: 'bottom top', scrub: true } })
      .to(q('[data-sphere-wrap]'), { yPercent: 22, scale: 1.2, ease: 'none' }, 0)
      .to(q('[data-hero-copy]'), { yPercent: -14, autoAlpha: 0.1, ease: 'none' }, 0)
      .to(q('[data-hero-stage]'), { yPercent: -18, ease: 'none' }, 0);

    return () => split.revert();
  });

  // Chips drift apart on scroll; on narrow screens they would cover the popover.
  mm.add(MQ.desktop, () => {
    // yPercent, not y: the pointer handler below owns x/y on the same elements.
    gsap.to(q('.float'), {
      yPercent: (i) => -140 - i * 120,
      ease: 'none',
      scrollTrigger: { trigger: hero, start: 'top top', end: 'bottom top', scrub: true },
    });
  });

  // Pointer depth: device tilts, floating chips and sphere drift by their own factor.
  mm.add(MQ.finePointer, () => {
    const device = q('[data-hero-device]')[0];
    const tiltX = gsap.quickTo(device, 'rotationX', { duration: 0.9, ease: 'power3.out' });
    const tiltY = gsap.quickTo(device, 'rotationY', { duration: 0.9, ease: 'power3.out' });
    const layers = (q('.float') as HTMLElement[]).map((el) => ({
      depth: Number(el.dataset.depth),
      x: gsap.quickTo(el, 'x', { duration: 1.1, ease: 'power3.out' }),
      y: gsap.quickTo(el, 'y', { duration: 1.1, ease: 'power3.out' }),
    }));
    const sphere = q('[data-sphere-wrap]')[0];
    const sphereX = gsap.quickTo(sphere, 'x', { duration: 2, ease: 'power2.out' });
    const sphereY = gsap.quickTo(sphere, 'y', { duration: 2, ease: 'power2.out' });

    const onMove = (event: PointerEvent) => {
      const nx = event.clientX / window.innerWidth - 0.5;
      const ny = event.clientY / window.innerHeight - 0.5;
      tiltY(nx * 10);
      tiltX(-ny * 8);
      layers.forEach((l) => {
        l.x(nx * l.depth);
        l.y(ny * l.depth);
      });
      sphereX(nx * -40);
      sphereY(ny * -30);
    };
    hero.addEventListener('pointermove', onMove);
    return () => hero.removeEventListener('pointermove', onMove);
  });
}

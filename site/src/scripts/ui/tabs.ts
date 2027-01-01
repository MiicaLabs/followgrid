// Accessible tabs for the ecosystem panel, with a staged entrance per panel.
import { gsap, prefersReducedMotion } from '../motion.ts';

export function initTabs(root: HTMLElement) {
  const tabs = [...root.querySelectorAll<HTMLElement>('[role="tab"]')];
  const panels = tabs.map((tab) => document.getElementById(tab.getAttribute('aria-controls')!)!);
  const queries = new Map(panels.map((p) => [p, p.querySelector<HTMLElement>('[data-type-target]')] as const));
  const queryText = new Map([...queries].filter(([, el]) => el).map(([p, el]) => [p, el!.textContent!] as const));
  let current = 0;
  let entrance: gsap.core.Timeline | null = null;

  function play(panel: HTMLElement) {
    if (prefersReducedMotion()) return;
    entrance?.progress(1).kill(); // settle the previous run so `from` reads final values
    const typed = { n: 0 };
    const query = queries.get(panel);
    entrance = gsap
      .timeline({ defaults: { ease: 'expo.out' } })
      .from(panel.querySelector('.eco__copy')!.children, { y: 16, autoAlpha: 0, duration: 0.8, stagger: 0.05 })
      .from(panel.querySelector('.eco__visual > *'), { y: 28, scale: 0.98, autoAlpha: 0, duration: 1 }, 0.05)
      .from(panel.querySelectorAll('.term__line'), { x: -10, autoAlpha: 0, duration: 0.5, stagger: 0.05, ease: 'power2.out' }, 0.3);
    if (query) {
      const text = queryText.get(panel)!;
      entrance.to(
        typed,
        {
          n: text.length,
          duration: text.length * 0.04,
          ease: 'none',
          onStart: () => (query.textContent = ''),
          onUpdate: () => (query.textContent = text.slice(0, Math.round(typed.n))),
        },
        0.2,
      );
    }
  }

  function show(index: number, { focus = false, animate = true } = {}) {
    current = index;
    tabs.forEach((tab, i) => {
      tab.setAttribute('aria-selected', String(i === index));
      tab.tabIndex = i === index ? 0 : -1;
    });
    panels.forEach((panel, i) => {
      panel.classList.toggle('is-inactive', i !== index);
      panel.inert = i !== index;
    });
    if (focus) tabs[index].focus();
    if (animate) play(panels[index]);
  }

  tabs.forEach((tab, i) => tab.addEventListener('click', () => i !== current && show(i)));
  root.querySelector<HTMLElement>('[role="tablist"]')!.addEventListener('keydown', (event) => {
    const last = tabs.length - 1;
    const next = ({
      ArrowRight: current === last ? 0 : current + 1,
      ArrowLeft: current === 0 ? last : current - 1,
      Home: 0,
      End: last,
    } as Record<string, number | undefined>)[event.key];
    if (next === undefined) return;
    event.preventDefault();
    show(next, { focus: true });
  });

  show(0, { animate: false });
  return { play: () => play(panels[current]) };
}

// Hero popover "in call": running timer and timestamped notes typed live.
import { gsap, whileVisible, formatTime, prefersReducedMotion } from './motion.ts';
import { pick } from './i18n.ts';

const SCRIPT = pick({
  fr: [
    { text: 'Objection : délai de déploiement', tag: '/question' },
    { text: 'Pilote : trois équipes dès janvier', tag: '/décision' },
    { text: "Thomas partage l'accès de test", tag: '/action' },
    { text: 'Point juridique à revoir', tag: '/important' },
  ],
  en: [
    { text: 'Objection: rollout timeline', tag: '/question' },
    { text: 'Pilot: three teams from January', tag: '/decision' },
    { text: 'Thomas shares the test access', tag: '/action' },
    { text: 'Legal review needed', tag: '/important' },
  ],
});

const MAX_NOTES = 4;

export function createLivePopover(root: HTMLElement) {
  const timer = root.querySelector<HTMLElement>('[data-timer]')!;
  const list = root.querySelector<HTMLElement>('[data-notes]')!;
  const [min, sec] = timer.textContent!.split(':').map(Number);
  let seconds = min * 60 + sec;
  let index = 0;
  let current: gsap.core.Animation | null = null;
  let started = false;

  setInterval(() => {
    seconds += 1;
    timer.textContent = formatTime(seconds);
  }, 1000);

  function addDraft() {
    const li = document.createElement('li');
    li.className = 'note note--draft';
    li.innerHTML =
      '<time></time><span class="note__text"><span data-text></span><span class="caret"></span></span><span class="tag"></span>';
    li.querySelector('time')!.textContent = formatTime(seconds);

    // Manual FLIP: existing notes slide up as the new draft pushes them.
    const items = [...list.children];
    const before = items.map((el) => el.getBoundingClientRect().top);
    list.append(li);
    items.forEach((el, i) => {
      const delta = before[i] - el.getBoundingClientRect().top;
      if (delta) gsap.from(el, { y: delta, duration: 0.7, ease: 'expo.out' });
    });
    gsap.from(li, { autoAlpha: 0, y: 14, duration: 0.6, ease: 'expo.out' });

    if (list.children.length > MAX_NOTES) list.firstElementChild!.remove();
    return li;
  }

  function typeNext() {
    const { text, tag } = SCRIPT[index++ % SCRIPT.length];
    const draft = addDraft();
    const out = draft.querySelector<HTMLElement>('[data-text]')!;
    const tagEl = draft.querySelector<HTMLElement>('.tag')!;
    const typed = { n: 0 };
    gsap.set(tagEl, { autoAlpha: 0, scale: 0.6 });

    current = gsap
      .timeline({ delay: 0.6, onComplete: () => (current = gsap.delayedCall(2.2, typeNext)) })
      .to(typed, {
        n: text.length,
        duration: text.length * 0.045,
        ease: 'none',
        onUpdate: () => (out.textContent = text.slice(0, Math.round(typed.n))),
      })
      .add(() => (tagEl.textContent = tag), '+=0.3')
      .to(tagEl, { autoAlpha: 1, scale: 1, duration: 0.5, ease: 'back.out(2.2)' })
      .add(() => {
        draft.classList.remove('note--draft');
        draft.querySelector('.caret')!.remove();
      }, '+=0.4');
  }

  whileVisible(root, (visible) => {
    if (!current) return;
    if (visible) current.resume();
    else current.pause();
  });

  return {
    start() {
      if (started || prefersReducedMotion()) return;
      started = true;
      typeNext();
    },
  };
}

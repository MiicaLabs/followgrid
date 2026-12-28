// Privacy bento controls: Local Strict switch, Zero Audio run, AI engine choice, keychain secret.
import { gsap, prefersReducedMotion } from '../motion.ts';
import { pick } from '../i18n.ts';

const NBSP = ' ';
const BAR_LEVELS = [0.5, 0.82, 0.36, 0.95, 0.6, 0.74, 0.42, 0.88];
const COPY = pick({
  fr: {
    strictOn: `requête sortante · 100${NBSP}% hors ligne`,
    strictOff: 'requêtes sortantes / min',
    transcribing: (pct: number) => `Transcription… ${pct}${NBSP}%`,
    deleted: 'Audio supprimé · texte conservé',
  },
  en: {
    strictOn: 'outbound requests · 100% offline',
    strictOff: 'outbound requests / min',
    transcribing: (pct: number) => `Transcribing… ${pct}%`,
    deleted: 'Audio deleted · text kept',
  },
});

function initStrict(root: HTMLElement, reduce: boolean) {
  const toggle = root.querySelector<HTMLElement>('[data-strict-switch]')!;
  const count = root.querySelector<HTMLElement>('[data-strict-count]')!;
  const label = root.querySelector<HTMLElement>('[data-strict-label]')!;
  const bars = root.querySelectorAll('[data-strict-bars] i');
  const counter = { value: 12 };
  gsap.set(bars, { scaleY: (i) => BAR_LEVELS[i] });

  function setStrict(on: boolean) {
    const d = reduce ? 0 : 1.2;
    toggle.setAttribute('aria-checked', String(on));
    label.textContent = on ? COPY.strictOn : COPY.strictOff;
    gsap.to(counter, {
      value: on ? 0 : 12,
      duration: d,
      ease: 'power3.out',
      overwrite: true,
      onUpdate: () => (count.textContent = String(Math.round(counter.value))),
    });
    gsap.to(bars, {
      scaleY: (i) => (on ? 0.06 : BAR_LEVELS[i]),
      duration: 0.9 * d,
      stagger: reduce ? 0 : 0.04,
      ease: 'expo.out',
      overwrite: true,
    });
  }

  toggle.addEventListener('click', () => setStrict(toggle.getAttribute('aria-checked') !== 'true'));
  return setStrict;
}

function initZeroAudio(root: HTMLElement, reduce: boolean) {
  const card = root.querySelector<HTMLElement>('[data-zero]')!;
  const wave = card.querySelector<HTMLElement>('[data-zero-bars]')!;
  wave.innerHTML = Array.from({ length: 36 }, (_, i) => {
    const h = 20 + 80 * Math.abs(Math.sin(i * 1.3) * Math.cos(i * 0.4));
    return `<i style="height:${Math.round(h)}%"></i>`;
  }).join('');
  const bars = wave.children;
  const lines = card.querySelectorAll('[data-zero-lines] i');
  const fill = card.querySelector<HTMLElement>('[data-zero-fill]')!;
  const status = card.querySelector<HTMLElement>('[data-zero-status]')!;
  let tl: gsap.core.Timeline | null = null;

  gsap.set(lines, { scaleX: 0 });
  gsap.set(fill, { scaleX: 0 });

  function run() {
    tl?.kill();
    const pct = { value: 0 };
    tl = gsap
      .timeline()
      .set(bars, { scaleY: 1, autoAlpha: 1 })
      .set(lines, { scaleX: 0 })
      .set(fill, { scaleX: 0 })
      .to(fill, { scaleX: 1, duration: 1.8, ease: 'power1.inOut' })
      .to(
        pct,
        {
          value: 100,
          duration: 1.8,
          ease: 'power1.inOut',
          onUpdate: () => (status.textContent = COPY.transcribing(Math.round(pct.value))),
        },
        '<',
      )
      .to(bars, { scaleY: 0, autoAlpha: 0, duration: 0.5, ease: 'power2.in', stagger: { each: 0.016, from: 'random' } })
      .to(lines, { scaleX: 1, duration: 0.8, ease: 'expo.out', stagger: 0.1 }, '-=0.2')
      .add(() => (status.textContent = COPY.deleted), '<');
    if (reduce) tl.progress(1);
  }

  card.querySelector('[data-zero-replay]')!.addEventListener('click', run);
  return run;
}

function initAiEngine(root: HTMLElement, reduce: boolean) {
  const group = root.querySelector<HTMLElement>('[data-ai-switch]')!;
  const options = [...group.querySelectorAll<HTMLElement>('[data-ai-option]')];
  const thumb = group.querySelector<HTMLElement>('[data-ai-thumb]')!;
  const views = [...root.querySelectorAll<HTMLElement>('[data-ai-view]')];

  function select(index: number, focus = false) {
    options.forEach((option, i) => {
      option.setAttribute('aria-checked', String(i === index));
      option.tabIndex = i === index ? 0 : -1;
    });
    if (focus) options[index].focus();
    gsap.to(thumb, { xPercent: index * 100, duration: reduce ? 0 : 0.6, ease: 'expo.out' });
    views.forEach((view) => (view.hidden = view.dataset.aiView !== options[index].dataset.aiOption));
    const shown = views.find((view) => !view.hidden)!;
    gsap.fromTo(shown, { autoAlpha: 0, y: 8 }, { autoAlpha: 1, y: 0, duration: reduce ? 0 : 0.5, ease: 'expo.out' });
  }

  options.forEach((option, i) => {
    option.tabIndex = i === 0 ? 0 : -1;
    option.addEventListener('click', () => select(i));
  });
  group.addEventListener('keydown', (event) => {
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(event.key)) return;
    event.preventDefault();
    const current = options.findIndex((o) => o.getAttribute('aria-checked') === 'true');
    select((current + 1) % options.length, true);
  });
}

function initKeychain(root: HTMLElement, reduce: boolean) {
  const value = root.querySelector<HTMLElement>('[data-key-value]')!;
  const masked = value.textContent!;
  return () => {
    if (reduce) return;
    // The key briefly reads as plain text, then locks into its masked form.
    value.textContent = 'sk-7Hq2mZ0pVt41Rw3f9a';
    gsap.to(value, {
      duration: 1.6,
      delay: 0.3,
      scrambleText: { text: masked, chars: 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789', speed: 0.5 },
    });
  };
}

export function initPrivacyControls(root: HTMLElement) {
  const reduce = prefersReducedMotion();
  const setStrict = initStrict(root, reduce);
  const runZeroAudio = initZeroAudio(root, reduce);
  const scrambleKey = initKeychain(root, reduce);
  initAiEngine(root, reduce);
  return { setStrict, runZeroAudio, scrambleKey };
}

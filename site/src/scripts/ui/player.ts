// Hybrid editor audio player: citations and track clicks seek to the exact second.
import { gsap, formatTime, prefersReducedMotion } from '../motion.ts';
import { pick } from '../i18n.ts';

const LABELS = pick({
  fr: { play: "Lire l'extrait", pause: 'Mettre en pause' },
  en: { play: 'Play the clip', pause: 'Pause' },
});

const BAR_COUNT = 72;

export function createPlayer(root: HTMLElement) {
  const scope = root.closest<HTMLElement>('[data-editor]')!;
  const duration = Number(root.dataset.duration);
  const track = root.querySelector<HTMLElement>('[data-player-track]')!;
  const played = root.querySelector<HTMLElement>('[data-player-progress]')!;
  const head = root.querySelector<HTMLElement>('[data-player-head]')!;
  const time = root.querySelector<HTMLElement>('[data-player-time]')!;
  const toggle = root.querySelector<HTMLElement>('[data-player-toggle]')!;
  const link = scope.querySelector<HTMLElement>('[data-player-link]')!;
  const cites = [...scope.querySelectorAll<HTMLElement>('[data-seek]')];
  const state = { t: 0 };
  let playing = false;

  // Same deterministic heights for the base and the played copy, so they line up.
  const bars = Array.from({ length: BAR_COUNT }, (_, i) => {
    const h = 0.22 + 0.78 * Math.abs(Math.sin(i * 1.7) * Math.cos(i * 0.31));
    return `<i style="height:${Math.round(h * 100)}%"></i>`;
  }).join('');
  root.querySelector('[data-player-bars]')!.innerHTML = bars;
  played.innerHTML = `<div class="player__bars">${bars}</div>`;

  function render() {
    const ratio = state.t / duration;
    played.style.clipPath = `inset(0 ${(1 - ratio) * 100}% 0 0)`;
    gsap.set(head, { xPercent: ratio * 100 });
    time.textContent = formatTime(state.t);
    link.textContent = `followgrid://play/m_8f2c?t=${Math.round(state.t)}`;
  }

  const advance = (_time: number, deltaTime: number) => {
    state.t = Math.min(duration, state.t + deltaTime / 1000);
    render();
    if (state.t >= duration) setPlaying(false);
  };

  function setPlaying(value: boolean) {
    playing = value;
    toggle.setAttribute('aria-label', value ? LABELS.pause : LABELS.play);
    toggle.querySelector('use')!.setAttribute('href', value ? '#i-pause' : '#i-play');
    if (value) gsap.ticker.add(advance);
    else gsap.ticker.remove(advance);
  }

  function seek(seconds: number) {
    cites.forEach((c) => c.classList.toggle('is-active', Number(c.dataset.seek) === seconds));
    gsap.to(state, {
      t: seconds,
      duration: prefersReducedMotion() ? 0 : 1.1,
      ease: 'expo.inOut',
      overwrite: true,
      onUpdate: render,
    });
  }

  toggle.addEventListener('click', () => setPlaying(!playing));
  cites.forEach((cite) => cite.addEventListener('click', () => seek(Number(cite.dataset.seek))));
  track.addEventListener('click', (event) => {
    const r = track.getBoundingClientRect();
    seek(Math.round(((event.clientX - r.left) / r.width) * duration));
  });

  render();
  return { seek };
}

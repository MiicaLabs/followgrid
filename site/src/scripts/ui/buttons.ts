// Button details: rolling hover labels, magnetic pull, card spotlight.
import { gsap, MQ, type MediaScope } from '../motion.ts';

/** Duplicates each [data-roll] label so CSS can slide the copy in on hover. */
function initRollLabels() {
  document.querySelectorAll('[data-roll]').forEach((label) => {
    const text = label.textContent!.trim();
    const visible = document.createElement('span');
    const copy = document.createElement('span');
    visible.textContent = text;
    copy.textContent = text;
    copy.setAttribute('aria-hidden', 'true');
    label.classList.add('roll');
    label.replaceChildren(visible, copy);
  });
}

function initMagnetic(mm: MediaScope) {
  mm.add(MQ.finePointer, () => {
    const cleanups = [...document.querySelectorAll<HTMLElement>('[data-magnetic]')].map((el) => {
      const x = gsap.quickTo(el, 'x', { duration: 0.6, ease: 'power3.out' });
      const y = gsap.quickTo(el, 'y', { duration: 0.6, ease: 'power3.out' });
      const move = (event: PointerEvent) => {
        const r = el.getBoundingClientRect();
        x((event.clientX - r.left - r.width / 2) * 0.28);
        y((event.clientY - r.top - r.height / 2) * 0.38);
      };
      const leave = () => {
        x(0);
        y(0);
      };
      el.addEventListener('pointermove', move);
      el.addEventListener('pointerleave', leave);
      return () => {
        el.removeEventListener('pointermove', move);
        el.removeEventListener('pointerleave', leave);
      };
    });
    return () => cleanups.forEach((fn) => fn());
  });
}

function initSpotlight(mm: MediaScope) {
  mm.add(MQ.finePointer, () => {
    const onMove = (event: PointerEvent) => {
      const card = (event.target as Element).closest<HTMLElement>('[data-spotlight]');
      if (!card) return;
      const r = card.getBoundingClientRect();
      card.style.setProperty('--mx', `${event.clientX - r.left}px`);
      card.style.setProperty('--my', `${event.clientY - r.top}px`);
    };
    document.addEventListener('pointermove', onMove, { passive: true });
    return () => document.removeEventListener('pointermove', onMove);
  });
}

export function initButtons(mm: MediaScope) {
  initRollLabels();
  initMagnetic(mm);
  initSpotlight(mm);
}

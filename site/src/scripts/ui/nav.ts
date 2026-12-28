// Sticky navigation: glass state, hide on scroll down, active section, mobile sheet.
import type Lenis from 'lenis';
import { gsap, ScrollTrigger } from '../motion.ts';
import { pick } from '../i18n.ts';

const MENU_LABEL = pick({
  fr: { open: 'Ouvrir le menu', close: 'Fermer le menu' },
  en: { open: 'Open the menu', close: 'Close the menu' },
});

export function initNav({ lenis }: { lenis: Lenis | null }) {
  const nav = document.querySelector<HTMLElement>('[data-nav]');
  if (!nav) return;
  const toggle = nav.querySelector<HTMLButtonElement>('[data-menu-toggle]')!;
  const sheet = nav.querySelector<HTMLElement>('[data-menu]')!;
  let open = false;

  ScrollTrigger.create({
    start: 0,
    end: 'max',
    onUpdate(self) {
      const y = self.scroll();
      nav.classList.toggle('is-scrolled', open || y > 24);
      nav.classList.toggle('is-hidden', !open && self.direction === 1 && y > window.innerHeight * 0.9);
    },
  });

  nav.querySelectorAll<HTMLAnchorElement>('[data-nav-link]').forEach((link) => {
    const section = document.querySelector(link.getAttribute('href')!);
    if (!section) return;
    ScrollTrigger.create({
      trigger: section,
      start: 'top center',
      end: 'bottom center',
      refreshPriority: -1, // after the pinned sections have added their spacing
      onToggle: (self) =>
        self.isActive ? link.setAttribute('aria-current', 'true') : link.removeAttribute('aria-current'),
    });
  });

  const setOpen = (value: boolean) => {
    open = value;
    toggle.setAttribute('aria-expanded', String(value));
    toggle.querySelector('.visually-hidden')!.textContent = value ? MENU_LABEL.close : MENU_LABEL.open;
    sheet.hidden = !value;
    nav.classList.toggle('is-scrolled', value || window.scrollY > 24);
    if (value) {
      lenis?.stop();
      gsap.from(sheet.querySelectorAll('a'), { y: 18, autoAlpha: 0, duration: 0.7, stagger: 0.05, ease: 'expo.out' });
    } else {
      lenis?.start();
    }
  };

  toggle.addEventListener('click', () => setOpen(!open));
  sheet.addEventListener('click', (event) => (event.target as Element).closest('a') && setOpen(false));
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || !open) return;
    setOpen(false);
    toggle.focus();
  });
  window.matchMedia('(min-width: 960px)').addEventListener('change', (event) => event.matches && setOpen(false));
}

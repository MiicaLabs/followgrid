// Followgrid Cloud waitlist. Posts { email, lang, source } as JSON to PUBLIC_WAITLIST_ENDPOINT.
import { gsap, prefersReducedMotion } from '../motion.ts';
import { LANG, pick } from '../i18n.ts';

const ENDPOINT = import.meta.env.PUBLIC_WAITLIST_ENDPOINT;
const COPY = pick({
  fr: {
    invalid: 'Saisissez une adresse e-mail valide.',
    sending: 'Inscription en cours…',
    done: "C'est noté. Nous vous écrirons dès l'ouverture de Followgrid Cloud.",
    error: 'Inscription impossible pour le moment. Réessayez dans un instant.',
  },
  en: {
    invalid: 'Enter a valid email address.',
    sending: 'Signing you up…',
    done: "You're on the list. We'll email you as soon as Followgrid Cloud opens.",
    error: "We couldn't sign you up right now. Please try again in a moment.",
  },
});

async function send(email: string) {
  if (!ENDPOINT) throw new Error('PUBLIC_WAITLIST_ENDPOINT is not set');
  const response = await fetch(ENDPOINT, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email, lang: LANG, source: 'landing' }),
  });
  if (!response.ok) throw new Error(`Waitlist request failed (${response.status})`);
}

export function initWaitlist(form: HTMLFormElement | null) {
  if (!form) return;
  const input = form.querySelector<HTMLInputElement>('input[type="email"]')!;
  const submit = form.querySelector<HTMLElement>('[data-waitlist-submit]')!;
  const status = form.querySelector<HTMLElement>('[data-waitlist-status]')!;
  const hint = status.textContent!.trim();

  const setState = (state: string, message: string) => {
    form.dataset.state = state;
    status.textContent = message;
  };

  input.addEventListener('input', () => {
    if (form.dataset.state !== 'error') return;
    input.removeAttribute('aria-invalid');
    setState('idle', hint);
  });

  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (form.dataset.state === 'sending') return;
    if (!input.checkValidity()) {
      input.setAttribute('aria-invalid', 'true');
      setState('error', COPY.invalid);
      input.focus();
      return;
    }

    setState('sending', COPY.sending);
    submit.setAttribute('aria-disabled', 'true');
    try {
      await send(input.value.trim());
      setState('done', COPY.done);
      // The field disappears: hand focus to the confirmation so keyboard users keep their place.
      status.tabIndex = -1;
      status.focus({ preventScroll: true });
      if (!prefersReducedMotion()) gsap.from(status, { autoAlpha: 0, y: 10, duration: 0.6, ease: 'expo.out' });
    } catch (error) {
      console.error(error);
      setState('error', COPY.error);
    } finally {
      submit.removeAttribute('aria-disabled');
    }
  });
}

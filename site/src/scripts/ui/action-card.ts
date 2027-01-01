// Human-in-the-loop action card: Proposée → (Modifiée) → Validée → En file → Exécutée (sending is planned, not shipped).
import { gsap, prefersReducedMotion } from '../motion.ts';
import { pick } from '../i18n.ts';

const STAGES = ['proposed', 'edited', 'approved', 'queued', 'executed'] as const;
type Stage = (typeof STAGES)[number];
const COPY = pick({
  fr: {
    status: { proposed: 'Brouillon', edited: 'Modifiée', approved: 'Validée', queued: 'En file', executed: 'Envoi prévu' },
    validate: 'Valider',
    validated: 'Validée',
    queued: 'Validée en 1 clic · mise en file',
    executed: "Validée · l'envoi depuis Followgrid est prévu",
  },
  en: {
    status: { proposed: 'Draft', edited: 'Edited', approved: 'Approved', queued: 'Queued', executed: 'Sending planned' },
    validate: 'Approve',
    validated: 'Approved',
    queued: 'Approved in 1 click · queued',
    executed: 'Approved · sending from Followgrid is planned',
  },
});

export function createActionCard(root: HTMLElement) {
  const lifecycle = [...root.closest('[data-actions]')!.querySelectorAll<HTMLElement>('[data-stage]')];
  const status = root.querySelector<HTMLElement>('[data-status-label]')!;
  const validate = root.querySelector<HTMLElement>('[data-action-validate]')!;
  const validateLabel = root.querySelector<HTMLElement>('[data-validate-label]')!;
  const edit = root.querySelector<HTMLElement>('[data-action-edit]')!;
  const body = root.querySelector<HTMLElement>('[data-action-body]')!;
  const done = root.querySelector<HTMLElement>('[data-action-done]')!;
  const doneLabel = root.querySelector<HTMLElement>('[data-done-label]')!;
  const replay = root.querySelector<HTMLElement>('[data-action-reset]')!;
  let state: Stage = 'proposed';
  let wasEdited = false;
  let timers: gsap.core.Animation[] = [];

  function set(next: Stage) {
    state = next;
    root.dataset.state = next;
    status.textContent = COPY.status[next];
    const index = STAGES.indexOf(next);
    lifecycle.forEach((li, i) => {
      li.classList.toggle('is-current', i === index);
      li.classList.toggle('is-done', i < index && (li.dataset.stage !== 'edited' || wasEdited));
    });
  }

  const isOpen = () => state === 'proposed' || state === 'edited';

  // aria-disabled rather than disabled: a keyboard user keeps focus on the button they pressed.
  const lock = (locked: boolean) =>
    [validate, edit].forEach((btn) => (locked ? btn.setAttribute('aria-disabled', 'true') : btn.removeAttribute('aria-disabled')));

  function approve() {
    if (!isOpen()) return;
    const d = prefersReducedMotion() ? 0 : 1;
    body.contentEditable = 'false';
    lock(true);
    validateLabel.textContent = COPY.validated;
    doneLabel.textContent = COPY.queued;
    set('approved');

    gsap.fromTo(validate, { scale: 0.9 }, { scale: 1, duration: 0.6 * d, ease: 'back.out(3)' });
    gsap.fromTo(done, { autoAlpha: 0, y: 14 }, { autoAlpha: 1, y: 0, duration: 0.7 * d, delay: 0.15 * d, ease: 'expo.out' });

    timers = [
      gsap.delayedCall(0.9, () => set('queued')),
      gsap.delayedCall(2.1, () => {
        set('executed');
        doneLabel.textContent = COPY.executed;
      }),
    ];
  }

  function reset() {
    if (state === 'proposed' && !wasEdited) return;
    timers.forEach((t) => t.kill());
    wasEdited = false;
    body.contentEditable = 'false';
    lock(false);
    validateLabel.textContent = COPY.validate;
    gsap.to(done, { autoAlpha: 0, duration: 0.3, overwrite: true });
    set('proposed');
  }

  edit.addEventListener('click', () => {
    if (!isOpen()) return;
    const editing = body.contentEditable !== 'true';
    body.contentEditable = String(editing);
    if (!editing) return;
    wasEdited = true;
    set('edited');
    body.focus();
    window.getSelection()?.selectAllChildren(body);
    window.getSelection()?.collapseToEnd();
  });
  validate.addEventListener('click', approve);
  replay.addEventListener('click', () => {
    reset();
    validate.focus({ preventScroll: true });
  });

  set('proposed');
  return { approve, reset };
}

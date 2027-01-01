// UI micro-interactions. Returns the stateful mockup controllers the scroll scenes drive.
import { initNav } from './ui/nav.ts';
import { initButtons } from './ui/buttons.ts';
import { createPlayer } from './ui/player.ts';
import { createActionCard } from './ui/action-card.ts';
import { initPrivacyControls } from './ui/privacy-controls.ts';
import { initTabs } from './ui/tabs.ts';
import { initWaitlist } from './ui/waitlist.ts';
import type { MediaScope } from './motion.ts';
import type Lenis from 'lenis';

export type Controllers = ReturnType<typeof initInteractions>;

export function initInteractions({ mm, lenis }: { mm: MediaScope; lenis: Lenis | null }) {
  initButtons(mm);
  initNav({ lenis });
  initWaitlist(document.querySelector<HTMLFormElement>('[data-waitlist]'));

  return {
    player: createPlayer(document.querySelector<HTMLElement>('[data-player]')!),
    actionCard: createActionCard(document.querySelector<HTMLElement>('[data-action-card]')!),
    privacy: initPrivacyControls(document.querySelector<HTMLElement>('[data-privacy]')!),
    tabs: initTabs(document.querySelector<HTMLElement>('[data-tabs]')!),
  };
}

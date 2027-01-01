// Scroll scenes, created in page order.
import { initReveals } from './scroll/reveals.ts';
import { initContrast } from './scroll/contrast.ts';
import { initFlow } from './scroll/flow.ts';
import { initPrivacy } from './scroll/privacy.ts';
import type { MediaScope } from './motion.ts';
import type { Controllers } from './interactions.ts';
import { initEcosystem } from './scroll/ecosystem.ts';
import { initCloud } from './scroll/cloud.ts';
import { initOutro } from './scroll/outro.ts';

export function initScrollytelling(mm: MediaScope, ui: Controllers) {
  initReveals(mm);
  initContrast(mm);
  initFlow(mm, ui);
  initPrivacy(mm, ui.privacy);
  initEcosystem(mm, ui.tabs);
  initCloud(mm);
  initOutro(mm);
}

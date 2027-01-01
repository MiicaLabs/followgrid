import { actions } from "./actions";
import { aiSettings } from "./aiSettings";
import { exportDialog } from "./exportDialog";
import { format } from "./format";
import { home } from "./home";
import { meeting } from "./meeting";
import { messages } from "./messages";
import { onboarding } from "./onboarding";
import { popover } from "./popover";
import { settings } from "./settings";
import { sidebar } from "./sidebar";

/** English UI text, one file per screen. Its shape is the contract every other language follows. */
export const en = {
  ...format,
  ...sidebar,
  ...home,
  ...meeting,
  ...exportDialog,
  ...actions,
  ...settings,
  ...aiSettings,
  ...onboarding,
  ...popover,
  ...messages,
};

export type Messages = typeof en;

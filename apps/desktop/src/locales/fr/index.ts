import type { Messages } from "../en";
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

export const fr: Messages = {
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

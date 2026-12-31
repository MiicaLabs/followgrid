import { TabsList as UiTabsList, TabsPanel as UiTabsPanel, TabsTab as UiTabsTab } from "@ui-sdk/solid/tabs";
import { styled } from "./styled";

export { Tabs } from "@ui-sdk/solid/tabs";

/** A 38 high track holding 32 high pills. */
export const TabsList = styled(
  UiTabsList,
  "inline-flex h-9.5 w-fit flex-nowrap gap-0.5 rounded-pill border-0 bg-fill-lane p-0.75",
);

/** The selected tab lies on the track, with a shadow. Forced colours drop both, so it keeps a system highlight. */
export const TabsTab = styled(
  UiTabsTab,
  "m-0 h-8 cursor-default rounded-pill border-0 bg-transparent px-3.5 text-item text-text-secondary select-none " +
    "hover:text-text-primary data-selected:bg-surface-canvas data-selected:text-label data-selected:text-text-primary " +
    "data-selected:shadow-segment forced-colors:data-selected:bg-[Highlight] " +
    "forced-colors:data-selected:text-[HighlightText] forced-colors:data-selected:forced-color-adjust-none",
);

export const TabsPanel = styled(UiTabsPanel, "pt-4");

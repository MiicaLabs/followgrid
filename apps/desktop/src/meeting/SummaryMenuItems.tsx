import { Show } from "solid-js";
import { MenuItem } from "../components/Menu";
import { t } from "../i18n";

/** What can be done with a written summary, in its own menu and in the meeting's. */
export function SummaryMenuItems(props: { ready: boolean }) {
  return (
    <>
      <MenuItem value="copy">{t().summary.copy}</MenuItem>
      <Show when={props.ready}>
        <MenuItem value="regenerate">{t().repair.regenerate}</MenuItem>
      </Show>
    </>
  );
}

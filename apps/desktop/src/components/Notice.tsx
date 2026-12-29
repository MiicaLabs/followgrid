import type { JSX } from "@solidjs/web";
import { Icon } from "./Icon";

/** A message with an alert icon, so the state never rests on colour alone. */
export function Notice(props: { role: "alert" | "status"; title?: string; children: JSX.Element }) {
  return (
    <p class="notice" role={props.role} title={props.title}>
      <Icon name="triangle-alert" size={14} />
      {props.children}
    </p>
  );
}

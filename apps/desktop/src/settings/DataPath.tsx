import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { For, Show } from "solid-js";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { presets, providerLabel } from "../main/providers";
import { placeOf, type Place } from "../rules/privacy";

const NODE = "flex min-w-0 flex-1 flex-col gap-1 rounded-group border px-4.5 py-4 [&>.icon]:mb-1";
const LOOK: Record<Place, string> = {
  here: "border-border-hairline",
  cloud: "border-text-primary bg-text-primary text-text-inverse",
  off: "border-border-hairline text-text-muted",
};

/** Where each step of a meeting takes place: in black, the ones that send something off this Mac. */
export function DataPath(props: { settings: AiSettingsDto }) {
  const provider = (url: string | null) => {
    const preset = presets.find((known) => known.url === url);
    const region = preset && (preset.eu ? t().ai.europe : t().ai.unitedStates);
    return [providerLabel(url) ?? t().repair.theProvider, region].filter(Boolean).join(" · ");
  };
  const steps = () => {
    const place = placeOf(props.settings);
    return [
      { name: t().popover.recording, place: "here" as const, url: null },
      { name: t().ai.speechTitle, place: place.speech, url: props.settings.stt_base_url },
      { name: t().ai.summaryTitle, place: place.summary, url: props.settings.base_url },
    ];
  };
  return (
    <ol class="m-0 flex list-none p-0">
      <For each={steps()}>
        {(step, index) => (
          <>
            <Show when={index() > 0}>
              <li class="w-6 flex-none self-center border-t border-border-control" role="presentation" />
            </Show>
            <li class={`${NODE} ${LOOK[step.place]}`}>
              <Icon name={step.place === "cloud" ? "cloud" : "laptop"} size={18} />
              <strong class="text-label">{step.name}</strong>
              <span class={`text-meta ${step.place === "here" ? "text-text-muted" : ""}`}>
                {step.place === "cloud" ? provider(step.url) : step.place === "here" ? t().ai.onThisMac : t().ai.stepOff}
              </span>
            </li>
          </>
        )}
      </For>
    </ol>
  );
}

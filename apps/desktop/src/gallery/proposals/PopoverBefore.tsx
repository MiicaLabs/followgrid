import { Button } from "@ui-sdk/solid/button";
import { Show } from "solid-js";
import type { AudioSourceDto } from "@followgrid/protocol-ts";
import { Icon } from "../../components/Icon";
import { WaveformBefore } from "./WaveformBefore";

interface PopoverBeforeProps {
  capturing: boolean;
  paused: boolean;
  title: string;
  history: Record<AudioSourceDto, number[]>;
  /** The line under the controls, empty when there is none. */
  status: string;
}

const Legend = () => (
  <div class="popover-legend">
    <span class="legend" data-source="mic">
      Ma voix
    </span>
    <span class="legend" data-source="system">
      Audio système
    </span>
  </div>
);

/** The popover the app had, drawn still. */
export function PopoverBefore(props: PopoverBeforeProps) {
  return (
    <main class="popover">
      <Show
        when={props.capturing}
        fallback={
          <>
            <header class="popover-head">
              <strong class="popover-title">Followgrid</strong>
            </header>
            <section class="idle-hero">
              <strong class="idle-title">Prêt pour votre prochaine réunion</strong>
              <p class="idle-lead">Enregistre votre voix et le son de l'ordinateur, sans bot dans l'appel.</p>
              <Legend />
            </section>
            <Button class="capture" data-variant="solid" data-size="lg">
              <span class="capture-dot" aria-hidden="true" />
              Lancer la capture
            </Button>
          </>
        }
      >
        <header class="popover-head">
          <span class="rec" data-paused={props.paused ? "" : undefined}>
            {props.paused ? "En pause" : "REC"}
          </span>
          <strong class="popover-title">{props.title}</strong>
          <time class="popover-timer">12:48</time>
        </header>
        <section class="popover-wave" aria-label="Niveaux audio">
          <WaveformBefore mic={props.paused ? [] : props.history.mic} system={props.paused ? [] : props.history.system} />
          <Legend />
        </section>
        <div class="controls">
          <button type="button" class="ctrl" aria-label={props.paused ? "Reprendre la capture" : "Mettre en pause"}>
            <Icon name={props.paused ? "play" : "pause"} filled />
          </button>
          <button type="button" class="ctrl ctrl-wide ctrl-stop" aria-label="Arrêter la capture">
            Arrêter
          </button>
        </div>
      </Show>
      <Show when={props.status}>
        <p class="status">{props.status}</p>
      </Show>
    </main>
  );
}

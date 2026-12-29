import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import type { AudioSourceDto, SegmentDto } from "@followgrid/protocol-ts";
import { createSignal, For, Show, untrack } from "solid-js";
import { Icon } from "../../components/Icon";
import { clock } from "../../main/time";
import { laneBars, lineAt, moments, visibleLines } from "../../main/transcriptView";
import { DURATION, NOTES, PEOPLE, SEGMENTS, WHO } from "./data";
import "./speakers.css";

/** Those heard through the call, when they could not be told apart. */
const UNKNOWN = "Participants à l'appel";

const spoken = (lines: SegmentDto[]) => lines.reduce((sum, line) => sum + line.end_ms - line.start_ms, 0);

/**
 * One thin lane per voice, named: blue is the user's microphone, orange everyone heard through the
 * call. Without `names`, the call's sound stays in one lane.
 */
function Lanes(props: { names?: string[] }) {
  const voices = (): { name: string; source: AudioSourceDto; lines: SegmentDto[] }[] =>
    props.names
      ? props.names.map((name, person) => ({
          name,
          source: person === 0 ? "mic" : "system",
          lines: SEGMENTS.filter((_, i) => WHO[i] === person),
        }))
      : (["mic", "system"] as const).map((source) => ({
          name: source === "mic" ? PEOPLE[0]! : UNKNOWN,
          source,
          lines: SEGMENTS.filter((line) => line.source === source),
        }));
  const share = (lines: SegmentDto[]) => Math.round((spoken(lines) / spoken(SEGMENTS)) * 100);
  return (
    <button
      type="button"
      class="prop-lanes"
      aria-label={`Qui a parlé quand : ${voices()
        .map((voice) => `${voice.name} ${share(voice.lines)} %`)
        .join(", ")}. Cliquez pour vous y rendre`}
    >
      <For each={voices()}>
        {(voice) => (
          <span class="prop-lane" data-source={voice.source}>
            <span class="prop-lane-name">{voice.name}</span>
            <span class="prop-lane-track">
              <For each={laneBars(voice.lines, voice.source, DURATION)}>
                {(bar) => <i style={{ left: `${bar.left * 100}%`, width: `${bar.width * 100}%` }} />}
              </For>
            </span>
            <span class="prop-lane-share">{share(voice.lines)} %</span>
          </span>
        )}
      </For>
    </button>
  );
}

/** The top of a meeting. `people` come once the call is transcribed and they have been told apart. */
export function MeetingHead(props: { title: string; meta: string; people?: string[] }) {
  return (
    <header class="prop-head">
      <div class="prop-meta">
        <p class="meeting-meta">
          {props.meta}
          {props.people ? ` · ${props.people.length} personnes` : ""}
        </p>
        <span class="prop-local">
          <Icon name="lock" size={14} />
          Capturé localement
        </span>
      </div>
      <div class="title-row">
        <h1>{props.title}</h1>
        <button type="button" class="icon-button" aria-label="Renommer la réunion">
          <Icon name="pencil" />
        </button>
      </div>
      <Show when={props.people}>{(people) => <Lanes names={people()} />}</Show>
    </header>
  );
}

/** The lanes and the sentence that says why there is no count. */
export function UnknownPeople() {
  return (
    <div class="prop-unknown">
      <Lanes />
      <p class="prop-hint">
        Les personnes de l'appel n'ont pas pu être distinguées : leurs paroles sont réunies sous « {UNKNOWN} ».
      </p>
    </div>
  );
}

/** The names after one person's rename. */
export const renamed = (names: string[], person: number, name: string) => names.map((old, i) => (i === person ? name : old));

interface TurnsProps {
  names: string[];
  onRename?: (person: number, name: string) => void;
  /** An excerpt: only these lines, without search or filter. */
  lines?: number[];
  /** The line whose rename field is already open, in a still mock. */
  open?: number;
  unknown?: boolean;
}

/** The transcript: who said each turn, and the field that names a person for the whole meeting. */
export function Turns(props: TurnsProps) {
  const [editing, setEditing] = createSignal(untrack(() => props.open) ?? null);
  const [query, setQuery] = createSignal("");
  const [who, setWho] = createSignal("all");
  let clicked = false;
  const shown = () =>
    props.lines ??
    visibleLines(SEGMENTS, query(), "all").filter((i) => who() === "all" || WHO[i] === Number(who()));
  const voices = () => [
    { value: "all", label: "Tout le monde" },
    ...props.names.map((label, person) => ({ value: String(person), label })),
  ];
  const close = (form: HTMLElement) => {
    const name = form.parentElement?.querySelector<HTMLElement>(".prop-name");
    setEditing(null);
    name?.focus();
  };

  return (
    <section class="transcript" aria-label="Transcription">
      <Show when={!props.lines}>
        <div class="transcript-filters">
          <label class="search">
            <Icon name="search" size={14} />
            <input
              type="search"
              aria-label="Rechercher dans la transcription"
              placeholder="Rechercher dans la transcription"
              value={query()}
              onInput={(event) => setQuery(event.currentTarget.value)}
            />
          </label>
          <Select value={who()} onValueChange={(value) => setWho(String(value))} items={voices()}>
            <SelectTrigger aria-label="Qui parle">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <For each={voices()}>{(voice) => <SelectItem value={voice.value}>{voice.label}</SelectItem>}</For>
            </SelectContent>
          </Select>
          <span class="engine">Transcription sur ce Mac</span>
        </div>
      </Show>
      <ol>
        <For each={shown()} fallback={<li class="prop-hint">Aucun résultat</li>}>
          {(index) => {
            const line = SEGMENTS[index]!;
            const person = WHO[index]!;
            const name = () => (props.unknown && person > 0 ? UNKNOWN : props.names[person]!);
            return (
              <li class="line-item">
                <div class="line" data-source={line.source} data-active={!props.lines && index === 1 ? "" : undefined}>
                  <div class="line-head">
                    <Show when={!props.unknown && person > 0} fallback={<span class="speaker">{name()}</span>}>
                      <button
                        type="button"
                        class="speaker prop-name"
                        aria-label={`${name()}, renommer`}
                        aria-expanded={editing() === index ? "true" : "false"}
                        onClick={() => {
                          clicked = true;
                          setEditing(index);
                        }}
                      >
                        {name()}
                      </button>
                    </Show>
                    <button type="button" class="line-time">
                      {clock(line.start_ms).padStart(5, "0")}
                    </button>
                    <Show when={editing() === index}>
                      <form
                        class="prop-rename"
                        aria-label={`Renommer ${name()}`}
                        onSubmit={(event) => {
                          event.preventDefault();
                          const value = String(new FormData(event.currentTarget).get("name")).trim();
                          if (value) props.onRename?.(person, value);
                          close(event.currentTarget);
                        }}
                        onKeyDown={(event) => event.key === "Escape" && close(event.currentTarget)}
                      >
                        <label>
                          Nom de cette personne
                          <Input
                            name="name"
                            defaultValue={name()}
                            data-g-state={props.open === index ? "Focus" : undefined}
                            ref={(element: HTMLInputElement) => clicked && requestAnimationFrame(() => element.select())}
                          />
                        </label>
                        <p class="prop-hint">Appliqué à toute la réunion.</p>
                        <div class="prop-rename-buttons">
                          <Button data-size="sm" type="button" onClick={(event: MouseEvent) => close((event.currentTarget as HTMLElement).closest("form")!)}>
                            Annuler
                          </Button>
                          <Button data-size="sm" data-variant="solid" type="submit">
                            Renommer
                          </Button>
                        </div>
                      </form>
                    </Show>
                  </div>
                  <span class="line-text">{line.text}</span>
                </div>
                <For each={moments(NOTES).filter((note) => !props.lines && lineAt(SEGMENTS, note.timestamp_ms) === index)}>
                  {(note) => (
                    <span class="badge" data-tone="human">
                      {note.tag === "decision" ? "Décision" : "Repère"} · notée par vous
                    </span>
                  )}
                </For>
              </li>
            );
          }}
        </For>
      </ol>
    </section>
  );
}

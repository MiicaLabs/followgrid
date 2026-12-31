import { For } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { ActionCards } from "../actions/ActionCards";
import { Summary } from "../meeting/Summary";
import { Transcript } from "../meeting/Transcript";
import { SAMPLE_AI, preparing, SAMPLE_SUMMARY, SAMPLE_SEGMENTS, SAMPLE_MARKS } from "./samples";
import { Section, Specimen } from "./Section";

/** The transcript and the summary, in each of their states. */
export function MeetingViews() {
  return (
    <Section id="cartes" title="Transcription et compte rendu" note="Penpot : Ligne de transcription (Vous / Participants à l'appel x Repos / Lecture) et Carte de compte rendu (Prêt / Génération / Échec).">
      <Specimen label="Ligne de transcription">
        <ol class="transcript w-144">
          <For each={[["mic", false], ["mic", true], ["system", false], ["system", true]] as const}>
            {([source, active]) => (
              <li class="line" data-source={source} data-active={active ? "" : undefined}>
                <div class="line-head">
                  <span class="speaker">{source === "mic" ? "Vous" : "Participants à l'appel"}</span>
                  <button type="button" class="line-time">
                    04:32
                  </button>
                  {active ? <span class="line-playing">Lecture en cours</span> : null}
                </div>
                <span class="line-text">On s'engage à livrer la maquette vendredi.</span>
              </li>
            )}
          </For>
        </ol>
      </Specimen>
      <Specimen label="Onglet Transcription · Réunion prête (3.2)">
        <div class="@container/detail w-160 max-w-full">
          <Transcript
            segments={SAMPLE_SEGMENTS}
            notes={SAMPLE_MARKS}
            active={1}
            playing={false}
            meeting={{ status: "ready", voices_mixed: false, transcript_engine: "local" } as MeetingDto}
            onSeek={() => undefined}
            onOpenSettings={() => undefined}
            onTranscribe={() => undefined}
          />
        </div>
      </Specimen>
      <Specimen label="Carte de compte rendu · Prêt">
        <Summary
          summary={SAMPLE_SUMMARY}
          meeting={{ status: "ready" } as MeetingDto}
          settings={null}
          onSeek={() => undefined}
          onOpenSettings={() => undefined}
          onSummarize={() => undefined}
        />
      </Specimen>
      <Specimen label="Préparation · Transcription en cours (3.3A)">
        <div class="@container/detail w-160 max-w-full">
          <div class="column">
              <Summary
                summary={null}
                meeting={preparing("transcribing")}
                settings={SAMPLE_AI}
                onSeek={() => undefined}
                onOpenSettings={() => undefined}
                onSummarize={() => undefined}
              />
            <ActionCards cards={[]} onCard={() => undefined} />
          </div>
        </div>
      </Specimen>
      <Specimen label="Préparation · Compte rendu en cours (3.3B)">
        <div class="@container/detail w-160 max-w-full">
          <div class="column">
              <Summary
                summary={null}
                meeting={preparing("summarizing")}
                settings={SAMPLE_AI}
                onSeek={() => undefined}
                onOpenSettings={() => undefined}
                onSummarize={() => undefined}
              />
            <ActionCards cards={[]} onCard={() => undefined} />
          </div>
        </div>
      </Specimen>
      <Specimen label="Réparation · Audio non transcrit (3.4 A)">
        <div class="@container/detail w-160 max-w-full" style={{ width: "452px" }}>
          <Transcript
            segments={[]}
            notes={[]}
            active={-1}
            playing={false}
            meeting={
              {
                status: "ready",
                transcript_state: "failed",
                voices_mixed: true,
                started_at_ms: 0,
                ended_at_ms: 25 * 60_000,
              } as MeetingDto
            }
            onSeek={() => undefined}
            onOpenSettings={() => undefined}
            onTranscribe={() => undefined}
          />
        </div>
      </Specimen>
      <Specimen label="Réparation · Échec du compte rendu (3.4 B)">
        <div class="@container/detail w-160 max-w-full" style={{ width: "452px" }}>
          <Summary
            summary={null}
            meeting={{ status: "ready", summary_state: "failed", summary_failure: "timeout" } as MeetingDto}
            settings={SAMPLE_AI}
            onSeek={() => undefined}
            onOpenSettings={() => undefined}
            onSummarize={() => undefined}
          />
        </div>
      </Specimen>
    </Section>
  );
}

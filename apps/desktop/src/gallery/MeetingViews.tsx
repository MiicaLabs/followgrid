import type { MeetingDto } from "@followgrid/protocol-ts";
import { ActionCards } from "../actions/ActionCards";
import { Summary } from "../meeting/Summary";
import { Transcript } from "../meeting/Transcript";
import { SAMPLE_AI, preparing, SAMPLE_SUMMARY, SAMPLE_SEGMENTS, SAMPLE_MARKS } from "./samples";
import { Section, Specimen } from "./Section";

/** The transcript and the summary, in each of their states. */
export function MeetingViews() {
  return (
    <Section id="cartes" title="Transcription et compte rendu" note="La transcription avec un tour lu, le compte rendu, et ce qui prend leur place.">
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
            onDelete={() => undefined}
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
                onMenu={() => undefined}
                onDelete={() => undefined}
        />
      </Specimen>
      <Specimen label="Préparation · Transcription en cours (3.3A)">
        <div class="@container/detail w-160 max-w-full">
          <div class="flex flex-col gap-9">
              <Summary
                summary={null}
                meeting={preparing("transcribing")}
                settings={SAMPLE_AI}
                onSeek={() => undefined}
                onOpenSettings={() => undefined}
                onSummarize={() => undefined}
                onMenu={() => undefined}
                onDelete={() => undefined}
              />
            <ActionCards cards={[]} onCard={() => undefined} />
          </div>
        </div>
      </Specimen>
      <Specimen label="Préparation · Compte rendu en cours (3.3B)">
        <div class="@container/detail w-160 max-w-full">
          <div class="flex flex-col gap-9">
              <Summary
                summary={null}
                meeting={preparing("summarizing")}
                settings={SAMPLE_AI}
                onSeek={() => undefined}
                onOpenSettings={() => undefined}
                onSummarize={() => undefined}
                onMenu={() => undefined}
                onDelete={() => undefined}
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
            onDelete={() => undefined}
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
                onMenu={() => undefined}
                onDelete={() => undefined}
          />
        </div>
      </Specimen>
    </Section>
  );
}

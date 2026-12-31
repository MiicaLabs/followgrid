import type { MeetingDto } from "@followgrid/protocol-ts";
import { Show } from "solid-js";
import { Button } from "../components/Button";
import { CARD } from "../components/card";
import { t } from "../i18n";
import {
  dayLabel,
  displayTitle,
  durationLabel,
  failureLabel,
  meetingLength,
  nearDay,
  preparationLabel,
  startTime,
} from "../rules/format";
import { sentenceCase } from "../rules/time";
import type { Digest } from "../sidebar/digest";

/** The latest finished call: what it was about, or where its summary is, and the way in. */
export function LatestMeeting(props: { meeting: MeetingDto; digest: Digest | undefined; onOpen: () => void }) {
  const overview = () => props.digest?.summary?.overview;
  const about = () =>
    props.meeting.preparation
      ? preparationLabel(props.meeting.preparation)
      : (overview() ?? sentenceCase(failureLabel(props.meeting) ?? ""));
  const when = () => {
    const { started_at_ms: start } = props.meeting;
    const today = nearDay(start, Date.now()) === t().format.today;
    const length = meetingLength(props.meeting);
    return [t().home.latest, !today && dayLabel(start), startTime(props.meeting), length !== null && durationLabel(length)]
      .filter(Boolean)
      .join(" · ");
  };
  return (
    <section class={`${CARD} flex min-w-0 flex-col items-start gap-4 p-8`}>
      <p class="text-meta text-text-muted">{when()}</p>
      <h2 class="text-section wrap-anywhere">{displayTitle(props.meeting.title)}</h2>
      <Show when={about()}>{(text) => <p class="line-clamp-4">{text()}</p>}</Show>
      <Button class="mt-1" onClick={props.onOpen}>
        {overview() === undefined ? t().actions.openMeeting : t().home.openSummary}
      </Button>
    </section>
  );
}

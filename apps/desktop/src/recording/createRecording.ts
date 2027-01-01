import { createSignal } from "solid-js";
import type { Event, Warning } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { dispatch, dispatchExpecting, getCapture } from "../ipc";
import { defaultMeetingTitle } from "../rules/format";
import { warningProblem } from "../rules/problems";
import { createRecordingClock } from "./recordingClock";

/** A sound that stopped reaching the recording, for as long as it lasts. */
const lasts = (code: string) => code.startsWith("capture_") && code !== "capture_source_restored";

/** The call being recorded, wherever it was started from; `fail` is told of a command that did not work. */
export function createRecording(fail: (failure: unknown) => void) {
  const [meeting, setMeeting] = createSignal<string | null>(null);
  const [paused, setPaused] = createSignal(false);
  const [stopping, setStopping] = createSignal(false);
  const [captureWarning, setCaptureWarning] = createSignal<Warning | null>(null);
  const clock = createRecordingClock();

  const warning = () => {
    const current = captureWarning();
    if (!current) return null;
    return t().problems[warningProblem(current.code, current.message).id];
  };

  /** Takes the state the daemon gives when the meetings are read. */
  const read = async (id: string | null) => {
    setMeeting(id);
    try {
      const capture = await getCapture();
      setPaused(capture?.paused ?? false);
      clock.set(capture?.elapsed_ms ?? 0, capture !== null && !capture.paused);
    } catch (failure) {
      fail(failure);
    }
  };

  const control = async (type: "meeting_pause" | "meeting_stop") => {
    try {
      await dispatch({ type });
    } catch (failure) {
      fail(failure);
    }
  };

  /** The daemon saves the recording before it answers: the controls wait with it. */
  const stop = async () => {
    if (stopping()) return;
    setStopping(true);
    await control("meeting_stop");
    setStopping(false);
  };

  let startInFlight = false;
  /** Starts a call and gives its id; null when it did not start or another start is under way. */
  const start = async (): Promise<string | null> => {
    if (startInFlight) return null;
    startInFlight = true;
    setCaptureWarning(null);
    try {
      const reply = await dispatchExpecting({ type: "meeting_start", title: defaultMeetingTitle() }, "meeting");
      setMeeting(reply.data.id);
      return reply.data.id;
    } catch (failure) {
      fail(failure);
      return null;
    } finally {
      startInFlight = false;
    }
  };

  const follow = (event: Event) => {
    if (event.type === "meeting_started") {
      setMeeting(event.meeting_id);
      clock.set(0, true);
    }
    if (event.type === "meeting_paused") {
      setPaused(event.paused);
      clock.set(clock.recorded(), !event.paused);
      if (!event.paused) setCaptureWarning((current) => (current?.code === "capture_resume_failed" ? null : current));
    }
    if (event.type === "meeting_stopped") {
      setMeeting(null);
      setPaused(false);
      setCaptureWarning(null);
    }
    if (event.type === "warning" && event.code.startsWith("capture_")) {
      setCaptureWarning(lasts(event.code) ? { code: event.code, message: event.message } : null);
    }
  };

  /** The live card on screen already says it. A failure is said apart too, with its details. */
  const inCard = (event: Warning) =>
    lasts(event.code) && warningProblem(event.code, event.message).tone === "warning" && meeting() !== null;

  return {
    meeting,
    paused,
    stopping,
    warning,
    elapsedMs: clock.elapsedMs,
    read,
    start,
    togglePause: () => void control("meeting_pause"),
    stop,
    follow,
    inCard,
  };
}

export type Recording = ReturnType<typeof createRecording>;

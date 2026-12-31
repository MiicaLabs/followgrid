const LOOKS = {
  recording: "bg-audio-system motion-safe:animate-pulse",
  paused: "bg-text-disabled",
};

/** The recording dot: on the button that starts a call, then beside its clock, where it pulses. */
export function RecDot(props: { state?: keyof typeof LOOKS }) {
  return (
    <span
      class={`size-2.25 flex-none rounded-pill ${props.state ? LOOKS[props.state] : "bg-audio-system"}`}
      aria-hidden="true"
    />
  );
}

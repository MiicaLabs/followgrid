const LIGHTS =
  "before:absolute before:-top-[22%] before:-left-[14%] before:aspect-square before:w-[calc(38%+var(--orb-share)*1%)] " +
  "before:rounded-full before:blur-[calc(var(--orb-size)*0.11)] " +
  "before:bg-[radial-gradient(circle_at_60%_60%,color-mix(in_srgb,var(--color-audio-me)_50%,var(--color-surface-canvas)),var(--color-audio-me)_55%)] " +
  "after:absolute after:-right-[22%] after:-bottom-[26%] after:aspect-square after:w-[calc(138%-var(--orb-share)*1%)] " +
  "after:rounded-full after:blur-[calc(var(--orb-size)*0.11)] " +
  "after:bg-[radial-gradient(circle_at_35%_35%,var(--color-sphere-pink),var(--color-audio-system)_48%)]";

const STATES = {
  recording: "motion-safe:before:animate-drift motion-safe:after:animate-drift-back",
  interrupted: "opacity-35 grayscale",
};

/** Who spoke, at a glance: blue grows with your share of the talk (0 to 100), orange with the call's.
    It is decoration: the voice lanes give the figures. */
export function AudioOrb(props: { share: number; size: number; state?: keyof typeof STATES }) {
  return (
    <span
      class={`relative isolate block size-(--orb-size) flex-none overflow-hidden rounded-full bg-sphere-peach ${LIGHTS} ${
        props.state ? STATES[props.state] : ""
      }`}
      style={{ "--orb-size": `${props.size}px`, "--orb-share": `${props.share}` }}
      aria-hidden="true"
    />
  );
}

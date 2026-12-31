/** Who spoke, at a glance: blue grows with your share of the talk (0 to 100), orange with the call's.
    It is decoration: the voice lanes give the figures. */
export function AudioOrb(props: { share: number; size: number; state?: "recording" | "interrupted" }) {
  return (
    <span
      class="audio-orb"
      data-state={props.state}
      style={{ "--orb-size": `${props.size}px`, "--orb-share": `${props.share}` }}
      aria-hidden="true"
    />
  );
}

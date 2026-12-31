import { audioUrl } from "../ipc";
import type { Player } from "./createPlayer";

/** The element that plays the recording; the player bar shows its controls. */
export function MeetingAudio(props: { meetingId: string; player: Player }) {
  return (
    <audio
      hidden
      ref={(element) => props.player.attach(element)}
      preload="metadata"
      src={audioUrl(props.meetingId)}
      onTimeUpdate={(event) => props.player.setPlayedMs(event.currentTarget.currentTime * 1000)}
      onLoadedMetadata={() => props.player.onMetadata()}
      onDurationChange={(event) => {
        const seconds = event.currentTarget.duration;
        props.player.setDurationMs(Number.isFinite(seconds) ? seconds * 1000 : 0);
      }}
      onPlay={() => props.player.setPlaying(true)}
      onPause={() => props.player.setPlaying(false)}
      onEnded={() => props.player.setPlaying(false)}
      onError={() => props.player.fail()}
    />
  );
}

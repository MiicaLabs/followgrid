import { For } from "solid-js";
import { AudioOrb } from "../components/AudioOrb";
import { LevelMeter } from "../components/LevelMeter";
import { PlayerBar } from "../meeting/PlayerBar";
import { Section, Specimen } from "./Section";

/** What shows sound: levels and the player. */
export function AudioViews() {
  return (
    <Section id="audio" title="Audio" note="Seul endroit où le bleu (ma voix) et l'orange (audio système) sont autorisés.">
      <Specimen label="Empreinte sonore · part de votre voix, enregistrement, liste, interrompue">
        <AudioOrb share={75} size={148} />
        <AudioOrb share={45} size={148} />
        <AudioOrb share={15} size={148} />
        <AudioOrb share={40} size={220} state="recording" />
        <AudioOrb share={40} size={30} />
        <AudioOrb share={20} size={30} />
        <AudioOrb share={50} size={30} state="interrupted" />
      </Specimen>
      <Specimen label="Niveaux">
        <div class="flex w-80 flex-col gap-2">
          <LevelMeter source="mic" value={62} label="Ma voix" />
          <LevelMeter source="system" value={35} label="Audio système" />
        </div>
      </Specimen>
      <For each={["macos", "windows", "linux"] as const}>
        {(os) => (
          <Specimen label={`Barre de lecture · ${os}`}>
            <div class="w-128 [&_.player-dock]:static! [&_.player-dock]:m-0! [&_.player-dock]:before:hidden!">
              <PlayerBar playable playing={false} playedMs={72_000} durationMs={252_000} rate={1} onToggle={() => {}} onBack={() => {}} onRate={() => {}} onSeek={() => {}} os={os} />
            </div>
          </Specimen>
        )}
      </For>
    </Section>
  );
}

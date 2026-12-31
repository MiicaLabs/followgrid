import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import { For } from "solid-js";
import { AudioOrb } from "../components/AudioOrb";
import { PlayerBar } from "../meeting/PlayerBar";
import { Section, Specimen } from "./Section";

const WAVE = [14, 22, 30, 18, 36, 28, 40, 24, 32, 20, 38, 26, 16, 34, 42, 30, 22, 36, 18, 28, 40, 24, 14, 32, 38, 20, 26, 34, 16, 30, 22, 36, 28, 18, 40, 24, 32, 14, 26, 38];

function DualWave() {
  return (
    <svg class="wave wave-dual" viewBox="0 0 200 48" preserveAspectRatio="none" aria-hidden="true">
      <For each={WAVE}>
        {(height, index) => (
          <>
            <rect class="wave-voice" x={index() * 5} y={24 - height / 2} width="2" height={height / 2} rx="1" />
            <rect class="wave-system" x={index() * 5} y={24} width="2" height={WAVE[(index() * 7) % WAVE.length]! / 2} rx="1" />
          </>
        )}
      </For>
    </svg>
  );
}

/** What shows sound: levels, waves and the player. */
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
        <div class="g-meters">
          <Meter data-source="mic" value={62}>
            <MeterLabel>
              Ma voix
            </MeterLabel>
            <MeterTrack>
              <MeterIndicator />
            </MeterTrack>
          </Meter>
          <Meter data-source="system" value={35}>
            <MeterLabel>
              Audio système
            </MeterLabel>
            <MeterTrack>
              <MeterIndicator />
            </MeterTrack>
          </Meter>
        </div>
      </Specimen>
      <Specimen label="Forme d'onde · Active et Atténuée">
        <figure class="g-figure" style={{ opacity: "var(--opacity-disabled)" }}>
          <DualWave />
        </figure>
        <figure class="g-figure">
          <DualWave />
          <figcaption>
            <span class="legend" data-source="mic">Ma voix</span>
            <span class="legend" data-source="system">Audio système</span>
            <span class="badge">Sur ce Mac</span>
          </figcaption>
        </figure>
      </Specimen>
      <For each={["macos", "windows", "linux"] as const}>
        {(os) => (
          <Specimen label={`Barre de lecture · ${os}`}>
            <div class="g-player">
              <PlayerBar playable playing={false} playedMs={72_000} durationMs={252_000} rate={1} onToggle={() => {}} onBack={() => {}} onRate={() => {}} onSeek={() => {}} os={os} />
            </div>
          </Specimen>
        )}
      </For>
    </Section>
  );
}

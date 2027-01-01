import { createSignal, For } from "solid-js";
import { AppToasts } from "../components/Toasts";
import { ActionViews } from "./ActionViews";
import { AudioViews } from "./AudioViews";
import { Buttons } from "./Buttons";
import { Controls } from "./Controls";
import { ExportView } from "./ExportView";
import { Feedback } from "./Feedback";
import { Fields } from "./Fields";
import { Foundations } from "./Foundations";
import { MeetingViews } from "./MeetingViews";
import { Screens } from "./Screens";

const SECTIONS = [
  ["couleurs", "Couleurs"],
  ["typographie", "Typographie"],
  ["formes", "Formes"],
  ["icones", "Icônes"],
  ["boutons", "Boutons"],
  ["etiquettes", "Étiquettes"],
  ["champs", "Champs"],
  ["controles", "Contrôles"],
  ["retours", "Retours"],
  ["audio", "Audio"],
  ["cartes", "Cartes"],
  ["actions", "Actions"],
  ["ecrans", "Écrans"],
  ["export", "Export"],
] as const;

/** The design system page: one component per family. */
export function Gallery() {
  const [lastChoice, setLastChoice] = createSignal("—");

  return (
    <div class="mx-auto flex max-w-288 flex-col gap-16 px-6 pt-8 pb-16">
      <header class="flex flex-col gap-4">
        <div>
          <h1 class="text-section">Design system Followgrid</h1>
          <p class="text-meta text-text-muted">
            Aperçu des tokens et des composants tels que l'application desktop les utilise. L'application est en thème clair uniquement.
          </p>
        </div>
        <nav class="flex flex-wrap gap-2" aria-label="Sections">
          <For each={SECTIONS}>
            {([id, title]) => (
              <a
                class="rounded-pill border border-border-hairline px-3 py-1 text-meta text-text-secondary no-underline hover:bg-fill-hover"
                href={`#${id}`}
              >
                {title}
              </a>
            )}
          </For>
        </nav>
      </header>

      <Foundations />
      <Buttons />
      <Fields />
      <Controls onChoice={setLastChoice} />
      <Feedback lastChoice={lastChoice()} onChoice={setLastChoice} />
      <AudioViews />
      <MeetingViews />
      <ActionViews />
      <Screens />
      <ExportView onChoice={setLastChoice} />

      <AppToasts />
    </div>
  );
}

import { OverlayHost } from "@ui-sdk/solid/overlays";
import { Toast, ToastAction, ToastRegion, ToastTitle } from "@ui-sdk/solid/toast";
import { createSignal } from "solid-js";
import { AppToasts } from "../components/Toasts";
import { ActionViews } from "./ActionViews";
import { AudioViews } from "./AudioViews";
import { Buttons } from "./Buttons";
import { Controls } from "./Controls";
import { ExportView } from "./ExportView";
import { Feedback, toaster } from "./Feedback";
import { Fields } from "./Fields";
import { Foundations } from "./Foundations";
import { MeetingViews } from "./MeetingViews";
import { Screens } from "./Screens";
import { TokensV1 } from "./TokensV1";

/** The design system page: one component per family. */
export function Gallery() {
  const [lastChoice, setLastChoice] = createSignal("—");

  return (
    <div class="g-page">
      <header class="g-header">
        <div>
          <h1>Design system Followgrid</h1>
          <p class="g-note">
            Aperçu des tokens et des composants tels que l'application desktop les utilise. L'application est en thème clair uniquement.
          </p>
        </div>
        <nav class="g-toc" aria-label="Sections">
          <a href="#v1">Design v1</a>
          <a href="#couleurs">Couleurs</a>
          <a href="#typographie">Typographie</a>
          <a href="#formes">Formes</a>
          <a href="#icones">Icônes</a>
          <a href="#boutons">Boutons</a>
          <a href="#etiquettes">Étiquettes</a>
          <a href="#champs">Champs</a>
          <a href="#controles">Contrôles</a>
          <a href="#retours">Retours</a>
          <a href="#audio">Audio</a>
          <a href="#cartes">Cartes</a>
          <a href="#actions">Actions</a>
          <a href="#ecrans">Écrans</a>
          <a href="#export">Export</a>
        </nav>
      </header>

      <TokensV1 />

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

      <ToastRegion toaster={toaster}>
        {() => (
          <Toast>
            <ToastTitle />
            <ToastAction />
          </Toast>
        )}
      </ToastRegion>
      <AppToasts />
      <OverlayHost />
    </div>
  );
}

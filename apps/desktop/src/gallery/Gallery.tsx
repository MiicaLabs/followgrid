import { confirm } from "@ui-sdk/solid/alert-dialog";
import { Button } from "@ui-sdk/solid/button";
import { Checkbox, CheckboxIndicator } from "@ui-sdk/solid/checkbox";
import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@ui-sdk/solid/menu";
import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import { OverlayHost } from "@ui-sdk/solid/overlays";
import { Progress, ProgressIndicator, ProgressLabel, ProgressTrack, ProgressValue } from "@ui-sdk/solid/progress";
import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/solid/radio";
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/solid/segmented-control";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { Textarea } from "@ui-sdk/solid/textarea";
import { Toast, ToastAction, ToastRegion, ToastTitle, createToaster, toast as appToast } from "@ui-sdk/solid/toast";
import { AppToasts, showProblem } from "../components/Toasts";
import { warningProblem } from "../main/errorView";
import { DeleteDialog } from "../main/DeleteDialog";
import { Tooltip, TooltipContent, TooltipTrigger } from "@ui-sdk/solid/tooltip";
import type { JSX } from "@solidjs/web";
import { For, Show, createSignal } from "solid-js";
import type { ActionCardDto, ActionStateDto, AiSettingsDto, MeetingDto, MeetingSummaryDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import { ActionCardView } from "../components/ActionCardView";
import { PopoverView } from "../components/PopoverView";
import { Sidebar, type MeetingGroup } from "../components/Sidebar";
import { AiSettings } from "../main/AiSettings";
import { PermissionOnboarding } from "../main/PermissionOnboarding";
import { Moments } from "../main/Moments";
import { PlayerBar } from "../main/PlayerBar";
import { ActionCards } from "../main/ActionCards";
import { ActionsQueue } from "../main/ActionsQueue";
import { Summary } from "../main/Summary";
import { Transcript } from "../main/Transcript";
import { StatePill } from "../components/StatePill";
import { Icon } from "../components/Icon";
import { ExportDialog } from "../main/ExportDialog";
import { Notice } from "../components/Notice";
import { TokensV1 } from "./TokensV1";
import { Proposals } from "./proposals";

/** Turn-taking levels for the sample popover: the other side speaks, then me. */
const sampleHistory = {
  mic: Array.from({ length: 64 }, (_, i) => (i < 36 ? 0.05 : 0.3 + 0.6 * Math.abs(Math.sin(i / 2.3)))),
  system: Array.from({ length: 64 }, (_, i) => (i < 36 ? 0.3 + 0.6 * Math.abs(Math.sin(i / 1.7)) : 0.06)),
};

const BASE_COLORS = [
  ["surface-canvas", "Fond de page, cartes"],
  ["surface-sidebar", "Barre latérale, bandeaux"],
  ["surface-sunken", "Plaques d'icône, désactivé"],
  ["border-hairline", "Filets, contour des boutons"],
  ["border-strong", "Pistes"],
  ["text-primary", "Texte, boutons pleins, états actifs"],
  ["text-secondary", "Texte secondaire fort, libellés"],
  ["text-muted", "Aide, placeholders"],
  ["text-disabled", "Désactivé, jamais du texte à lire"],
  ["audio-me", "Produit : ma voix (micro)"],
  ["audio-system", "Produit : audio système, REC"],
] as const;

const DERIVED_COLORS = [
  ["border-control", "Bord des cases et boutons radio (3:1)"],
  ["danger", "Erreur, suppression"],
  ["success", "Succès (toujours avec icône ou libellé)"],
  ["warning", "Avertissement (toujours avec icône ou libellé)"],
] as const;

// Only what the v1 section above does not show.
const TYPE_SCALE = [
  ["32", "300 · Waldenburg", "Chaque fait renvoie à son audio"],
  ["20", "500 · Waldenburg", "Le produit propose, vous décidez"],
  ["12-5", "400 · Inter", "Aucun participant n'est ajouté à l'appel."],
  ["mono", "13 · Geist Mono", "04:12 · followgrid://play/m1?t=252"],
] as const;

const SPACES = [4, 8, 12, 16, 20, 24, 32, 40, 48, 64, 96] as const;
const RADII = [
  ["swatch", "2 · légende"],
  ["bar", "3 · barre de parole"],
  ["kbd", "5 · raccourcis"],
  ["tile", "6 · tuiles, code"],
  ["sm", "8 · petits éléments"],
  ["control", "10 · champs, cartes imbriquées"],
  ["group", "12 · menus, toasts"],
  ["panel", "16 · cartes"],
  ["card-lg", "20 · dialogues"],
  ["player", "22 · lecteur"],
  ["pill", "pilule · boutons"],
] as const;
const SHADOWS = ["card", "toolbar", "toast", "player", "player-macos", "player-windows", "segment", "knob", "focus"] as const;
const BUTTON_TYPES = [
  ["Primaire", "solid"],
  ["Secondaire", undefined],
  ["Fantôme", "ghost"],
  ["Destructif", "destructive"],
] as const;
const BUTTON_STATES = ["Repos", "Survol", "Focus", "Désactivé", "Chargement"] as const;
const LIFECYCLE: ActionStateDto[] = ["draft", "pending_review", "approved", "executed", "rejected", "failed"];

/** The main window at the size of the design board and at the smallest size the rail still fits beside the reading column. */
const MAIN_FRAMES = [
  { width: 1280, height: 820, live: false },
  { width: 1100, height: 720, live: true },
];

const SAMPLE_GROUPS: MeetingGroup[] = [
  {
    label: "Today",
    rows: [
      { id: "m4", label: "Appel en cours", time: "10:12", detail: "in progress", recording: true },
      { id: "m5", label: "Démo produit", time: "09:50", detail: "Transcribing (1/3) · 42 %", preparing: [0.42, 0, 0] },
      { id: "m3", label: "Point produit — roadmap T1", time: "09:30", detail: "42 min · 3 decisions · 2 actions" },
    ],
  },
  {
    label: "Yesterday",
    rows: [
      { id: "m2", label: "Appel client — Atelier Rive", time: "16:00", detail: "1 h 05 · 2 actions to review" },
      { id: "m1", label: "Revue hebdo équipe", time: "11:00", detail: "28 min · summary to review" },
    ],
  },
  {
    label: "This week",
    rows: [{ id: "m0", label: "Point budget", time: "14:30", detail: "55 min · 1 decision" }],
  },
];

const card = (state: ActionStateDto, extra: Partial<ActionCardDto> = {}): ActionCardDto => ({
  id: `card-${state}`,
  meeting_id: "m3",
  kind: "gmail_draft",
  state,
  title: "Envoyer le récapitulatif au client",
  payload_json:
    '{"to":"Claire Dubois · Atelier Nord","subject":"Objet : Suite à notre échange du 5 décembre","body":"Bonjour Claire, merci pour votre temps. Comme convenu, voici le récapitulatif des trois points et la date de la démo."}',
  source_quote: "On s'engage à livrer la maquette vendredi.",
  last_error: null,
  ...extra,
});

const WAVE = [14, 22, 30, 18, 36, 28, 40, 24, 32, 20, 38, 26, 16, 34, 42, 30, 22, 36, 18, 28, 40, 24, 14, 32, 38, 20, 26, 34, 16, 30, 22, 36, 28, 18, 40, 24, 32, 14, 26, 38];

function tokenValue(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(`--color-${name}`).trim();
}

function Section(props: { id: string; title: string; note?: string; children: JSX.Element }) {
  return (
    <section class="g-section" id={props.id} aria-labelledby={`${props.id}-title`}>
      <h2 id={`${props.id}-title`}>{props.title}</h2>
      <Show when={props.note}>{(note) => <p class="g-note">{note()}</p>}</Show>
      {props.children}
    </section>
  );
}

function Specimen(props: { label: string; children: JSX.Element }) {
  return (
    <div class="g-specimen">
      <span class="g-label">{props.label}</span>
      <div class="g-row">{props.children}</div>
    </div>
  );
}

function PlayerWave(props: { played: number }) {
  return (
    <svg class="wave" viewBox="0 0 200 48" preserveAspectRatio="none" aria-hidden="true">
      <For each={WAVE}>
        {(height, index) => (
          <rect
            class="wave-bar"
            data-played={index() < props.played ? "" : undefined}
            x={index() * 5}
            y={24 - height / 2}
            width="2"
            height={height}
            rx="1"
          />
        )}
      </For>
    </svg>
  );
}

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

const item = (text: string, at: number, noted = false) => ({ text, noted, citations: [{ kind: "segment", at_ms: at }] });

/** A made-up summary for the notes view, in the words of board 3.1. */
const SAMPLE_AI = {
  summary_engine: "cloud",
  summary_language: "fr",
  base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
} as AiSettingsDto;

/** A call being prepared at `stage`; the transcription is 42 % done with about a minute and a half left. */
const preparing = (stage: "transcribing" | "summarizing" | "indexing") =>
  ({
    status: "preparing",
    transcript_state: stage === "transcribing" ? "pending" : "done",
    summary_state: "pending",
    preparation: { stage, done_ms: 42_000, total_ms: 100_000, eta_ms: 90_000 },
  }) as MeetingDto;

const SAMPLE_SUMMARY: MeetingSummaryDto = {
  version: 1,
  created_at_ms: 0,
  model: "sample",
  truncated: false,
  overview: "Point d'étape avant la release v1. L'équipe confirme la date du 14 et fige le périmètre vendredi.",
  decisions: [item("Date de release maintenue au 14 décembre.", 252_000, true), item("Périmètre figé vendredi.", 580_000)],
  action_items: [item("Marc prépare l'export Markdown pour la démo.", 845_000)],
  open_questions: [],
};

const SAMPLE_NOTES: NoteDto[] = [
  { timestamp_ms: 252_000, tag: "decision", doc_json: "{}", content_md: "on garde le 14. Je confirme à Claire ce soir." },
  { timestamp_ms: 662_000, tag: null, doc_json: "{}", content_md: "Marc doute sur l'export PDF, à creuser avant jeudi." },
];

const seg = (source: "mic" | "system", start_ms: number, end_ms: number, text: string): SegmentDto => ({ source, start_ms, end_ms, text });

/** A made-up call for the transcript tab, in the words of board 3.2. */
const SAMPLE_SEGMENTS: SegmentDto[] = [
  seg("mic", 242_000, 270_000, "Bon, sur la release : je propose qu'on tienne le 14, ça laisse une semaine de recette."),
  seg("system", 275_000, 300_000, "Ça me va si on fige le périmètre vendredi. Après, plus aucun ajout, même petit."),
  seg("mic", 252_000 + 30_000, 340_000, "D'accord, on garde le 14 et on fige vendredi. Je le note."),
  seg("system", 345_000, 380_000, "Côté client, Claire insiste surtout pour que l'export des notes soit prêt pour la démo du 12."),
];

const SAMPLE_MARKS: NoteDto[] = [
  { timestamp_ms: 252_000, tag: "decision", doc_json: "{}", content_md: "On garde le 14, périmètre figé vendredi" },
  { timestamp_ms: 662_000, tag: "question", doc_json: "{}", content_md: "Export PDF : faisable avant jeudi ?" },
];

export function Gallery() {
  const toast = createToaster();
  const [lastChoice, setLastChoice] = createSignal("—");
  const [query, setQuery] = createSignal("");
  const [exporting, setExporting] = createSignal(false);
  const [deleting, setDeleting] = createSignal(false);
  const showToasts = () => {
    appToast({
      id: "export",
      title: "Export Markdown enregistré",
      description: "Téléchargements · 2026-12-05 Point architecture release v1.md",
      action: { label: "Afficher", onAction: () => setLastChoice("Afficher") },
      duration: Infinity,
    });
    appToast({ id: "deleted", title: "Réunion supprimée définitivement", description: "Audio, transcription et notes effacés de cet ordinateur.", duration: Infinity });
  };
  const [selected, setSelected] = createSignal<string | null>("m3");

  const askConfirm = async () => {
    const yes = await confirm({
      title: "Delete this meeting?",
      description: "Its transcript, notes, actions and audio are erased from this device. This cannot be undone.",
      confirmLabel: "Delete",
    });
    setLastChoice(yes ? "Confirmé" : "Annulé");
  };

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
          <a href="#propositions">Propositions</a>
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

      <Proposals />

      <TokensV1 />

      <Section id="couleurs" title="Couleurs" note="Le bleu et l'orange n'apparaissent que dans les visuels audio : jamais sur un bouton, un lien ou du texte.">
        <h3>Palette</h3>
        <ul class="g-swatches">
          <For each={BASE_COLORS}>
            {([name, role]) => (
              <li class="g-swatch">
                <span class="g-chip" style={{ background: `var(--color-${name})` }} />
                <strong>{name}</strong>
                <code>{tokenValue(name)}</code>
                <span class="g-note">{role}</span>
              </li>
            )}
          </For>
        </ul>
        <h3>Dérivées</h3>
        <ul class="g-swatches">
          <For each={DERIVED_COLORS}>
            {([name, role]) => (
              <li class="g-swatch">
                <span class="g-chip" style={{ background: `var(--color-${name})` }} />
                <strong>{name}</strong>
                <code>{tokenValue(name)}</code>
                <span class="g-note">{role}</span>
              </li>
            )}
          </For>
        </ul>
      </Section>

      <Section id="typographie" title="Typographie" note="Waldenburg (titres) retombe sur Inter ; Inter pour l'interface ; Geist Mono pour les horodatages et les valeurs.">
        <ul class="g-type">
          <For each={TYPE_SCALE}>
            {([name, spec, sample]) => (
              <li>
                <span class="g-label">
                  {name === "mono" ? name : `${name.replace("-", ",")} px`} <code>{spec}</code>
                </span>
                <span class="g-type-sample" data-type={name}>
                  {sample}
                </span>
              </li>
            )}
          </For>
        </ul>
      </Section>

      <Section id="formes" title="Espacement, formes et ombres" note="Base de 4px. Rayons : pilule sur les boutons, 10 sur les champs, 16 sur les cartes, 20 sur les dialogues. Une forme emboîtée prend le rayon extérieur moins l'écart.">
        <Specimen label="Espacement">
          <For each={SPACES}>
            {(space) => (
              <span class="g-space">
                <span class="g-space-bar" data-space={space} />
                <code>{space}</code>
              </span>
            )}
          </For>
        </Specimen>
        <Specimen label="Rayons">
          <For each={RADII}>
            {([name, role]) => (
              <span class="g-box">
                <span class="g-box-shape" style={{ "border-radius": `var(--radius-${name})` }} />
                <code>{role}</code>
              </span>
            )}
          </For>
        </Specimen>
        <Specimen label="Ombres">
          <For each={SHADOWS}>
            {(name) => (
              <span class="g-box">
                <span class="g-box-shape" style={{ "box-shadow": `var(--elevation-${name})` }} />
                <code>{name}</code>
              </span>
            )}
          </For>
        </Specimen>
      </Section>

      <Section id="icones" title="Icônes" note="Une icône reste sur un bouton sans texte ou pour un état à remarquer. Lucide, un seul trait ; 16 px sur les boutons, 14 pour les états.">
        <Specimen label="Icônes de l'application">
          <For each={["search", "panel-left", "ellipsis", "pencil", "x", "rotate-ccw", "lock", "check", "circle-alert", "triangle-alert"] as const}>
            {(name) => (
              <span class="g-box">
                <Icon name={name} size={20} />
                <code>{name}</code>
              </span>
            )}
          </For>
          <For each={["play", "pause"] as const}>
            {(name) => (
              <span class="g-box">
                <Icon name={name} size={20} filled />
                <code>{name} (plein)</code>
              </span>
            )}
          </For>
        </Specimen>
      </Section>

      <Section id="boutons" title="Boutons" note="Un seul bouton plein par zone. Une icône seule exige un aria-label. Penpot : Bouton, Primaire / Secondaire / Fantôme / Destructif x Repos / Survol / Focus / Désactivé / Chargement.">
        <For each={BUTTON_TYPES}>
          {([penpot, variant]) => (
            <Specimen label={penpot}>
              <For each={BUTTON_STATES}>
                {(state) => (
                  <Button
                    data-variant={variant}
                    data-g-state={state === "Survol" || state === "Focus" ? state : undefined}
                    data-pending={state === "Chargement" ? "" : undefined}
                    disabled={state === "Désactivé"}
                  >
                    {state}
                  </Button>
                )}
              </For>
            </Specimen>
          )}
        </For>
        <Specimen label="Tailles : compact 28 · défaut 32 · grand 40">
          <Button data-variant="solid" data-size="sm">
            Compact
          </Button>
          <Button data-variant="solid">Défaut</Button>
          <Button data-variant="solid" data-size="lg">
            Grand
          </Button>
        </Specimen>
        <Specimen label="Bouton icône (32 × 32) · Puce de raccourci">
          <Button class="icon-button" aria-label="Fermer">
            <Icon name="x" />
          </Button>
          <Button class="icon-button" data-g-state="Focus" aria-label="Modifier le titre">
            <Icon name="pencil" />
          </Button>
          <kbd class="kbd">⌘K</kbd>
          <kbd class="kbd">⌥⌘R</kbd>
        </Specimen>
      </Section>

      <Section id="etiquettes" title="Chips, tags et statuts">
        <Specimen label="Badge · Statut, Local, Humain, IA, Neutre">
          <span class="badge" data-tone="status">
            Prêt
          </span>
          <span class="badge">Local</span>
          <span class="badge" data-tone="human">
            Noté par vous
          </span>
          <span class="badge">IA</span>
          <span class="badge">Neutre</span>
          <span class="count">2</span>
          <span class="dev-pill">En développement</span>
        </Specimen>
        <Specimen label="Puce de temps · Repos, Survol, Lecture">
          <button type="button" class="citation">
            <Icon name="play" size={14} filled />
            04:32
          </button>
          <button type="button" class="citation" data-g-state="Survol">
            <Icon name="play" size={14} filled />
            04:32
          </button>
          <button type="button" class="citation" data-playing="">
            <Icon name="play" size={14} filled />
            04:32
          </button>
        </Specimen>
        <Specimen label="Tags de note">
          <span class="badge">/décision</span>
          <span class="badge">/action</span>
          <span class="badge">/question</span>
          <span class="badge">/important</span>
        </Specimen>
        <Specimen label="Statut d'une action">
          <For each={["draft", "pending_review", "approved", "executed", "rejected", "failed"] as ActionStateDto[]}>{(state) => <StatePill state={state} />}</For>
        </Specimen>
        <Specimen label="Enregistrement">
          <span class="rec">REC</span>
        </Specimen>
        <Specimen label="Cartes">
          <div class="surface g-card">
            <strong>Carte posée</strong>
            <span class="g-note">Fond canvas, filet, rayon 16.</span>
          </div>
          <div class="surface g-card" data-raised="">
            <strong>Carte blanche</strong>
            <span class="g-note">Fond canvas, filet, rayon 16.</span>
          </div>
        </Specimen>
      </Section>

      <Section id="champs" title="Champs de saisie" note="Bord visible ; au focus il devient un trait d'encre de 2 px ; invalide : bord et message en danger.">
        <div class="g-grid">
          <Field>
            <FieldLabel>Titre de la réunion</FieldLabel>
            <Input placeholder="Point produit" />
            <FieldDescription>Visible dans la liste des réunions.</FieldDescription>
          </Field>
          <Field invalid>
            <FieldLabel>Clé d'API</FieldLabel>
            <Input defaultValue="sk-" />
            <FieldError>
              <Icon name="circle-alert" size={14} />
              Cette clé est trop courte.
            </FieldError>
          </Field>
          <Field>
            <FieldLabel>Focus</FieldLabel>
            <Input data-g-state="Focus" defaultValue="Point produit" />
          </Field>
          <Field>
            <FieldLabel>Désactivé</FieldLabel>
            <Input disabled placeholder="Démarrez une capture pour prendre des notes" />
          </Field>
          <Field>
            <FieldLabel>Notes</FieldLabel>
            <Textarea placeholder="Décisions, actions, questions…" />
          </Field>
          <Field>
            <FieldLabel>Langue de transcription</FieldLabel>
            <Select
              defaultValue="fr"
              items={[
                { value: "fr", label: "Français" },
                { value: "en", label: "English" },
                { value: "auto", label: "Détection automatique" },
              ]}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <For each={[["fr", "Français"], ["en", "English"], ["auto", "Détection automatique"]]}>
                  {([value, label]) => <SelectItem value={value!}>{label}</SelectItem>}
                </For>
              </SelectContent>
            </Select>
          </Field>
          <Field>
            <FieldLabel>Liste désactivée</FieldLabel>
            <Select defaultValue="fr" disabled items={[{ value: "fr", label: "Français" }]}>
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="fr">Français</SelectItem>
              </SelectContent>
            </Select>
          </Field>
        </div>
      </Section>

      <Section id="controles" title="Contrôles">
        <div class="g-grid">
          <Specimen label="Interrupteur">
            <label data-slot="label">
              <Switch defaultChecked>
                <SwitchThumb />
              </Switch>
              Mode Local Strict
            </label>
            <label data-slot="label">
              <Switch>
                <SwitchThumb />
              </Switch>
              Mode Zéro Audio
            </label>
          </Specimen>
          <Specimen label="Case à cocher">
            <label data-slot="label">
              <Checkbox defaultChecked>
                <CheckboxIndicator />
              </Checkbox>
              Conserver l'audio
            </label>
            <label data-slot="label">
              <Checkbox>
                <CheckboxIndicator />
              </Checkbox>
              Notifier à la fin
            </label>
          </Specimen>
          <Specimen label="Radio">
            <RadioGroup defaultValue="keep" aria-label="Rétention de l'audio">
              <label data-slot="label">
                <Radio value="keep">
                  <RadioIndicator />
                </Radio>
                Conserver
              </label>
              <label data-slot="label">
                <Radio value="zero">
                  <RadioIndicator />
                </Radio>
                Supprimer après transcription
              </label>
            </RadioGroup>
          </Specimen>
          <Specimen label="Contrôle segmenté">
            <SegmentedControl defaultValue="notes" aria-label="Vue">
              <SegmentedControlIndicator />
              <SegmentedControlItem value="notes">Notes</SegmentedControlItem>
              <SegmentedControlItem value="transcript">Transcript</SegmentedControlItem>
              <SegmentedControlItem value="actions">Actions</SegmentedControlItem>
            </SegmentedControl>
          </Specimen>
        </div>
        <Specimen label="Onglets">
          <Tabs defaultValue="notes">
            <TabsList aria-label="Réunion">
              <TabsTab value="notes">Notes</TabsTab>
              <TabsTab value="transcript">Transcript</TabsTab>
              <TabsTab value="actions">Actions</TabsTab>
            </TabsList>
            <TabsPanel value="notes">Notes humaines et synthèse, reliées à l'audio.</TabsPanel>
            <TabsPanel value="transcript">Le transcript n'apparaît jamais dans le popover.</TabsPanel>
            <TabsPanel value="actions">Les actions proposées attendent votre validation.</TabsPanel>
          </Tabs>
        </Specimen>
        <Specimen label="Menu, info-bulle, raccourci">
          <Menu onAction={(value) => setLastChoice(String(value))}>
            <MenuTrigger>Réunion</MenuTrigger>
            <MenuContent>
              <MenuItem value="rename">Renommer</MenuItem>
              <MenuItem value="export" shortcut="mod+e">
                Exporter en Markdown
              </MenuItem>
              <MenuSeparator />
              <MenuItem value="delete">Supprimer…</MenuItem>
            </MenuContent>
          </Menu>
          <Tooltip>
            <TooltipTrigger aria-label="Aide sur le mode Local Strict">?</TooltipTrigger>
            <TooltipContent>Aucun appel réseau sortant.</TooltipContent>
          </Tooltip>
          <span>
            <kbd class="kbd">⌘</kbd> <kbd class="kbd">W</kbd>
          </span>
        </Specimen>
        <Specimen label="Désactivé · interrupteur et radio">
          <label data-slot="label">
            <Switch disabled defaultChecked>
              <SwitchThumb />
            </Switch>
            Activé
          </label>
          <label data-slot="label">
            <Switch disabled>
              <SwitchThumb />
            </Switch>
            Coupé
          </label>
          <RadioGroup aria-label="Choix désactivé">
            <label data-slot="label">
              <Radio value="off" disabled>
                <RadioIndicator />
              </Radio>
              Indisponible
            </label>
          </RadioGroup>
        </Specimen>
      </Section>

      <Section id="retours" title="Retours à l'utilisateur">
        <Specimen label="Alerte (icône + libellé, jamais la couleur seule)">
          <Notice role="alert">
            La capture est simulée : rien n'est enregistré depuis votre micro.
          </Notice>
        </Specimen>
        <Specimen label="Dialogue de confirmation · toast">
          <Button data-variant="destructive" onClick={askConfirm}>
            Supprimer la réunion…
          </Button>
          <Button onClick={() => toast("Action validée en 1 clic", { action: { label: "Annuler", onAction: () => setLastChoice("Annulé via le toast") } })}>Afficher un toast</Button>
          <span class="g-note">
            Dernier choix : <code>{lastChoice()}</code>
          </span>
        </Specimen>
        <Specimen label="Modale · Supprimer et toasts (page 04)">
          <Button data-variant="destructive" onClick={() => setDeleting(true)}>
            Supprimer… (modale)
          </Button>
          <Button onClick={showToasts}>Toasts export et suppression</Button>
          <Button
            onClick={() =>
              showProblem(
                warningProblem("summary_failed", "the summary could not be written: erreur de fournisseur : provider returned HTTP 400:"),
                () => setLastChoice("Réglages IA"),
              )
            }
          >
            Toast d'erreur
          </Button>
          <DeleteDialog
            open={deleting()}
            onClose={() => setDeleting(false)}
            onDelete={async () => void setLastChoice("Supprimée")}
            title="Point architecture release v1"
            durationMs={1_082_000}
            notes={2}
            cards={[card("executed", { id: "card-done", kind: "linear_issue", title: "Tâche", source_quote: null, payload_json: "{}" })]}
          />
        </Specimen>
        <Specimen label="Progression">
          <Progress value={60}>
            <ProgressLabel>Transcription</ProgressLabel>
            <ProgressValue />
            <ProgressTrack>
              <ProgressIndicator />
            </ProgressTrack>
          </Progress>
        </Specimen>
      </Section>

      <Section id="audio" title="Audio" note="Seul endroit où le bleu (ma voix) et l'orange (audio système) sont autorisés.">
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
          <figure class="g-figure" style={{ opacity: "var(--opacity-stopped)" }}>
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
        <Specimen label="Clé stockée">
          <span class="secret">
            <code>sk-••••…3f9a</code>
            <span class="badge">Trousseau</span>
          </span>
        </Specimen>
      </Section>

      <Section id="cartes" title="Transcription et compte rendu" note="Penpot : Ligne de transcription (Vous / Les autres x Repos / Lecture) et Carte de compte rendu (Prêt / Génération / Échec).">
        <Specimen label="Ligne de transcription">
          <ol class="transcript g-lines">
            <For each={[["mic", false], ["mic", true], ["system", false], ["system", true]] as const}>
              {([source, active]) => (
                <li class="line" data-source={source} data-active={active ? "" : undefined}>
                  <div class="line-head">
                    <span class="speaker">{source === "mic" ? "Vous" : "Les autres"}</span>
                    <button type="button" class="line-time">
                      04:32
                    </button>
                    {active ? <span class="line-playing">Lecture en cours</span> : null}
                  </div>
                  <span class="line-text">On s'engage à livrer la maquette vendredi.</span>
                </li>
              )}
            </For>
          </ol>
        </Specimen>
        <Specimen label="Onglet Transcription · Réunion prête (3.2)">
          <div class="g-detail">
            <Transcript
              segments={SAMPLE_SEGMENTS}
              notes={SAMPLE_MARKS}
              active={1}
              playing={false}
              playedMs={90_000}
              durationMs={1_080_000}
              meeting={{ status: "ready", voices_mixed: false, transcript_engine: "local" } as MeetingDto}
              onSeek={() => undefined}
              onOpenSettings={() => undefined}
              onTranscribe={() => undefined}
            />
          </div>
        </Specimen>
        <Specimen label="Carte de compte rendu · Prêt">
          <Summary
            summary={SAMPLE_SUMMARY}
            meeting={{ status: "ready" } as MeetingDto}
            settings={null}
            onSeek={() => undefined}
            onOpenSettings={() => undefined}
            onSummarize={() => undefined}
          />
        </Specimen>
        <Specimen label="Préparation · Transcription en cours (3.3A)">
          <div class="g-detail">
            <div class="notes-layout">
              <section class="column">
                <Summary
                  summary={null}
                  meeting={preparing("transcribing")}
                  settings={SAMPLE_AI}
                  onSeek={() => undefined}
                  onOpenSettings={() => undefined}
                  onSummarize={() => undefined}
                />
              </section>
              <ActionCards cards={[]} preparing onCard={() => undefined} />
            </div>
          </div>
        </Specimen>
        <Specimen label="Préparation · Compte rendu en cours (3.3B)">
          <div class="g-detail">
            <div class="notes-layout">
              <section class="column">
                <Summary
                  summary={null}
                  meeting={preparing("summarizing")}
                  settings={SAMPLE_AI}
                  onSeek={() => undefined}
                  onOpenSettings={() => undefined}
                  onSummarize={() => undefined}
                />
              </section>
              <ActionCards cards={[]} preparing onCard={() => undefined} />
            </div>
          </div>
        </Specimen>
        <Specimen label="Réparation · Audio non transcrit (3.4 A)">
          <div class="g-detail" style={{ width: "452px" }}>
            <Transcript
              segments={[]}
              notes={[]}
              active={-1}
              playing={false}
              playedMs={0}
              durationMs={0}
              meeting={
                {
                  status: "ready",
                  transcript_state: "failed",
                  voices_mixed: true,
                  started_at_ms: 0,
                  ended_at_ms: 25 * 60_000,
                } as MeetingDto
              }
              onSeek={() => undefined}
              onOpenSettings={() => undefined}
              onTranscribe={() => undefined}
            />
          </div>
        </Specimen>
        <Specimen label="Réparation · Échec du compte rendu (3.4 B)">
          <div class="g-detail" style={{ width: "452px" }}>
            <Summary
              summary={null}
              meeting={{ status: "ready", summary_state: "failed", summary_failure: "timeout" } as MeetingDto}
              settings={SAMPLE_AI}
              onSeek={() => undefined}
              onOpenSettings={() => undefined}
              onSummarize={() => undefined}
            />
          </div>
        </Specimen>
      </Section>

      <Section id="actions" title="Carte d'action" note="Le produit propose, l'humain décide : seule la fenêtre principale peut valider.">
        <Specimen label="Cycle de vie">
          <ol class="g-lifecycle" aria-label="Cycle de vie d'une action">
            <For each={LIFECYCLE}>
              {(state, index) => (
                <li>
                  <StatePill state={state} />
                  <Show when={index() < LIFECYCLE.length - 1}>
                    <span aria-hidden="true">→</span>
                  </Show>
                </li>
              )}
            </For>
          </ol>
        </Specimen>
        <ul class="g-cards">
          <ActionCardView
            card={card("pending_review")}
            actions={
              <>
                <Button data-variant="solid">Valider…</Button>
                <Button data-variant="ghost">Écarter</Button>
              </>
            }
          />
          <ActionCardView card={card("executed")} />
          <ActionCardView card={card("failed", { last_error: "Le serveur Gmail n'a pas répondu. Réessayez." })} />
        </ul>
        <Specimen label="Rail · Actions de suivi (3.1)">
          <div class="g-detail" style={{ width: "330px" }}>
            <ActionCards
              cards={[
                card("pending_review", { source_quote: null }),
                card("pending_review", {
                  id: "card-crm",
                  kind: "hubspot_note",
                  title: "Note CRM",
                  source_quote: null,
                  payload_json:
                    '{"company":"Atelier Nord · Renouvellement 2027","title":"Résumé de l\'appel et prochaine étape","text":"Décision : release le 14. Prochaine étape : démo de l\'export le 12 avec Claire."}',
                }),
                card("pending_review", {
                  id: "card-hook",
                  kind: "webhook",
                  title: "Prévenir l'équipe",
                  source_quote: null,
                  payload_json: '{"url":"https://hooks.example.test/followgrid"}',
                }),
                card("rejected", { id: "card-task", kind: "linear_issue", title: "Tâche", source_quote: null, payload_json: '{"project":"Marc","title":"Préparer l\'export Markdown des notes","description":"Échéance : jeudi 11 décembre."}' }),
              ]}
              onCard={() => undefined}
            />
          </div>
        </Specimen>
        <Specimen label="Actions à valider · toutes les réunions">
          <div class="g-detail" style={{ width: "566px" }}>
            <ActionsQueue meetings={[]} tick={0} onOpen={() => undefined} />
          </div>
        </Specimen>
      </Section>

      <Section id="reglages" title="Réglages" note="Boards 3.6 et 3.7 : les vraies vues des réglages IA et Autorisations, branchée sur de fausses réponses du daemon (la galerie n'a pas de shell).">
        <Specimen label="Réglages · IA (3.6)">
          <div class="g-detail">
            <AiSettings />
          </div>
        </Specimen>
        <Specimen label="Réglages · Autorisations (3.7)">
          <div class="g-detail">
            <PermissionOnboarding meetingLive={false} />
          </div>
        </Specimen>
      </Section>

      <Section id="ecrans" title="Écrans" note="Les vraies vues de l'app avec des données d'exemple : le popover de la barre de menus (380×460) et la fenêtre principale.">
        <div class="g-frames">
          <div class="frame frame-popover">
            <PopoverView capturing={false} paused={false} onTogglePause={() => undefined} title="" elapsedMs={0} history={{ mic: [], system: [] }} status="Ready" warning={null} onToggleCapture={() => undefined} />
          </div>
          <div class="frame frame-popover">
            <PopoverView
              capturing
              paused={false}
              onTogglePause={() => undefined}
              title="Discovery call, Acme"
              elapsedMs={768_000}
              history={sampleHistory}
              status="Recording"
              warning={{ code: "capture_simulated", message: "" }}
              onToggleCapture={() => undefined}
            />
          </div>
          <div class="frame frame-popover">
            <PopoverView
              capturing
              paused
              onTogglePause={() => undefined}
              title="Weekly sync"
              elapsedMs={1_325_000}
              history={{ mic: [], system: [] }}
              status="Recording"
              warning={{ code: "capture_fallback", message: "" }}
              onToggleCapture={() => undefined}
            />
          </div>
        </div>
        <div class="g-frames-wide">
        <For each={MAIN_FRAMES}>
          {(size) => (
        <div class="frame frame-main" style={{ width: `${size.width}px`, height: `${size.height}px` }}>
          <div class="layout">
            <Sidebar
              query={query()}
              onQuery={setQuery}
              liveMeeting={size.live ? "m4" : null}
              livePaused={false}
              onTogglePause={() => undefined}
              onStop={() => undefined}
              groups={SAMPLE_GROUPS}
              selected={selected()}
              onSelect={setSelected}
              onNewRecording={() => undefined}
              searchOpen={size.live}
              onToggleSearch={() => undefined}
              waiting={2}
              onOpenWaiting={() => undefined}
              onCollapse={() => undefined}
              settingsOpen={false}
              onOpenSettings={() => undefined}
            />
            <main class="detail">
              <Tabs class="meeting-detail" value="notes">
                <div class="toolbar">
                  <TabsList aria-label="Meeting sections">
                    <TabsTab value="notes">Notes</TabsTab>
                    <TabsTab value="transcription">Transcription</TabsTab>
                    <TabsTab value="actions">Actions · 2</TabsTab>
                  </TabsList>
                  <span class="toolbar-actions">
                    <span class="toolbar-group">
                      <Button data-size="sm">
                        Export
                      </Button>
                      <button type="button" class="icon-button" aria-label="More actions">
                        <Icon name="ellipsis" />
                      </button>
                    </span>
                  </span>
                </div>
                <header class="meeting-head">
                  <div class="meeting-title">
                    <p class="meeting-meta">Saturday 5 December · 09:30 · 42 min · Zoom</p>
                    <div class="title-row">
                      <h1>Point produit — roadmap T1</h1>
                      <button type="button" class="icon-button" aria-label="Rename the meeting">
                        <Icon name="pencil" />
                      </button>
                    </div>
                    <p class="meeting-legend">
                      <span data-source="mic">You</span>
                      <span data-source="system">Others</span>
                      <span class="badge">
                        <Icon name="lock" size={12} />
                        Captured locally
                      </span>
                    </p>
                  </div>
                </header>
                <div class="notes-layout">
                <section class="column notes" aria-label="Notes">
                  <Summary
                    summary={SAMPLE_SUMMARY}
                    meeting={{ status: "ready" } as MeetingDto}
                    settings={null}
                    onSeek={() => undefined}
                    onOpenSettings={() => undefined}
                    onSummarize={() => undefined}
                  />
                  <section class="your-notes" aria-label="Vos notes">
                    <div class="notes-head">
                      <Icon name="pencil" />
                      <h2>Vos notes</h2>
                      <span class="hint">jamais réécrites par l'IA</span>
                      <span class="notes-marks">
                        <Button data-variant="ghost" data-size="sm">+ Décision</Button>
                        <Button data-variant="ghost" data-size="sm">+ Action</Button>
                        <Button data-variant="ghost" data-size="sm">+ Question</Button>
                      </span>
                    </div>
                    <div class="notes-body surface">
                      <Moments notes={SAMPLE_NOTES} onSeek={() => undefined} />
                      <div class="editor" style={{ "--placeholder": '"Écrivez… Tapez / pour marquer une Décision, une Action ou une Question."' }}>
                        <div class="ProseMirror">
                          <p>
                            <br />
                          </p>
                        </div>
                      </div>
                    </div>
                  </section>
                </section>
                <section class="actions" aria-label="Action review">
                  <h2>Actions to review</h2>
                  <ul>
                    <ActionCardView
                      card={card("pending_review")}
                      actions={
                        <>
                          <Button data-variant="solid">Approve</Button>
                          <Button>Reject</Button>
                        </>
                      }
                    />
                  </ul>
                </section>
                </div>
                <PlayerBar
                  playable
                  playing={false}
                  playedMs={72_000}
                  durationMs={252_000}
                  rate={1}
                  onToggle={() => undefined}
                  onBack={() => undefined}
                  onRate={() => undefined}
                  onSeek={() => undefined}
                />
              </Tabs>
            </main>
          </div>
        </div>
          )}
        </For>
        </div>
      </Section>

      <Section
        id="export"
        title="Export"
        note="Le dialogue « Aperçu d'export » (860 de large) avec le Markdown d'exemple servi par la galerie ; Penpot : Aperçu d'export · Markdown, PDF, DOCX."
      >
        <Button data-variant="solid" onClick={() => setExporting(true)}>
          Ouvrir l'export
        </Button>
        <ExportDialog
          open={exporting()}
          onClose={() => setExporting(false)}
          meetingId="m3"
          title="Point architecture release v1"
          startedAtMs={1_796_466_600_000}
          durationMs={1_082_000}
          transcriptWords={2_873}
          onCopied={() => undefined}
          onSaved={(name, folder, format) => appToast({ id: "export", title: `Export ${format} enregistré`, description: `${folder} · ${name}`, action: { label: "Afficher", onAction: () => setLastChoice("Afficher") } })}
        />
      </Section>

      <ToastRegion toaster={toast}>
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

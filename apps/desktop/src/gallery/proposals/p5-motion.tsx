import { Button } from "@ui-sdk/solid/button";
import type { JSX } from "@solidjs/web";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { createSignal, flush, For, onCleanup, Show } from "solid-js";
import { ActionCardView } from "../../components/ActionCardView";
import { Icon } from "../../components/Icon";
import type { ProposalSpec } from ".";
import { SUMMARY } from "./data";
import { Pair } from "./parts";
import "./p5-motion.css";

const EASE = "cubic-bezier(.23,1,.32,1)";
const CURVE = "cubic-bezier(.23, 1, .32, 1)";
const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Plays an element in from `from`. With reduced motion, only the fade is left. */
function enter(element: HTMLElement, from: Keyframe, duration: number) {
  element.getAnimations().forEach((animation) => animation.cancel());
  element.animate([reduced() ? { opacity: from.opacity ?? 1 } : from, { opacity: 1, transform: "none" }], {
    duration,
    easing: EASE,
    fill: "backwards",
  });
}

/** Timeouts of one demo: a replay or leaving the page drops those still waiting. */
function timeline() {
  let timers: number[] = [];
  const clear = () => {
    timers.forEach((id) => window.clearTimeout(id));
    timers = [];
  };
  onCleanup(clear);
  return { clear, at: (ms: number, run: () => void) => timers.push(window.setTimeout(run, ms)) };
}

function Demo(props: { title: string; timing: string; onReplay: () => void; before: JSX.Element; after: JSX.Element }) {
  return (
    <div class="prop-demo">
      <div class="prop-demo-head">
        <div>
          <h4>{props.title}</h4>
          <p class="prop-hint">{props.timing}</p>
        </div>
        <span class="prop-after">
          <Button aria-label={`Rejouer : ${props.title}`} onClick={props.onReplay}>
            <Icon name="rotate-ccw" />
            Rejouer
          </Button>
        </span>
      </div>
      <Pair before={props.before} after={props.after} />
    </div>
  );
}

/* S3: recording start and stop. */

/** Example levels, one step every 150 ms. */
const LEVELS: [mic: number, others: number][] = [
  [0.1, 0.5], [0.1, 0.8], [0.15, 0.6], [0.1, 0.9], [0.1, 0.4], [0.3, 0.2], [0.7, 0.1], [0.9, 0.1],
  [0.6, 0.15], [0.8, 0.1], [0.4, 0.2], [0.2, 0.6], [0.1, 0.7], [0.1, 0.5], [0.5, 0.2], [0.75, 0.1],
];

function Recording() {
  const [on, setOn] = createSignal(true);
  const [step, setStep] = createSignal(7);
  const time = timeline();
  let card: HTMLDivElement | undefined;
  const level = () => LEVELS[step() % LEVELS.length]!;

  const replay = () => {
    time.clear();
    setOn(false);
    setStep(0);
    time.at(500, () => {
      setOn(true);
      flush();
      enter(card!, { opacity: 0, transform: "translateY(6px)" }, 200);
    });
    LEVELS.forEach((_, i) => time.at(700 + i * 150, () => setStep(i)));
    time.at(3400, () => {
      const out = card!.animate(reduced() ? [{ opacity: 1 }, { opacity: 0 }] : [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(6px)" }], {
        duration: 200,
        easing: EASE,
        fill: "forwards",
      });
      out.onfinish = () => {
        setOn(false);
        flush();
        out.cancel();
      };
    });
    time.at(4400, () => {
      setOn(true);
      setStep(7);
    });
  };

  const meter = (label: string, source: "mic" | "system", value: number) => (
    <div class="prop-meter" data-source={source}>
      <span>{label}</span>
      <i aria-hidden="true">
        <b style={{ transform: `scaleX(${value})` }} />
      </i>
    </div>
  );

  return (
    <Demo
      title="Début et fin d'enregistrement"
      timing={`200 ms · ${CURVE} · fondu et montée de 6 px`}
      onReplay={replay}
      before={
        <div class="prop-motion-stage">
          <div class="prop-rail">
            <Button class="new-recording" data-variant="solid" disabled={on()}>
              <span class="rec-dot" />
              Lancer la capture
            </Button>
            <Show when={on()}>
              <div class="live-card">
                <Button class="meeting live" data-variant="ghost">
                  <span class="rec">REC</span>
                  Enregistrement en cours
                </Button>
                <div class="live-controls">
                  <Button data-variant="ghost">Pause</Button>
                  <Button data-variant="solid">Arrêter</Button>
                </div>
              </div>
            </Show>
          </div>
        </div>
      }
      after={
        <div class="prop-motion-stage">
          <div class="prop-rail">
            <Show
              when={on()}
              fallback={
                <Button class="new-recording" data-variant="solid">
                  <span class="rec-dot" />
                  Enregistrer
                </Button>
              }
            >
              <div class="live-card" ref={(element) => (card = element)}>
                <p class="prop-live-head">
                  <span class="prop-live-dot" aria-hidden="true" />
                  <strong>Enregistrement</strong>
                  <time>00:0{Math.min(3, Math.floor((step() * 150) / 700))}</time>
                </p>
                {meter("Vous", "mic", level()[0])}
                {meter("Les autres", "system", level()[1])}
                <div class="live-controls">
                  <Button>Pause</Button>
                  <Button data-variant="solid">Arrêter</Button>
                </div>
              </div>
            </Show>
          </div>
        </div>
      }
    />
  );
}

/* S4: the summary arrives. */

function Arrival() {
  const [ready, setReady] = createSignal(true);
  const time = timeline();
  let text: HTMLParagraphElement | undefined;
  let skeleton: HTMLDivElement | undefined;

  const replay = () => {
    time.clear();
    setReady(false);
    time.at(900, () => {
      setReady(true);
      flush();
      enter(text!, { opacity: 0 }, 240);
      skeleton!.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 240, easing: EASE });
    });
  };

  const stage = (refs?: boolean) => (
    <div class="prop-motion-stage">
      <p class="prop-title">Compte rendu</p>
      <div class="prop-cross" data-ready={ready() ? "" : undefined}>
        <div class="prop-skeleton" aria-hidden="true" ref={(element) => refs && (skeleton = element)}>
          <span />
          <span />
          <span />
        </div>
        <p class="prop-cross-text" ref={(element) => refs && (text = element)}>
          {SUMMARY.overview}
        </p>
      </div>
    </div>
  );

  return (
    <Demo
      title="Arrivée du compte rendu"
      timing={`240 ms · ${CURVE} · un seul fondu, du gabarit au texte`}
      onReplay={replay}
      before={stage()}
      after={stage(true)}
    />
  );
}

/* S5: approval receipt. */

const EMAIL: ActionCardDto = {
  id: "prop-receipt",
  meeting_id: "m3",
  kind: "gmail_draft",
  state: "pending_review",
  title: "Envoyer le récapitulatif au client",
  payload_json: JSON.stringify({
    to: "Claire Dubois · Atelier Nord",
    subject: "Suite à notre point du 5 décembre",
    body: "Bonjour Claire, comme convenu : la livraison reste fixée au 14 décembre.",
  }),
  source_quote: null,
  last_error: null,
};

function Receipt() {
  const [done, setDone] = createSignal(false);
  const time = timeline();
  let approve: HTMLElement | undefined;
  let receipt: HTMLParagraphElement | undefined;

  const settle = () => {
    setDone(true);
    flush();
    enter(receipt!, { opacity: 0 }, 180);
  };
  const replay = () => {
    time.clear();
    setDone(false);
    time.at(600, () => {
      if (!reduced()) approve?.animate([{ transform: "none" }, { transform: "scale(.97)" }, { transform: "none" }], { duration: 240, easing: EASE });
    });
    time.at(840, settle);
  };

  return (
    <Demo
      title="Accusé de validation"
      timing={`Appui 120 ms (échelle .97), puis fondu 180 ms · ${CURVE}`}
      onReplay={replay}
      before={
        <div class="prop-motion-stage">
          <ul class="prop-list">
            <ActionCardView
              card={{ ...EMAIL, state: done() ? "approved" : "pending_review" }}
              actions={
                done() ? undefined : (
                  <>
                    <Button data-variant="solid">Valider…</Button>
                    <Button data-variant="ghost">Écarter</Button>
                  </>
                )
              }
            />
          </ul>
        </div>
      }
      after={
        <div class="prop-motion-stage">
          <Show
            when={done()}
            fallback={
              <ul class="prop-list">
                <ActionCardView
                  card={EMAIL}
                  actions={
                    <>
                      <Button data-variant="solid" ref={(element: HTMLElement) => (approve = element)} onClick={settle}>
                        Valider l'e-mail
                      </Button>
                      <Button data-variant="ghost">Écarter</Button>
                    </>
                  }
                />
              </ul>
            }
          >
            <p class="prop-receipt" role="status" ref={(element) => (receipt = element)}>
              <Icon name="check" />
              <span>E-mail pour Claire Dubois</span>
              <time>Validée à 14:32</time>
            </p>
          </Show>
        </div>
      }
    />
  );
}

/* S6: dialogs, menus and toasts. */

function Overlay(props: {
  title: string;
  duration: number;
  from: Keyframe;
  timing: string;
  kind: "dialog" | "menu" | "toast";
  children: JSX.Element;
}) {
  const [open, setOpen] = createSignal(true);
  const time = timeline();
  let after: HTMLDivElement | undefined;
  const replay = () => {
    time.clear();
    setOpen(false);
    time.at(500, () => {
      setOpen(true);
      flush();
      enter(after!, props.from, props.duration);
    });
  };
  const stage = (ref?: boolean) => (
    <div class="prop-motion-stage prop-overlay" data-kind={props.kind}>
      <Show when={props.kind === "menu"}>
        <span class="icon-button" aria-hidden="true">
          <Icon name="ellipsis" />
        </span>
      </Show>
      <div class="prop-floating" hidden={!open()} ref={(element) => ref && (after = element)}>
        {props.children}
      </div>
    </div>
  );
  return <Demo title={props.title} timing={`${props.duration} ms · ${CURVE} · ${props.timing}`} onReplay={replay} before={stage()} after={stage(true)} />;
}

const STILL = [
  "Les onglets et les segments : le contenu change d'un coup.",
  "La recherche et ses résultats.",
  "Les listes de réunions, la transcription et le lecteur.",
  "Tout ce qui est déclenché au clavier, raccourcis compris.",
  "Les survols : seule la couleur change.",
];

export const motion: ProposalSpec = {
  id: "p5-animations",
  title: "Des animations courtes et utiles",
  why: "Elles montrent d'où vient un élément et confirment un geste. Seuls la position, l'échelle et l'opacité bougent.",
  covers: ["S3", "S4", "S5", "S6"],
  Body: () => (
    <>
      <p class="prop-hint">
        Appuyez sur « Rejouer ». Si votre Mac est réglé sur « Réduire les animations », seuls les fondus sont joués.
      </p>
      <Recording />
      <Arrival />
      <Receipt />
      <Overlay title="Ouverture d'un dialogue" kind="dialog" duration={220} from={{ opacity: 0, transform: "scale(.97)" }} timing="fondu et échelle .97">
        <p class="prop-title">Supprimer cette réunion ?</p>
        <p class="prop-hint">Cette action est définitive.</p>
      </Overlay>
      <Overlay title="Ouverture d'un menu" kind="menu" duration={180} from={{ opacity: 0, transform: "scale(.97)" }} timing="depuis son bouton">
        <p>Renommer</p>
        <p>Exporter</p>
        <p>Supprimer…</p>
      </Overlay>
      <Overlay title="Arrivée d'une notification" kind="toast" duration={300} from={{ opacity: 0, transform: "translateY(8px)" }} timing="fondu et montée de 8 px">
        <p>Export PDF enregistré · Téléchargements</p>
      </Overlay>
      <div>
        <h4 class="prop-title">Volontairement sans animation</h4>
        <ul class="prop-still">
          <For each={STILL}>{(entry) => <li>{entry}</li>}</For>
        </ul>
      </div>
    </>
  ),
};

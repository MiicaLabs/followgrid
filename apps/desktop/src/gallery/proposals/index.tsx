import type { JSX } from "@solidjs/web";
import { For } from "solid-js";
import { popover } from "./p1-popover";
import { header } from "./p2-header";
import { dialogs } from "./p3-dialogs";
import { components } from "./p4-components";
import { motion } from "./p5-motion";
import { meeting } from "./p6-meeting";
import { liveMeeting } from "./p7-live";
import { first } from "./p8-first";
import { onboarding } from "./p9-onboarding";
import { settings } from "./p10-settings";
import { messages } from "./p11-messages";
import { modelsAndMenu } from "./p12-models";
import { emptyStates } from "./p13-empty";
import "./proposals.css";
import "./before.css";
import "./before-meeting.css";

/** One block of the section. To add one, write a file that exports a spec and append it below. */
export interface ProposalSpec {
  id: string;
  title: string;
  why: string;
  /** Checklist items really shown in the block. */
  covers: string[];
  Body: () => JSX.Element;
}

const PROPOSALS: ProposalSpec[] = [
  popover,
  header,
  dialogs,
  components,
  motion,
  meeting,
  liveMeeting,
  first,
  onboarding,
  settings,
  messages,
  modelsAndMenu,
  emptyStates,
];

export function Proposals() {
  return (
    <section class="prop-section" id="propositions" aria-labelledby="propositions-title">
      <header class="prop-intro">
        <h2 id="propositions-title">Propositions à valider</h2>
        <p>
          Rien n'est encore modifié dans l'application. « Avant » montre la version actuelle, « Après » la proposition. Les
          données sont des exemples et les boutons des maquettes n'enregistrent rien.
        </p>
        <p class="prop-hint">
          Différences avec la vraie application sur Mac : le flou et la transparence des fenêtres ne sont pas reproduits, et
          les vues « Avant » suivent la langue de votre navigateur.
        </p>
        <nav class="prop-toc" aria-label="Propositions">
          <For each={PROPOSALS}>
            {(proposal, index) => (
              <a href={`#${proposal.id}`}>
                {index() + 1}. {proposal.title}
              </a>
            )}
          </For>
        </nav>
      </header>
      <For each={PROPOSALS}>
        {(proposal, index) => (
          <article class="prop-block" id={proposal.id} aria-labelledby={`${proposal.id}-title`}>
            <header class="prop-block-head">
              <h3 id={`${proposal.id}-title`}>
                <span class="prop-number">{index() + 1}</span>
                {proposal.title}
              </h3>
              <p>{proposal.why}</p>
              <p class="prop-hint">Points de la liste : {proposal.covers.join(", ")}</p>
            </header>
            <proposal.Body />
          </article>
        )}
      </For>
    </section>
  );
}

import type { format as English } from "../en/format";

export const format: typeof English = {
  format: {
    meetingTitle: (when) => `Réunion du ${when}`,
    defaultTitle: "Réunion",
    titleAt: (time) => `Réunion de ${time}`,
    today: "Aujourd'hui",
    yesterday: "Hier",
    decisions: (n) => (n === 1 ? "1 décision" : `${n} décisions`),
    actions: (n) => (n === 1 ? "1 action" : `${n} actions`),
    waiting: (n) => (n === 1 ? "1 action à valider" : `${n} actions à valider`),
    toReview: "à relire",
    underAMinute: "moins d'une minute",
    minutes: (n) => `${n} min`,
    inProgress: "en cours",
    paused: "en pause",
    interrupted: "interrompue",
    transcriptFailed: "échec de la transcription",
    summaryFailed: "échec du compte rendu",
    preparing: (percent) => `Transcription · ${percent} %`,
    summarizing: "Compte rendu…",
    indexing: "Indexation…",
  },
};

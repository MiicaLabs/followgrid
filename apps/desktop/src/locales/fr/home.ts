import type { home as English } from "../en/home";

export const home: typeof English = {
  home: {
    latest: "Dernière réunion",
    openSummary: "Ouvrir le compte rendu",
    takeaways: "À retenir de vos dernières réunions",
    kinds: { decision: "Décision", action: "Prochaine étape" },
  },
  firstRun: {
    title: "Votre première réunion",
    text: "Votre micro et le son de l'appel sont enregistrés séparément.",
    shortcut: (keys) => `Raccourci : ${keys}.`,
  },
  suggestion: {
    title: "Transcription précise, sur ce Mac",
    lead: "Votre audio ne quitte pas ce Mac pour être transcrit. Rien n'est téléchargé sans votre accord.",
    facts: (name, size, license, ram) =>
      `${name} · ${size} · licence ${license} · au moins ${ram} Go de mémoire`,
    download: "Télécharger",
    notNow: "Pas maintenant",
    downloading: "Téléchargement de la transcription",
    canRecord: "Vous pouvez déjà enregistrer.",
    progress: (done: string, total: string) => `${done} sur ${total}`,
    minutes: (count: number) => `environ ${count} min`,
    verifying: "Vérification du fichier…",
    verifyingHelp: "Encore un instant avant de pouvoir transcrire.",
    received: (size) => `${size} reçus`,
    failed: "Le téléchargement a échoué.",
    checkConnection: "Vérifiez votre connexion internet.",
    kept: (size: string) => `${size} sont déjà là : le téléchargement reprendra à cet endroit.`,
    retry: "Réessayer",
    doneTitle: "Tout est prêt",
    doneBody: "Vos appels seront transcrits sur cet ordinateur, une fois terminés.",
    close: "Terminé",
  },
};

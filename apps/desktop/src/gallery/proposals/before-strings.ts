/** The French wording the app had when the proposals were drawn, where the app has since changed it. */
export const was = {
  actions: {
    hint: "Préparées par l'IA, envoyées seulement après votre validation.",
    approve: "Valider…",
    none: "Rien à valider",
  },
  language: {
    hint: "Système suit la langue de votre ordinateur. Le choix s'applique aux deux fenêtres à la fois.",
  },
  suggestion: {
    title: "Préparons Followgrid pour cet ordinateur",
    lead: (size: string) =>
      `La transcription est réglée sur cet ordinateur : votre audio n'en sort pas. Il lui faut le modèle ci-dessous (${size}, téléchargé une seule fois). Rien n'est téléchargé sans votre accord.`,
    ready: "Prêt",
    overall: (done: string, total: string) => `${done} sur ${total}`,
  },
  models: {
    recommended: "Recommandé pour cet ordinateur",
    groups: { stt: "Transcription" },
    why: { stt: "Transcrit la réunion après l'appel, sur ce Mac : votre audio n'est pas envoyé." },
    downloading: (percent: number) => `Téléchargement… ${percent} %`,
  },
  about: {
    textCloudSummary: "Le fournisseur choisi dans l'onglet IA les reçoit pour rédiger le compte rendu. L'audio reste sur ce Mac.",
    textCloudSpeech:
      "Le fournisseur choisi dans l'onglet IA reçoit l'audio de chaque appel. Avec un compte rendu cloud, la transcription et vos notes sont aussi envoyées.",
  },
  ai: {
    speechCloudNoStt: (provider: string) => `Indisponible pour la transcription avec ${provider}.`,
    strictHelpOn:
      "Followgrid n'envoie hors de ce Mac ni son, ni transcription, ni notes, et les fournisseurs cloud sont désactivés. Les modèles peuvent toujours être téléchargés. Un assistant branché par MCP lit encore vos titres, notes et actions, et vos transcriptions si vous lancez le serveur avec --allow-transcripts.",
    strictOn: "Activé",
    strictOff: "Désactivé",
    speechHint: "Toujours sur cet appareil par défaut.",
    summaryHint: "Rédigé à partir de la transcription et de vos notes, sans jamais les remplacer.",
    speechLocal: "Sur cet appareil",
    speechCloud: "Fournisseur cloud",
    summaryCloud: "Fournisseur cloud",
    speechOff: "Désactivée",
    summaryOff: "Désactivé",
    summaryLanguage: "Langue du compte rendu",
    custom: "Autre (saisir l'URL)",
    keyInKeychain: "Enregistrée dans le Trousseau",
    regionUs: "Fournisseur américain, soumis au CLOUD Act",
    checked: (month: string) =>
      `Modèles recommandés vérifiés en ${month}. Une fois la clé enregistrée, la liste actuelle du fournisseur s'y ajoute.`,
    privacyText: (provider: string) =>
      `Après l'appel, la transcription et vos notes sont envoyées à ${provider}. L'audio n'est pas envoyé.`,
  },
  captureApp: {
    help: "Seules les applications qui jouent du son en ce moment sont listées. Le choix s'applique à partir du prochain enregistrement, et un enregistrement ne démarre pas si l'application choisie n'est pas lancée. Votre micro n'est pas filtré : portez un casque pour qu'il ne capte pas l'autre côté de l'appel.",
  },
  retention: {
    help: "S'applique aux réunions enregistrées à partir de maintenant. L'audio supprimé ne peut pas être récupéré ; la transcription et les notes sont conservées. Avec un espace maximal, l'audio utilisé le moins récemment est supprimé en premier quand la limite est dépassée.",
    budget: "Espace disque maximal en Go (vide pour aucune limite)",
  },
  permissions: {
    recording: "Appuyez sur le raccourci…",
    mic: "Ma voix",
    system: "Audio système",
    title: "Autorisations système",
    intro: "L'enregistrement se fait sur ce Mac, sans bot dans l'appel.",
    microphone: "Microphone",
    systemAudio: "Audio système",
    confirmedByTest: "Confirmé par le test",
    openWhatSettings: (what: string) => `Ouvrir les réglages : ${what.toLowerCase()}`,
    levelsTitle: "Test des niveaux",
    levelsText: "Parlez quelques secondes et lancez une vidéo : les deux jauges doivent bouger séparément.",
    testLevels: "Niveaux du test audio",
  },
  onboarding: {
    intro: "Followgrid enregistre les deux côtés d'un appel sur cet appareil. Accordez les autorisations ci-dessous, puis testez votre audio.",
  },
};

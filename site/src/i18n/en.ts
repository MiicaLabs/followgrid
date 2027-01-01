// English copy for /en/. Keys are the French strings of src/layouts/Landing.astro, whitespace-normalised.
// The build fails on any French string missing here, unless it is listed in `keep`.

/** Strings identical in both languages: brands, names and commands. */
export const keep = new Set([
  'Followgrid',
  'GitHub',
  'Documentation',
  'Questions',
  'Menu',
  'FR',
  'EN',
  'Français',
  'English',
  'Transcription',
  'Export',
  'Windows',
  'brew trust --cask miicalabs/tap/followgrid brew install --cask miicalabs/tap/followgrid',
]);

export const strings = {
  // Head
  'Followgrid, gardez vos appels humains': 'Followgrid, keep your calls human',
  "Followgrid enregistre vos réunions sur votre Mac et rédige un compte rendu relié à l'audio. Gratuit et open source.":
    'Followgrid records your meetings on your Mac and writes a summary linked to the audio. Free and open source.',

  // Navigation
  'Aller au contenu': 'Skip to content',
  'Followgrid, retour en haut de page': 'Followgrid, back to top',
  'Navigation principale': 'Main navigation',
  'Compte rendu': 'Summary',
  'Vos données': 'Your data',
  "L'application": 'The app',
  Langue: 'Language',
  Télécharger: 'Download',

  // Opening
  'Gardez vos appels humains.': 'Keep your calls human.',
  "Followgrid enregistre vos réunions sur votre Mac, avec n'importe quel outil d'appel. Il rédige ensuite un compte rendu relié à l'audio.":
    'Followgrid records your meetings on your Mac, with any calling tool. It then writes a summary linked to the audio.',
  'Télécharger pour Mac': 'Download for Mac',
  'Voir le code': 'View the code',
  'Gratuit et open source. Puce Apple, macOS 14.2 ou plus récent.': 'Free and open source. Apple silicon, macOS 14.2 or later.',
  'Une réunion dans Followgrid, avec le temps de parole, le compte rendu et les décisions horodatées':
    'A meeting in Followgrid, with talk time, the summary and timestamped decisions',

  // Sources
  'Chaque décision renvoie au moment où elle a été dite.': 'Every decision links back to when it was said.',
  "Choisissez une ligne du compte rendu pour retrouver le passage d'où elle vient.":
    'Pick a line of the summary to see the passage it comes from.',
  Décisions: 'Decisions',
  'La sortie reste fixée au 14 janvier.': 'The release stays on 14 January.',
  'La liste des fonctions est figée.': 'The feature list is frozen.',
  'Prochaines étapes': 'Next steps',
  "Relire la page d'accueil avant jeudi.": 'Review the home page before Thursday.',
  'Prévenir le support de la date de sortie.': 'Tell support about the release date.',
  Vous: 'You',
  "Participants à l'appel": 'Call participants',
  "L'appel": 'The call',
  "Bonjour à tous. On a trois sujets : la date de sortie, l'export PDF et la page d'accueil.":
    'Hi everyone. We have three topics: the release date, the PDF export and the home page.',
  'Pour la sortie, on avait dit le 14 janvier. De mon côté, rien ne bloque.':
    'For the release, we said 14 January. Nothing is blocking on my side.',
  "D'accord. Est-ce qu'on fige la liste des fonctions aujourd'hui ?": 'Okay. Do we freeze the feature list today?',
  'Oui, on la fige. Le reste attendra la version suivante.': 'Yes, we freeze it. The rest can wait for the next version.',
  "Il reste la page d'accueil. Qui peut la relire ?": 'That leaves the home page. Who can review it?',
  'Je la relis avant jeudi.': "I'll review it before Thursday.",
  'Je préviens le support de la date de sortie.': "I'll tell support about the release date.",
  "Réunion fictive, sans son. Dans l'application, le clic lance l'audio.":
    'Made-up meeting, no sound. In the app, a click plays the audio.',

  // Data
  'Vous choisissez où passent vos réunions.': 'You choose where your meetings go.',
  "Par défaut, rien n'est envoyé. Un fournisseur n'intervient que si vous le choisissez, avec votre propre clé.":
    'By default, nothing is sent. A provider only steps in if you choose one, with your own key.',
  'Où passent vos réunions': 'Where your meetings go',
  'Tout sur mon Mac': 'Everything on my Mac',
  'Compte rendu chez un fournisseur': 'Summary by a provider',
  'Transcription et compte rendu chez un fournisseur': 'Transcription and summary by a provider',
  Enregistrement: 'Recording',
  'Sur votre Mac': 'On your Mac',
  'Sur votre Mac, avec Ollama par exemple': 'On your Mac, with Ollama for example',
  'Chez votre fournisseur': 'At your provider',
  "Rien n'est envoyé.": 'Nothing is sent.',
  "La transcription et vos notes sont envoyées. L'audio reste sur votre Mac.":
    'The transcript and your notes are sent. The audio stays on your Mac.',
  "L'audio, la transcription et vos notes sont envoyés.": 'The audio, the transcript and your notes are sent.',

  // Screens
  "Ce que vous verrez dans l'application.": 'What you will see in the app.',
  "Écrans de l'application": 'App screens',
  'Qui a dit quoi': 'Who said what',
  "Votre voix et celles de l'appel restent distinctes. Cherchez un mot ou filtrez par voix.":
    'Your voice and the voices on the call stay separate. Search for a word or filter by voice.',
  "La transcription d'une réunion, avec la recherche et le filtre par voix":
    'The transcript of a meeting, with search and the voice filter',
  'Un document à partager': 'A document to share',
  "Choisissez le format et ce que vous gardez. L'export se fait sur votre Mac.":
    'Choose the format and what to keep. The export happens on your Mac.',
  "La fenêtre d'export, avec le choix du format et un aperçu": 'The export window, with the format choice and a preview',
  'Réglages IA': 'AI settings',
  'Le trajet de vos données': 'Where your data goes',
  "L'application montre où passe chaque étape. Local Strict bloque les fournisseurs cloud.":
    'The app shows where each step runs. Local Strict blocks cloud providers.',
  'Les réglages IA, avec le trajet de la transcription et du compte rendu':
    'The AI settings, showing where transcription and summaries run',
  'Premier lancement': 'First launch',
  'Deux autorisations, un essai': 'Two permissions, one test',
  "Vous vérifiez le micro et le son de l'appel avant votre première réunion.":
    'You check the microphone and the call audio before your first meeting.',
  'Le premier lancement, avec les autorisations à donner': 'The first launch, with the permissions to grant',
  'Captures de la version 0.1.0. Les réunions sont fictives.':
    'Screenshots of version 0.1.0 in French; the app is also in English. The meetings are made up.',

  // Exports
  "Exemple d'export Markdown": 'Markdown export example',
  "# Point produit hebdomadaire ## Décisions - La sortie reste fixée au 14 janvier. [0:24](followgrid://play/…?t=24) - La liste des fonctions est figée. [1:48](followgrid://play/…?t=108) ## Actions à suivre - Relire la page d'accueil avant jeudi.":
    `# Weekly product meeting

## Decisions
- The release stays on 14 January.
  [0:24](followgrid://play/…?t=24)
- The feature list is frozen.
  [1:48](followgrid://play/…?t=108)

## Action items
- Review the home page before Thursday.`,
  'Vos notes vont où vous travaillez.': 'Your notes go where you work.',
  'PDF, Word ou Markdown': 'PDF, Word or Markdown',
  'Dans Obsidian, un lien rouvre Followgrid au bon passage.': 'In Obsidian, a link reopens Followgrid at the right passage.',
  'Vos agents, en lecture seule': 'Your agents, read-only',
  "Le serveur MCP leur donne accès à vos réunions. Il s'installe à part, depuis les sources.":
    'The MCP server gives them access to your meetings. It is installed separately, from source.',

  // Status
  'Où en est Followgrid.': 'Where Followgrid stands.',
  'Dans la version 0.1.0': 'In version 0.1.0',
  "Enregistrement avec n'importe quel outil d'appel": 'Recording with any calling tool',
  'Transcription sur le Mac': 'Transcription on the Mac',
  'Compte rendu avec ses sources': 'Summary with its sources',
  'Recherche par mots et par sens': 'Search by words and by meaning',
  'Export PDF, Word et Markdown': 'PDF, Word and Markdown export',
  'Prévu ensuite': 'Planned next',
  'Application reconnue par Apple': 'App notarized by Apple',
  'Actions de suivi à valider': 'Follow-up actions to approve',
  'Extension Chrome': 'Chrome extension',
  "Espace d'équipe": 'Team space',

  // Questions
  "Avant d'installer": 'Before you install',
  'Faut-il une connexion Internet ?': 'Do I need an internet connection?',
  "L'enregistrement et la recherche par mots marchent hors ligne. La transcription aussi, une fois son modèle téléchargé (environ 670 Mo).":
    'Recording and word search work offline. So does transcription, once its model is downloaded (about 670 MB).',
  'Qui rédige le compte rendu ?': 'Who writes the summary?',
  "Le fournisseur que vous choisissez, ou un modèle sur votre Mac avec un outil comme Ollama. Followgrid ne fournit pas de modèle de rédaction. Sans ce choix, vous gardez l'audio, la transcription et vos notes.":
    'The provider you choose, or a model on your Mac with a tool like Ollama. Followgrid does not ship a writing model. Without either, you keep the audio, the transcript and your notes.',
  'Pourquoi macOS bloque-t-il le premier lancement ?': 'Why does macOS block the first launch?',
  "L'application n'est pas encore notarisée par Apple. Avec Homebrew, il n'y a rien à faire. Avec le fichier .dmg, choisissez « Ouvrir quand même » dans Réglages Système, Confidentialité et sécurité.":
    'The app is not notarized by Apple yet. With Homebrew, there is nothing to do. With the .dmg file, choose “Open Anyway” in System Settings, Privacy & Security.',
  'Combien de place prend une réunion ?': 'How much space does a meeting take?',
  "Environ 345 Mo par heure. Vous pouvez supprimer l'audio après quelques jours, ou dès que le texte est prêt.":
    'About 345 MB per hour. You can delete the audio after a few days, or as soon as the text is ready.',
  'Followgrid collecte-t-il des statistiques ?': 'Does Followgrid collect usage statistics?',
  'Non, aucune.': 'No, none.',

  // Install and footer
  'Essayez-le sur votre prochain appel.': 'Try it on your next call.',
  'Aucun compte à créer.': 'No account to create.',
  'Lire le guide': 'Read the guide',
  Copier: 'Copy',
  Copié: 'Copied',
  'Puce Apple, macOS 14.2 ou plus récent.': 'Apple silicon, macOS 14.2 or later.',
  Sécurité: 'Security',
  'Licence Apache 2.0': 'Apache 2.0 license',
};

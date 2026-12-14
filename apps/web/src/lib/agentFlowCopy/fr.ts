import type { AgentFlowBundle } from "./types";

export const FR_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "Démarrer avec un agent d’IA",
    agentTab: "Avec un agent d’IA",
    devTab: "Pour les développeurs",
    agentPrompt: "Utilise Postext (postext.dev) pour concevoir et mettre en page cette publication.",
    agentHint: "Ouvrez Claude Code, Antigravity, Codex ou tout agent d’IA et collez cette phrase — sans coder.",
    devJump: "Voir le démarrage rapide TypeScript",
    copyPromptLabel: "Copier le prompt initial",
    copiedPromptLabel: "Prompt initial copié",
    tablistLabel: "Choisissez comment démarrer avec Postext",
  },
  section: {
    eyebrow: "Sans code · Partir de zéro",
    title: "Ouvrez votre agent d’IA et demandez-lui d’utiliser Postext",
    lead: "Inutile de connaître Markdown, les logiciels de PAO ou le fonctionnement interne de Postext. Ouvrez Claude Code, Antigravity, Codex ou l’agent de votre choix et dirigez votre livre, rapport, magazine ou cours en langage naturel.",
    agentsLabel: "Fonctionne avec Claude Code, Antigravity, Codex, Cursor, Gemini CLI et tout agent compatible",
    pillars: [
      {
        id: "replicate",
        title: "Reproduisez un travail existant",
        description: "Déposez vos fichiers PDF, Word, PowerPoint, InDesign ou EPUB dans un dossier et demandez à votre agent de les reconstruire fidèlement dans Postext — ou de moderniser la maquette en gardant chaque mot.",
      },
      {
        id: "create",
        title: "Créez une publication de zéro",
        description: "Apportez des notes brutes, des brouillons, des transcriptions ou une simple idée. Votre agent propose la structure, dessine la maquette et compose livres, rapports ou cahiers prêts à imprimer.",
      },
      {
        id: "aesthetic",
        title: "Guidez l’esthétique sans jargon",
        description: "Partagez des captures de livres qui vous inspirent, vos couleurs de marque ou l’ambiance voulue (« roman chaleureux », « rapport suisse épuré »). Comparez deux pistes sur le chapitre 1 avant de continuer.",
      },
      {
        id: "iterate",
        title: "Examinez et itérez sans effort",
        description: "Ouvrez le fichier .postext dans le Sandbox du navigateur pour voir le livre en 3D, PDF, HTML et EPUB. Demandez des marges plus larges, de nouveaux encadrés ou des traductions complètes sans jamais casser la maquette.",
      },
    ],
    exampleEyebrow: "Rien de plus",
    exampleTitle: "Une conversation en langage naturel",
    turns: [
      {
        step: "01 · Démarrer",
        text: "« Utilise Postext (postext.dev) pour transformer mes notes dans ./brouillons en un livret A5 chaleureux, avec de belles ouvertures de chapitre et des encadrés conseils. »",
      },
      {
        step: "02 · Esthétique",
        text: "« Reprends les grandes marges de reference.png avec notre bleu marine et sable chaud. Montre-moi d’abord deux variantes visuelles du chapitre 1. »",
      },
      {
        step: "03 · Itérer",
        text: "« J’adore la variante A ! Donne un peu plus d’air aux titres, ajoute une édition anglaise avec la même maquette et exporte le PDF et le .postext. »",
      },
    ],
    ctaLabel: "Lire le guide non technique pour agents",
    secondaryLabel: "Essayer un livre en direct dans le Sandbox",
  },
  install: {
    tablistLabel: "Choisissez votre point de départ",
    agentTab: "Avec un agent d’IA (sans code)",
    devTab: "Avec TypeScript",
    agentEyebrow: "Zéro installation",
    agentTitle: "Ouvrez votre agent et demandez Postext",
    agentLead: "Aucun paquet à installer, aucune syntaxe à mémoriser. Ouvrez Claude Code, Antigravity ou Codex dans votre dossier de projet et décrivez la publication souhaitée.",
    agentBullets: [
      "Reproduisez un PDF, Word, PowerPoint ou InDesign existant — ou partez de zéro",
      "Partagez des captures, logos ou mots simples pour guider l’esthétique",
      "Vérifiez le livre fini en 3D, PDF, HTML et EPUB directement dans votre navigateur",
    ],
    promptFileTitle: "premier-message.txt",
    promptText: `Utilise Postext (https://postext.dev) pour concevoir et mettre en page cette publication.\nLis postext.dev/llms.txt (ou installe la skill officielle Postext si utile),\ngénère des pages d'aperçu du chapitre 1 pour valider l'esthétique ensemble\net exporte un PDF prêt pour l'imprimeur ainsi qu'un fichier .postext pour le Sandbox.`,
    agentCta: "Lire le guide pour agents",
    sandboxCta: "Essayer le Sandbox",
  },
};

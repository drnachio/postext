import type { AgentFlowBundle } from "./types";

export const CA_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "Comença amb un agent d’IA",
    agentTab: "Amb un agent d’IA",
    devTab: "Per a desenvolupadors",
    agentPrompt: "Fes servir Postext (postext.dev) per dissenyar i maquetar aquesta publicació.",
    agentHint: "Obre Claude Code, Antigravity, Codex o qualsevol agent d’IA i enganxa-ho — sense programar.",
    devJump: "Veure l’inici ràpid en TypeScript",
    copyPromptLabel: "Copia el prompt inicial",
    copiedPromptLabel: "Prompt inicial copiat",
    tablistLabel: "Tria com començar amb Postext",
  },
  section: {
    eyebrow: "Sense programar · Des de zero",
    title: "Obre el teu agent d’IA i demana-li que usi Postext",
    lead: "No cal saber Markdown, dominar programes de maquetació ni entendre com funciona Postext per dins. Obre Claude Code, Antigravity, Codex o el sistema agèntic que prefereixis i dirigeix el teu llibre, informe, revista o curs en llenguatge natural.",
    agentsLabel: "Funciona amb Claude Code, Antigravity, Codex, Cursor, Gemini CLI i qualsevol agent compatible",
    pillars: [
      {
        id: "replicate",
        title: "Replica treballs que ja tens",
        description: "Posa el teu PDF, Word, PowerPoint, InDesign o EPUB en una carpeta i demana a l’agent que el reconstrueixi fidelment a Postext — o que en renovi el disseny conservant cada paraula.",
      },
      {
        id: "create",
        title: "Crea una publicació nova des de zero",
        description: "Porta notes soltes, esborranys, transcripcions o només una idea. L’agent proposa l’estructura, dissenya les pàgines i maqueta llibres, informes o quaderns a punt per a impremta.",
      },
      {
        id: "aesthetic",
        title: "Dona referències estètiques sense argot",
        description: "Comparteix captures de llibres que t’agraden, els teus colors de marca o el to que busques («novel·la càlida», «informe suís net»). Compara dues opcions visuals al capítol 1 abans de continuar.",
      },
      {
        id: "iterate",
        title: "Revisa i itera sense esforç",
        description: "Obre el fitxer .postext al Sandbox del navegador per veure el llibre en 3D, PDF, HTML i EPUB. Demana marges més amplis, nous requadres o traduccions completes sense trencar mai el disseny.",
      },
    ],
    exampleEyebrow: "No cal res més",
    exampleTitle: "Una conversa en llenguatge natural",
    turns: [
      {
        step: "01 · Comença",
        text: "«Fes servir Postext (postext.dev) per convertir les meves notes de ./esborranys en un manual A5 proper, amb obertures de capítol clares i requadres de consells.»",
      },
      {
        step: "02 · Estètica",
        text: "«Recull els marges amplis de referencia.png amb el nostre blau marí i sorra càlida. Ensenya’m primer dues opcions visuals per al capítol 1.»",
      },
      {
        step: "03 · Itera",
        text: "«Em quedo amb l’opció A! Dona una mica més d’aire als títols, afegeix una edició en anglès amb el mateix disseny i exporta PDF i .postext.»",
      },
    ],
    ctaLabel: "Llegeix la guia no tècnica per a agents",
    secondaryLabel: "Prova un llibre en directe al Sandbox",
  },
  install: {
    tablistLabel: "Tria el teu punt de partida",
    agentTab: "Amb un agent d’IA (sense codi)",
    devTab: "Amb TypeScript",
    agentEyebrow: "Sense instal·lació",
    agentTitle: "Obre el teu agent i demana-li Postext",
    agentLead: "Sense paquets per instal·lar ni sintaxi per memoritzar. Obre Claude Code, Antigravity o Codex a la teva carpeta de projecte i descriu la publicació que vols.",
    agentBullets: [
      "Replica un PDF, Word, PowerPoint o InDesign que ja tens — o comença des de zero",
      "Comparteix captures, logotips o paraules quotidianes per guiar l’estètica",
      "Revisa el llibre acabat en 3D, PDF, HTML i EPUB directament al navegador",
    ],
    promptFileTitle: "primer-missatge.txt",
    promptText: `Fes servir Postext (https://postext.dev) per dissenyar i maquetar aquesta publicació.\nLlegeix postext.dev/llms.txt (o instal·la la skill oficial de Postext si t'ajuda),\ngenera pàgines de mostra del capítol 1 per acordar l'estètica\ni exporta un PDF a punt per a impremta i un fitxer .postext per al Sandbox.`,
    agentCta: "Llegeix la guia per a agents",
    sandboxCta: "Prova el Sandbox",
  },
};

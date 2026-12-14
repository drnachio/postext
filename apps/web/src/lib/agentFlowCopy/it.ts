import type { AgentFlowBundle } from "./types";

export const IT_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "Inizia con un agente IA",
    agentTab: "Con un agente IA",
    devTab: "Per sviluppatori",
    agentPrompt: "Usa Postext (postext.dev) per progettare e impaginare questa pubblicazione.",
    agentHint: "Apri Claude Code, Antigravity, Codex o qualsiasi agente IA e incolla questa frase — senza scrivere codice.",
    devJump: "Vedi avvio rapido in TypeScript",
    copyPromptLabel: "Copia il prompt iniziale",
    copiedPromptLabel: "Prompt iniziale copiato",
    tablistLabel: "Scegli come iniziare con Postext",
  },
  section: {
    eyebrow: "Senza codice · Da zero",
    title: "Apri il tuo agente IA e chiedigli di usare Postext",
    lead: "Non devi conoscere Markdown, programmi di impaginazione o come funziona Postext sotto il cofano. Apri Claude Code, Antigravity, Codex o l’agente che preferisci e guida il tuo libro, report, rivista o corso in linguaggio naturale.",
    agentsLabel: "Funziona con Claude Code, Antigravity, Codex, Cursor, Gemini CLI e qualsiasi agente compatibile",
    pillars: [
      {
        id: "replicate",
        title: "Replica lavori che hai già",
        description: "Metti i tuoi PDF, Word, PowerPoint, InDesign o EPUB in una cartella e chiedi all’agente di ricostruirli fedelmente in Postext — oppure di rinnovarne lo stile mantenendo ogni parola.",
      },
      {
        id: "create",
        title: "Crea qualcosa di nuovo da zero",
        description: "Porta appunti grezzi, bozze, trascrizioni o una semplice idea. Il tuo agente propone la struttura, progetta le pagine e compone libri, report o quaderni pronti per la stampa.",
      },
      {
        id: "aesthetic",
        title: "Dai indicazioni estetiche senza gergo",
        description: "Condividi screenshot di libri che ami, i colori del brand o l’atmosfera desiderata («romanzo caldo», «report svizzero pulito»). Confronta due proposte sul capitolo 1 prima di proseguire.",
      },
      {
        id: "iterate",
        title: "Rivedi e itera senza fatica",
        description: "Apri il file .postext nella Sandbox del browser per controllare pagine 3D, PDF, HTML ed EPUB. Chiedi margini più ampi, nuovi riquadri o traduzioni complete senza mai rompere il layout.",
      },
    ],
    exampleEyebrow: "Non serve altro",
    exampleTitle: "Una conversazione in linguaggio naturale",
    turns: [
      {
        step: "01 · Inizia",
        text: "«Usa Postext (postext.dev) per trasformare i miei appunti in ./bozze in un manuale A5 accogliente, con aperture di capitolo chiare e riquadri di consigli.»",
      },
      {
        step: "02 · Estetica",
        text: "«Riprendi i margini ariosi di riferimento.png con il nostro blu notte e sabbia calda. Mostrami prima due varianti visive del capitolo 1.»",
      },
      {
        step: "03 · Itera",
        text: "«Adoro l’opzione A! Dai un po’ più di respiro ai titoli, aggiungi un’edizione in inglese con lo stesso design ed esporta PDF e .postext.»",
      },
    ],
    ctaLabel: "Leggi la guida non tecnica per agenti",
    secondaryLabel: "Prova un libro dal vivo nella Sandbox",
  },
  install: {
    tablistLabel: "Scegli il tuo punto di partenza",
    agentTab: "Con un agente IA (senza codice)",
    devTab: "Con TypeScript",
    agentEyebrow: "Zero configurazione",
    agentTitle: "Apri il tuo agente e chiedi Postext",
    agentLead: "Nessun pacchetto da installare, nessuna sintassi da imparare. Apri Claude Code, Antigravity o Codex nella cartella del progetto e descrivi la pubblicazione che vuoi.",
    agentBullets: [
      "Replica un PDF, Word, PowerPoint o InDesign esistente — oppure parti da zero",
      "Condividi screenshot, loghi o parole quotidiane per guidare l’estetica",
      "Esamina il libro finito in 3D, PDF, HTML ed EPUB direttamente nel browser",
    ],
    promptFileTitle: "primo-messaggio.txt",
    promptText: `Usa Postext (https://postext.dev) per progettare e impaginare questa pubblicazione.\nLeggi postext.dev/llms.txt (o installa la skill ufficiale di Postext se utile),\ngenera pagine di anteprima del capitolo 1 per concordare l'estetica\ned esporta sia un PDF pronto per la stampa sia un file .postext per la Sandbox.`,
    agentCta: "Leggi la guida per agenti",
    sandboxCta: "Prova la Sandbox",
  },
};

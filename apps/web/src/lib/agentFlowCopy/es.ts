import type { AgentFlowBundle } from "./types";

export const ES_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "Empieza con un agente de IA",
    agentTab: "Con un agente de IA",
    devTab: "Para desarrolladores",
    agentPrompt: "Usa Postext (postext.dev) para diseñar y maquetar esta publicación.",
    agentHint: "Abre Claude Code, Antigravity, Codex o cualquier agente de IA y pega esto — sin programar.",
    devJump: "Ver inicio rápido en TypeScript",
    copyPromptLabel: "Copiar prompt inicial",
    copiedPromptLabel: "Prompt inicial copiado",
    tablistLabel: "Elige cómo empezar con Postext",
  },
  section: {
    eyebrow: "Sin programar · Desde cero",
    title: "Abre tu agente de IA y pídele que use Postext",
    lead: "No necesitas saber Markdown, manejar programas de maquetación ni entender cómo funciona Postext por dentro. Abre Claude Code, Antigravity, Codex o el sistema agéntico que prefieras y dirige tu libro, informe, revista o curso en lenguaje natural.",
    agentsLabel: "Funciona con Claude Code, Antigravity, Codex, Cursor, Gemini CLI y cualquier agente compatible",
    pillars: [
      {
        id: "replicate",
        title: "Replica trabajos que ya tienes",
        description: "Deja tu PDF, Word, PowerPoint, InDesign o EPUB en una carpeta y pide a tu agente que lo reconstruya fielmente en Postext — o que renueve su diseño manteniendo cada palabra.",
      },
      {
        id: "create",
        title: "Crea una publicación nueva desde cero",
        description: "Trae notas sueltas, borradores, transcripciones o una simple idea. Tu agente propone la estructura, diseña las páginas y maqueta libros, informes o cuadernos listos para imprenta.",
      },
      {
        id: "aesthetic",
        title: "Da referencias estéticas sin jerga",
        description: "Comparte capturas de libros que admiras, tus colores de marca o el tono que buscas («novela cálida», «informe suizo limpio»). Compara dos opciones visuales en el capítulo 1 antes de seguir.",
      },
      {
        id: "iterate",
        title: "Revisa e itera sin esfuerzo",
        description: "Abre el archivo .postext en el Sandbox del navegador para ver el libro en 3D, PDF, HTML y EPUB. Pide márgenes más amplios, nuevos recuadros o traducciones completas sin romper jamás el diseño.",
      },
    ],
    exampleEyebrow: "No hace falta más",
    exampleTitle: "Una conversación en lenguaje natural",
    turns: [
      {
        step: "01 · Empieza",
        text: "«Usa Postext (postext.dev) para convertir mis notas de ./borradores en un manual A5 cercano, con aperturas de capítulo claras y recuadros de consejos.»",
      },
      {
        step: "02 · Estética",
        text: "«Recoge los márgenes amplios de referencia.png con nuestro azul marino y arena cálida. Enséñame primero dos opciones visuales para el capítulo 1.»",
      },
      {
        step: "03 · Itera",
        text: "«¡Me quedo con la opción A! Da un poco más de aire a los títulos, añade una edición en inglés con el mismo diseño y exporta PDF y .postext.»",
      },
    ],
    ctaLabel: "Leer la guía no técnica para agentes",
    secondaryLabel: "Probar un libro en vivo en el Sandbox",
  },
  install: {
    tablistLabel: "Elige tu punto de partida",
    agentTab: "Con un agente de IA (sin código)",
    devTab: "Con TypeScript",
    agentEyebrow: "Sin instalación",
    agentTitle: "Abre tu agente y pídele Postext",
    agentLead: "Sin paquetes que instalar ni sintaxis que memorizar. Abre Claude Code, Antigravity o Codex en tu carpeta de proyecto y describe la publicación que quieres.",
    agentBullets: [
      "Replica un PDF, Word, PowerPoint o InDesign que ya tienes — o empieza desde cero",
      "Comparte capturas, logotipos o palabras cotidianas para guiar la estética",
      "Revisa el libro terminado en 3D, PDF, HTML y EPUB directamente en tu navegador",
    ],
    promptFileTitle: "primer-mensaje.txt",
    promptText: `Usa Postext (https://postext.dev) para diseñar y maquetar esta publicación.\nConsulta postext.dev/llms.txt (o instala la skill oficial de Postext si te ayuda),\ngenera páginas de muestra del capítulo 1 para acordar la estética\ny exporta un PDF listo para imprenta y un archivo .postext para el Sandbox.`,
    agentCta: "Leer la guía para agentes",
    sandboxCta: "Probar el Sandbox",
  },
};

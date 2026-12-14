import type { AgentFlowBundle } from "./types";

export const DE_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "Mit einem KI-Agenten starten",
    agentTab: "Mit einem KI-Agenten",
    devTab: "Für Entwickler",
    agentPrompt: "Nutze Postext (postext.dev), um diese Publikation zu gestalten und zu setzen.",
    agentHint: "Öffnen Sie Claude Code, Antigravity, Codex oder einen anderen KI-Agenten und fügen Sie das ein – ganz ohne Code.",
    devJump: "Zum TypeScript-Schnellstart",
    copyPromptLabel: "Start-Prompt kopieren",
    copiedPromptLabel: "Start-Prompt kopiert",
    tablistLabel: "Wählen Sie Ihren Einstieg in Postext",
  },
  section: {
    eyebrow: "Ohne Code · Von Grund auf",
    title: "Öffnen Sie einfach Ihren KI-Agenten und bitten Sie ihn um Postext",
    lead: "Sie müssen weder Markdown noch Satzsoftware beherrschen oder wissen, wie Postext intern arbeitet. Öffnen Sie Claude Code, Antigravity, Codex oder den Agenten Ihrer Wahl und steuern Sie Buch, Bericht, Magazin oder Kurs in ganz normaler Sprache.",
    agentsLabel: "Funktioniert mit Claude Code, Antigravity, Codex, Cursor, Gemini CLI und jedem kompatiblen Agenten",
    pillars: [
      {
        id: "replicate",
        title: "Vorhandene Arbeiten nachbauen",
        description: "Legen Sie Ihre PDF-, Word-, PowerPoint-, InDesign- oder EPUB-Dateien in einen Ordner und bitten Sie den Agenten, sie originalgetreu in Postext nachzubauen – oder das Design frisch aufzuräumen.",
      },
      {
        id: "create",
        title: "Etwas völlig Neues von Grund auf erstellen",
        description: "Bringen Sie Notizen, Entwürfe, Transkripte oder einfach eine Idee mit. Ihr Agent schlägt die Struktur vor, entwirft die Seiten und setzt druckreife Bücher, Berichte oder Arbeitshefte.",
      },
      {
        id: "aesthetic",
        title: "Ästhetik ohne Fachjargon steuern",
        description: "Teilen Sie Screenshots von Büchern, die Ihnen gefallen, Ihre Markenfarben oder das gewünschte Gefühl („warmer Roman“, „klarer Schweizer Bericht“). Vergleichen Sie zwei Entwürfe an Kapitel 1.",
      },
      {
        id: "iterate",
        title: "Mühelos prüfen und weiterentwickeln",
        description: "Öffnen Sie die .postext-Datei in der Browser-Sandbox für 3D-Ansicht, PDF, HTML und EPUB. Wünschen Sie breitere Ränder, neue Infoboxen oder komplette Übersetzungen, ohne je das Layout zu zerstören.",
      },
    ],
    exampleEyebrow: "Mehr braucht es nicht",
    exampleTitle: "Ein Gespräch in normaler Sprache",
    turns: [
      {
        step: "01 · Start",
        text: "„Nutze Postext (postext.dev), um meine Notizen in ./entwuerfe in ein freundliches A5-Handbuch mit klaren Kapitelanfängen und Tipp-Boxen zu verwandeln.“",
      },
      {
        step: "02 · Ästhetik",
        text: "„Übernimm die großzügigen Ränder aus referenz.png mit unserem Tiefblau und warmem Sand. Zeige mir zuerst zwei visuelle Varianten für Kapitel 1.“",
      },
      {
        step: "03 · Iterieren",
        text: "„Variante A passt perfekt! Gib den Kapitelüberschriften etwas mehr Luft, ergänze eine englische Ausgabe im selben Design und exportiere PDF plus .postext.“",
      },
    ],
    ctaLabel: "Nicht-technischen Agenten-Leitfaden lesen",
    secondaryLabel: "Ein echtes Buch in der Sandbox testen",
  },
  install: {
    tablistLabel: "Wählen Sie Ihren Startweg",
    agentTab: "Mit einem KI-Agenten (ohne Code)",
    devTab: "Mit TypeScript",
    agentEyebrow: "Null Einrichtung",
    agentTitle: "Agent öffnen und Postext anfordern",
    agentLead: "Keine Pakete installieren, keine Syntax lernen. Öffnen Sie Claude Code, Antigravity oder Codex in Ihrem Projektordner und beschreiben Sie die gewünschte Publikation.",
    agentBullets: [
      "Bauen Sie vorhandene PDF-, Word-, PowerPoint- oder InDesign-Dateien nach – oder starten Sie bei Null",
      "Teilen Sie Screenshots, Logos oder Alltagsworte für die gewünschte Ästhetik",
      "Prüfen Sie das fertige Buch in 3D, PDF, HTML und EPUB direkt im Browser",
    ],
    promptFileTitle: "erste-nachricht.txt",
    promptText: `Nutze Postext (https://postext.dev), um diese Publikation zu gestalten und zu setzen.\nLies postext.dev/llms.txt (oder installiere bei Bedarf die offizielle Postext-Skill),\nrendere Vorschauseiten von Kapitel 1 zur Abstimmung der Ästhetik\nund exportiere sowohl ein druckfertiges PDF als auch eine .postext-Datei für die Sandbox.`,
    agentCta: "Agenten-Leitfaden lesen",
    sandboxCta: "Sandbox ausprobieren",
  },
};

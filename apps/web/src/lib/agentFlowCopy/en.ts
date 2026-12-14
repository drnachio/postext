import type { AgentFlowBundle } from "./types";

export const EN_AGENT_FLOW: AgentFlowBundle = {
  hero: {
    agentCta: "Start with an AI agent",
    agentTab: "With an AI agent",
    devTab: "For developers",
    agentPrompt: "Use Postext (postext.dev) to design and typeset this publication.",
    agentHint: "Open Claude Code, Antigravity, Codex, or any AI agent and paste this — no code needed.",
    devJump: "See TypeScript quick start",
    copyPromptLabel: "Copy starter prompt",
    copiedPromptLabel: "Starter prompt copied",
    tablistLabel: "Choose how to start with Postext",
  },
  section: {
    eyebrow: "No code · Start from zero",
    title: "Just open your AI agent and tell it to use Postext",
    lead: "You don’t need to know Markdown, layout software, or how Postext works inside. Open Claude Code, Antigravity, Codex, or whichever agent you prefer, and direct your book, report, magazine, or course in plain language.",
    agentsLabel: "Works with Claude Code, Antigravity, Codex, Cursor, Gemini CLI, and any compatible agent",
    pillars: [
      {
        id: "replicate",
        title: "Replicate work you already have",
        description: "Put your PDF, Word, PowerPoint, InDesign, or EPUB files in a folder and ask your agent to rebuild them faithfully in Postext — or refresh the layout while keeping every word.",
      },
      {
        id: "create",
        title: "Create something new from scratch",
        description: "Bring rough notes, drafts, transcripts, or just an idea. Your agent proposes the structure, designs the pages, and builds print-grade books, reports, or workbooks.",
      },
      {
        id: "aesthetic",
        title: "Give aesthetic input without jargon",
        description: "Share screenshots of books you love, your brand colors, or describe the mood (“warm literary novel”, “crisp Swiss report”). Compare two visual options on Chapter 1 before committing.",
      },
      {
        id: "iterate",
        title: "Review and iterate effortlessly",
        description: "Open the .postext file in the browser Sandbox to inspect 3D spreads, PDF, HTML, and EPUB. Ask for wider margins, new callouts, or full translations without ever breaking the layout.",
      },
    ],
    exampleEyebrow: "All it takes",
    exampleTitle: "A plain-language conversation",
    turns: [
      {
        step: "01 · Start",
        text: "“Use Postext (postext.dev) to turn my notes in ./drafts into a welcoming A5 handbook with clear chapter openers and tip boxes.”",
      },
      {
        step: "02 · Aesthetics",
        text: "“Match the airy margins in reference.png with our navy and warm sand colors. Show me two visual options for Chapter 1 first.”",
      },
      {
        step: "03 · Iterate",
        text: "“Love Option A! Give chapter titles a bit more room, add a Spanish edition with the same design, and export PDF plus .postext.”",
      },
    ],
    ctaLabel: "Read the non-technical agent guide",
    secondaryLabel: "Try a live book in the Sandbox",
  },
  install: {
    tablistLabel: "Choose your starting path",
    agentTab: "With an AI agent (no code)",
    devTab: "With TypeScript",
    agentEyebrow: "Zero setup",
    agentTitle: "Open your agent and ask for Postext",
    agentLead: "No packages to install, no syntax to memorize. Open Claude Code, Antigravity, or Codex in your project folder and describe the publication you want.",
    agentBullets: [
      "Replicate an existing PDF, Word, PowerPoint, or InDesign file — or start from scratch",
      "Share screenshots, logos, or everyday words to steer the aesthetic",
      "Inspect the finished book in 3D, PDF, HTML, and EPUB right in your browser",
    ],
    promptFileTitle: "first-message.txt",
    promptText: `Use Postext (https://postext.dev) to design and typeset this publication.\nRead postext.dev/llms.txt (or install the official Postext skill if helpful),\nrender preview pages of Chapter 1 so we can agree on the aesthetic,\nand export both a print-ready PDF and a .postext file for the Sandbox.`,
    agentCta: "Read the agent guide",
    sandboxCta: "Try the Sandbox",
  },
};

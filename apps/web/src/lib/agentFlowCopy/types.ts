export interface HeroAgentCopy {
  agentCta: string;
  agentTab: string;
  devTab: string;
  agentPrompt: string;
  agentHint: string;
  devJump: string;
  copyPromptLabel: string;
  copiedPromptLabel: string;
  tablistLabel: string;
}

export interface AgentPillarCopy {
  id: "replicate" | "create" | "aesthetic" | "iterate";
  title: string;
  description: string;
}

export interface AgentPromptTurnCopy {
  step: string;
  text: string;
}

export interface AgentStartSectionCopy {
  eyebrow: string;
  title: string;
  lead: string;
  agentsLabel: string;
  pillars: [AgentPillarCopy, AgentPillarCopy, AgentPillarCopy, AgentPillarCopy];
  exampleEyebrow: string;
  exampleTitle: string;
  turns: [AgentPromptTurnCopy, AgentPromptTurnCopy, AgentPromptTurnCopy];
  ctaLabel: string;
  secondaryLabel: string;
}

export interface InstallAgentCopy {
  tablistLabel: string;
  agentTab: string;
  devTab: string;
  agentEyebrow: string;
  agentTitle: string;
  agentLead: string;
  agentBullets: [string, string, string];
  promptFileTitle: string;
  promptText: string;
  agentCta: string;
  sandboxCta: string;
}

export interface AgentFlowBundle {
  hero: HeroAgentCopy;
  section: AgentStartSectionCopy;
  install: InstallAgentCopy;
}

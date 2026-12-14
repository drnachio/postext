import { describe, expect, it } from "vitest";
import { routing } from "@/i18n/routing";
import { getAgentFlowCopy } from "./agentFlowCopy";
import { getDocsLearningCopy, getProfilesCopy } from "./profilesCopy";
import { homeMarkdown } from "./markdown/pages";

describe("non-technical agent-first landing and docs copy", () => {
  it("provides complete agent flow copy and agent-first ordering across all 12 locales", () => {
    for (const locale of routing.locales) {
      const flow = getAgentFlowCopy(locale);
      expect(flow.hero.agentCta.length, `${locale} hero.agentCta`).toBeGreaterThan(0);
      expect(flow.hero.agentPrompt, `${locale} hero.agentPrompt`).toContain("Postext");
      expect(flow.section.pillars.map((p) => p.id), `${locale} section.pillars`).toEqual([
        "replicate",
        "create",
        "aesthetic",
        "iterate",
      ]);
      expect(flow.section.turns.length, `${locale} section.turns`).toBe(3);
      expect(flow.install.agentBullets.length, `${locale} install.agentBullets`).toBe(3);
      expect(flow.install.promptText, `${locale} install.promptText`).toContain("https://postext.dev");

      const profiles = getProfilesCopy(locale);
      expect(profiles.cards[0]?.id, `${locale} first profile card`).toBe("ai");
      expect(profiles.cards[0]?.href, `${locale} first profile card href`).toBe("/docs/start-with-agents");

      const learning = getDocsLearningCopy(locale);
      expect(learning.paths[0]?.id, `${locale} first learning path`).toBe("agent-zero");
      expect(learning.paths[0]?.featured, `${locale} featured learning path`).toBe(true);
      expect(learning.paths[0]?.steps[0]?.href, `${locale} first learning step`).toBe("/docs/start-with-agents");

      const md = homeMarkdown(locale);
      expect(md, `${locale} homeMarkdown agent section`).toContain(flow.section.title);
      expect(md, `${locale} homeMarkdown agent guide link`).toContain(`/docs/start-with-agents.md`);
    }
  });
});

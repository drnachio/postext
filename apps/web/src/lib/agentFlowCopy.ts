import { siteLocale, type SiteLocale } from "@/i18n/locales";
import type { AgentFlowBundle } from "./agentFlowCopy/types";
import { AR_AGENT_FLOW } from "./agentFlowCopy/ar";
import { CA_AGENT_FLOW } from "./agentFlowCopy/ca";
import { DE_AGENT_FLOW } from "./agentFlowCopy/de";
import { EL_AGENT_FLOW } from "./agentFlowCopy/el";
import { EN_AGENT_FLOW } from "./agentFlowCopy/en";
import { ES_AGENT_FLOW } from "./agentFlowCopy/es";
import { FR_AGENT_FLOW } from "./agentFlowCopy/fr";
import { IT_AGENT_FLOW } from "./agentFlowCopy/it";
import { JA_AGENT_FLOW } from "./agentFlowCopy/ja";
import { PT_AGENT_FLOW } from "./agentFlowCopy/pt";
import { RU_AGENT_FLOW } from "./agentFlowCopy/ru";
import { ZH_AGENT_FLOW } from "./agentFlowCopy/zh";

export type {
  AgentFlowBundle,
  AgentPillarCopy,
  AgentPromptTurnCopy,
  AgentStartSectionCopy,
  HeroAgentCopy,
  InstallAgentCopy,
} from "./agentFlowCopy/types";

const BUNDLES: Record<SiteLocale, AgentFlowBundle> = {
  ar: AR_AGENT_FLOW,
  ca: CA_AGENT_FLOW,
  de: DE_AGENT_FLOW,
  el: EL_AGENT_FLOW,
  en: EN_AGENT_FLOW,
  es: ES_AGENT_FLOW,
  fr: FR_AGENT_FLOW,
  it: IT_AGENT_FLOW,
  ja: JA_AGENT_FLOW,
  pt: PT_AGENT_FLOW,
  ru: RU_AGENT_FLOW,
  zh: ZH_AGENT_FLOW,
};

export function getAgentFlowCopy(locale: string): AgentFlowBundle {
  return BUNDLES[siteLocale(locale)];
}

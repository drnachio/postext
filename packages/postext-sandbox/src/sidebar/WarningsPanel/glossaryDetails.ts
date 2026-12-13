// The detail line of the Checks panel's glossary warnings (#1961): the
// entry at fault and what is wrong, and the words written out where a use
// was meant (#1991).
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type GlossaryPayload = Extract<WarningPayload, { kind: 'glossary' | 'glossaryUnmarkedUse' }>;

export function glossaryDetail(payload: GlossaryPayload, labels: SandboxLabels): string {
  if (payload.kind === 'glossaryUnmarkedUse') return labels.warningsGlossaryUnmarkedUseDetail.replaceAll('__text__', payload.text).replaceAll('__id__', payload.id);
  const text = {
    undefinedTerm: labels.warningsGlossaryUndefinedTermDetail,
    duplicateId: labels.warningsGlossaryDuplicateIdDetail,
    unreadable: labels.warningsGlossaryUnreadableDetail,
    noId: labels.warningsGlossaryNoIdDetail,
    seeUnknown: labels.warningsGlossarySeeUnknownDetail,
  }[payload.problem]
    .replaceAll('__id__', payload.id ?? '')
    .replaceAll('__target__', payload.target ?? '');
  // An unreadable block: the YAML reader's own message first.
  return payload.message ? `${payload.message} — ${text}` : text;
}

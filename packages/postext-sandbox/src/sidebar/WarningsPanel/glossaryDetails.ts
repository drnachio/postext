// The detail line of the Checks panel's glossary warnings (#1961): the
// entry at fault and what is wrong.
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type GlossaryPayload = Extract<WarningPayload, { kind: 'glossary' }>;

export function glossaryDetail(payload: GlossaryPayload, labels: SandboxLabels): string {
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

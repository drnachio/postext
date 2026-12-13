// The detail line of a `codeCallout` warning (#2010): which marker or item
// of a listing does not match its explanation list.
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

export function codeCalloutDetail(payload: Extract<WarningPayload, { kind: 'codeCallout' }>, labels: SandboxLabels): string {
  const text = {
    missingItem: labels.warningsCodeCalloutMissingItem,
    orphanItem: labels.warningsCodeCalloutOrphanItem,
    noList: labels.warningsCodeCalloutNoList,
    outOfOrder: labels.warningsCodeCalloutOutOfOrder,
    mixedNumbering: labels.warningsCodeCalloutMixedNumbering,
    lineOutOfRange: labels.warningsCodeCalloutLineOutOfRange,
  }[payload.problem];
  return `${payload.lang ? `\`\`\`${payload.lang} ` : ''}{callouts} — ${text.replace('__n__', String(payload.number ?? payload.line ?? ''))}`;
}

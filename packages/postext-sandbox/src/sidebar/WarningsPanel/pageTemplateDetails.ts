// The detail lines of the Checks panel's page-template warnings (#853):
// split out of details.ts to keep it under the size limit.
import type { PageTemplateWarningKind } from 'postext';
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

/** A page-template warning (#853): the JSON pointer, the value at fault,
 *  what the engine does, and the closest name that exists. */
export function pageTemplateDetail(payload: Extract<WarningPayload, { kind: PageTemplateWarningKind }>, labels: SandboxLabels): string {
  const detail = PAGE_TEMPLATE_DETAIL[payload.kind](labels)
    .replace('__used__', payload.used)
    .replace('__resource__', payload.resourceId !== undefined ? `#${payload.resourceId}` : '');
  const suggestion = payload.suggestion ? ` ${labels.warningsUnknownConfigKeySuggestion.replace('__suggestion__', payload.suggestion)}` : '';
  return `${payload.path}: "${payload.value}" — ${detail}${suggestion}`;
}

const PAGE_TEMPLATE_DETAIL: Record<PageTemplateWarningKind, (labels: SandboxLabels) => string> = {
  templateDuplicate: (l) => l.warningsTemplateDuplicateDetail,
  templateExtendsCycle: (l) => l.warningsTemplateExtendsCycleDetail,
  templateExtendsUnknown: (l) => l.warningsTemplateExtendsUnknownDetail,
  frameDuplicate: (l) => l.warningsFrameDuplicateDetail,
  frameStyleUnknown: (l) => l.warningsFrameStyleUnknownDetail,
  frameAnchorUnknown: (l) => l.warningsFrameAnchorUnknownDetail,
  frameMinMax: (l) => l.warningsFrameMinMaxDetail,
  groupFrameUnknown: (l) => l.warningsGroupFrameUnknownDetail,
  groupFrameTwice: (l) => l.warningsGroupFrameTwiceDetail,
  frameChainLoop: (l) => l.warningsFrameChainLoopDetail,
  overflowTargetUnknown: (l) => l.warningsOverflowTargetUnknownDetail,
  labelStyleUnknown: (l) => l.warningsLabelStyleUnknownDetail,
};

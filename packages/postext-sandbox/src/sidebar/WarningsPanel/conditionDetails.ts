// The detail lines of the Checks panel's conditional content and variable
// warnings (#1960): the condition as written first, then what is wrong.
import type { WarningPayload } from '../../warnings/types.js';
import type { SandboxLabels } from '../../types/index.js';

type ConditionPayload = Extract<WarningPayload, { kind: 'condition' }>;

/** How much of a condition the detail quotes. */
const QUOTED = 60;

/** Whether the warning is about a variable rather than a condition. */
export function isVariableWarning(payload: ConditionPayload): boolean {
  return payload.problem === 'variableUndefined' || payload.problem === 'variableNoValue';
}

export function conditionDetail(payload: ConditionPayload, labels: SandboxLabels): string {
  const text = {
    unknownAxis: labels.warningsConditionUnknownAxisDetail,
    unknownValue: labels.warningsConditionUnknownValueDetail,
    unknownVariant: labels.warningsConditionUnknownVariantDetail,
    variableUndefined: labels.warningsConditionVariableUndefinedDetail,
    variableNoValue: labels.warningsConditionVariableNoValueDetail,
    strayOtherwise: labels.warningsConditionStrayOtherwiseDetail,
    neverShown: labels.warningsConditionNeverShownDetail,
    refToExcluded: labels.warningsConditionRefToExcludedDetail,
  }[payload.problem]
    .replaceAll('__axis__', payload.axis ?? '')
    .replaceAll('__value__', payload.value ?? '')
    .replaceAll('__name__', payload.name ?? '');
  const cond = payload.text ?? '';
  if (cond === '') return text;
  return `${cond.length > QUOTED ? `${cond.slice(0, QUOTED - 1)}…` : cond} — ${text}`;
}

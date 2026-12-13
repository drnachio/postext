// Conditional content and variables (#1960).
export { applyConditions, type ConditionContext, type ConditionIssue, type ConditionResult, type ConditionTerm, type ConditionalRange, type VariableUse } from './apply.js';
export { parseCondition, evaluateCondition, conditionAxes, OUTPUT_VALUES, type ConditionExpr, type ConditionScope, type ConditionProblem } from './expression.js';
export { conditionWarnings, conditionWarningText, type ConditionWarning, type ConditionWarningProblem } from './warnings.js';
export { fillConfigVariables, configVariableUses, varPlaceholderName } from './configVariables.js';
export { collectConditionConfigWarnings } from './configWarnings.js';
export { reviewLegend, reviewAxisColor, reviewStyleId, reviewStyles, REVIEW_STYLE_PREFIX, type ReviewLegendEntry } from './review.js';

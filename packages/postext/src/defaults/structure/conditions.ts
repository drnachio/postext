// Conditions and variables (#1960): the active values of a build.

import type { ConditionAxisConfig, ConditionsConfig, ConditionValues, ResolvedConditionsConfig, VariablesConfig } from '../../types/structure/conditions.js';

/** The output a build is for when nothing sets it. */
export const DEFAULT_CONDITION_OUTPUT = 'pdf';

/** Whether a config has anything for conditions to read: a `conditions`
 *  section or variables. */
export function hasConditions(conditions: ConditionsConfig | undefined, variables: VariablesConfig | undefined): boolean {
  return conditions !== undefined || (variables !== undefined && Object.keys(variables).length > 0);
}

/**
 * The values of a build: the active variant's (or `active`'s own) values
 * over each axis's default, plus `output` and `locale`. The variables are
 * read for those values.
 */
export function resolveConditionsConfig(
  conditions: ConditionsConfig | undefined,
  variables: VariablesConfig | undefined,
  locale?: string,
): ResolvedConditionsConfig {
  const axes = { ...(conditions?.axes ?? {}) };
  const variants = { ...(conditions?.variants ?? {}) };
  const values: ConditionValues = {};
  for (const [name, axis] of Object.entries(axes)) {
    const first = axis.values?.[0];
    const value = axis.default !== undefined && axis.values?.includes(axis.default) ? axis.default : first;
    if (value !== undefined) values[name] = value;
  }
  let variant: string | undefined;
  let unknownVariant: string | undefined;
  const active = conditions?.active;
  if (typeof active === 'string' && active.trim() !== '') {
    const named = variants[active];
    if (named) {
      variant = active;
      Object.assign(values, named);
    } else unknownVariant = active;
  } else if (active && typeof active === 'object') Object.assign(values, active);
  values.output = conditions?.output ?? values.output ?? DEFAULT_CONDITION_OUTPUT;
  if (locale && values.locale === undefined) values.locale = locale;
  const resolvedVariables: Record<string, string> = {};
  const variablesWithoutValue: string[] = [];
  for (const [name, value] of Object.entries(variables ?? {})) {
    if (typeof value === 'string') resolvedVariables[name] = value;
    else if (value && typeof value === 'object') {
      const axisValue = values[value.$by];
      const picked = axisValue !== undefined ? value[axisValue] : undefined;
      if (typeof picked === 'string') resolvedVariables[name] = picked;
      else if (typeof value.$default === 'string') resolvedVariables[name] = value.$default;
      else variablesWithoutValue.push(name);
    }
  }
  const review = conditions?.review === true;
  // `'plain'` (#1985): every version's text, unmarked, for a writer that
  // marks it itself (the IDML export's conditional text).
  const plain = conditions?.review === 'plain';
  const byAxis: Record<string, string> = {};
  for (const [name, value] of Object.entries(variables ?? {})) if (value && typeof value === 'object' && typeof value.$by === 'string') byAxis[name] = value.$by;
  const key = JSON.stringify([values, resolvedVariables, Object.keys(axes).map((a) => [a, axes[a]!.values]), ...(review ? [reviewKey(axes)] : []), ...(plain ? ['review:plain'] : [])]);
  return {
    axes,
    variants,
    values,
    ...(variant ? { variant } : {}),
    variables: resolvedVariables,
    variablesWithoutValue,
    ...(unknownVariant ? { unknownVariant } : {}),
    ...(review ? { review: true } : plain ? { review: 'plain' as const } : {}),
    ...(Object.keys(byAxis).length > 0 ? { variablesByAxis: byAxis } : {}),
    key,
  };
}

/** The config as stored: `conditions` and `variables` hold no defaults to
 *  strip, so they are kept as written, and dropped when empty. */
export function stripConditionsDefaults(conditions: ConditionsConfig | undefined): ConditionsConfig | undefined {
  if (!conditions) return undefined;
  const out: ConditionsConfig = {};
  if (conditions.axes && Object.keys(conditions.axes).length > 0) out.axes = conditions.axes;
  if (conditions.variants && Object.keys(conditions.variants).length > 0) out.variants = conditions.variants;
  if (conditions.active !== undefined && conditions.active !== '') out.active = conditions.active;
  if (conditions.output !== undefined) out.output = conditions.output;
  if (conditions.review === true || conditions.review === 'plain') out.review = conditions.review;
  return Object.keys(out).length > 0 ? out : undefined;
}

/** What a review's marks read of the axes (#1983): their labels and
 *  colours, which the rewritten text names. */
function reviewKey(axes: Record<string, ConditionAxisConfig>): string {
  return 'review:' + JSON.stringify(Object.entries(axes).map(([name, a]) => [name, a.label ?? '', a.color ?? '', a.labels ?? {}]));
}

/** The `audience` of the active version, when the book declares the axis:
 *  `exercises.edition` follows it when unset (`teacher` writes answers). */
export function audienceOf(config: { conditions?: ConditionsConfig; variables?: VariablesConfig; locale?: string } | undefined): string | undefined {
  if (!config?.conditions?.axes?.audience) return undefined;
  return resolveConditionsConfig(config.conditions, undefined, config.locale).values.audience;
}

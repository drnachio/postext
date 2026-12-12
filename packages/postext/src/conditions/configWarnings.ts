// Config checks of conditions and variables (#1960), as `unknownConfigValue`
// warnings: what the config names that it does not declare.

import type { PostextConfig } from '../types.js';
import type { ConfigWarning } from '../vdt.js';
import { resolveConditionsConfig } from '../defaults/structure/conditions.js';
import { configVariableUses } from './configVariables.js';
import { OUTPUT_VALUES } from './expression.js';

const warn = (path: string, value: string): ConfigWarning => ({ kind: 'unknownConfigValue', path, value, used: '' });

/**
 * - an axis default that is none of its values;
 * - a variant, or `conditions.active`, that names an axis or a value no
 *   axis declares, and an `active` naming no variant;
 * - a `$by` variable naming no axis, or with no value (and no `$default`)
 *   for the active version;
 * - a `{var.name}` of the configuration naming no variable;
 * - a `conditions.output` that is no output.
 */
export function collectConditionConfigWarnings(config: PostextConfig): ConfigWarning[] {
  const { conditions, variables } = config;
  if (!conditions && !variables && configVariableUses(config).size === 0) return [];
  const out: ConfigWarning[] = [];
  const axes = conditions?.axes ?? {};
  for (const [name, axis] of Object.entries(axes)) {
    if (!Array.isArray(axis?.values) || axis.values.length === 0) out.push(warn(`conditions.axes.${name}.values`, ''));
    else if (axis.default !== undefined && !axis.values.includes(axis.default)) out.push(warn(`conditions.axes.${name}.default`, axis.default));
  }
  const checkValues = (path: string, values: Record<string, string>): void => {
    for (const [axis, value] of Object.entries(values)) {
      if (axis === 'output' || axis === 'locale') continue;
      if (!axes[axis]) out.push(warn(`${path}.${axis}`, axis));
      else if (!axes[axis]!.values.includes(value)) out.push(warn(`${path}.${axis}`, value));
    }
  };
  for (const [name, values] of Object.entries(conditions?.variants ?? {})) checkValues(`conditions.variants.${name}`, values);
  const active = conditions?.active;
  if (typeof active === 'object' && active) checkValues('conditions.active', active);
  if (conditions?.output !== undefined && !(OUTPUT_VALUES as readonly string[]).includes(conditions.output)) out.push(warn('conditions.output', String(conditions.output)));
  const resolved = resolveConditionsConfig(conditions, variables, config.locale);
  if (resolved.unknownVariant) out.push(warn('conditions.active', resolved.unknownVariant));
  for (const [name, value] of Object.entries(variables ?? {})) {
    if (value && typeof value === 'object' && !axes[value.$by] && value.$by !== 'output' && value.$by !== 'locale') out.push(warn(`variables.${name}.$by`, String(value.$by)));
  }
  for (const name of resolved.variablesWithoutValue) out.push(warn(`variables.${name}`, resolved.values[(variables![name] as { $by: string }).$by] ?? ''));
  for (const name of configVariableUses(config)) if (!(name in (variables ?? {}))) out.push(warn('variables', name));
  return out;
}

// The version of a book a run builds (#1960): --variant, --when, --var, and
// the `output` axis each command sets.

import type { ConditionOutput, PostextConfig } from 'postext';
import { UsageError } from './args';

/** The outputs the commands write, for the `output` axis. */
const COMMAND_OUTPUT: Record<string, ConditionOutput> = { pdf: 'pdf', epub: 'epub', html: 'html', image: 'pdf', images: 'pdf', cover: 'pdf' };

function pairs(list: readonly string[], option: string): Array<[string, string]> {
  return list.map((spec) => {
    const at = spec.indexOf('=');
    if (at <= 0) throw new UsageError(`--${option} takes NAME=VALUE, not "${spec}"`);
    return [spec.slice(0, at).trim(), spec.slice(at + 1)];
  });
}

/**
 * The config with the version the options ask for: `--variant NAME` makes
 * a declared variant the active one, each `--when AXIS=VALUE` sets an axis
 * over it (`--when output=html` too), each `--var NAME=VALUE` a variable.
 */
export function applyConditionOptions(config: PostextConfig, variant: string | undefined, when: readonly string[], vars: readonly string[]): PostextConfig {
  if (variant === undefined && when.length === 0 && vars.length === 0) return config;
  const conditions = { ...(config.conditions ?? {}) };
  if (variant !== undefined) {
    if (!conditions.variants?.[variant]) {
      const known = Object.keys(conditions.variants ?? {});
      throw new UsageError(`--variant: the book declares no variant "${variant}"${known.length > 0 ? ` (it has ${known.join(', ')})` : ''}`);
    }
    conditions.active = variant;
  }
  if (when.length > 0) {
    const base = typeof conditions.active === 'string' ? { ...(conditions.variants?.[conditions.active] ?? {}) } : { ...(conditions.active ?? {}) };
    for (const [axis, value] of pairs(when, 'when')) {
      if (axis === 'output') conditions.output = value as ConditionOutput;
      else base[axis] = value;
    }
    conditions.active = base;
  }
  const variables = { ...(config.variables ?? {}) };
  for (const [name, value] of pairs(vars, 'var')) variables[name] = value;
  return { ...config, conditions, ...(vars.length > 0 ? { variables } : {}) };
}

/** The config of a book with versions as a command writes it: the `output`
 *  axis at the command's output unless the options set it, and with
 *  `review` (`--review-conditions`, #1983) every version's text kept,
 *  marked. */
export function withCommandOutput(config: PostextConfig, command: string, review = false): PostextConfig {
  const output = COMMAND_OUTPUT[command];
  const reviewed = review && config.conditions ? { ...config, conditions: { ...config.conditions, review: true } } : config;
  if (!output || !reviewed.conditions || reviewed.conditions.output !== undefined) return reviewed;
  return { ...reviewed, conditions: { ...reviewed.conditions, output } };
}

/** The config an IDML package is laid out with (`idmlLayoutConfig` of
 *  postext-idml, #1985): with `all`, a book that declares axes keeps every
 *  version's text, unmarked, for the package to mark as InDesign
 *  conditional text. */
export function withIdmlConditions(config: PostextConfig, mode: 'all' | 'active'): PostextConfig {
  const c = config.conditions;
  if (mode !== 'all' || !c?.axes || Object.keys(c.axes).length === 0 || c.review === true) return config;
  return { ...config, conditions: { ...c, review: 'plain' } };
}

const WORD_VARIANTS = new Set(['semantic', 'formatted', 'facsimile']);

/** `--variant` as a version of the book: not when it is one of `postext
 *  docx`'s Word variants that the book does not also declare. */
export function bookVariant(variant: string | undefined, config: PostextConfig): string | undefined {
  if (variant === undefined || !WORD_VARIANTS.has(variant)) return variant;
  return config.conditions?.variants?.[variant] ? variant : undefined;
}

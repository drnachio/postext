// `{var.name}` in the configuration (#1960): the book's variables printed
// by running heads, heading and part designs, box designs, labels and any
// other text the configuration writes. They are filled in before the
// configuration is resolved, so every template reads the value.

import type { PostextConfig } from '../types.js';
import { resolveConditionsConfig } from '../defaults/structure/conditions.js';

const VAR_PLACEHOLDER_RE = /(?<!\{)\{var\.([A-Za-z0-9_-]+)\}(?!\})/g;

/** The `{var.<name>}` placeholder's name, or undefined. */
export function varPlaceholderName(placeholder: string): string | undefined {
  return placeholder.startsWith('var.') && placeholder.length > 4 ? placeholder.slice(4) : undefined;
}

/** Every variable name a `{var.…}` of the configuration names. */
export function configVariableUses(config: PostextConfig | undefined): Set<string> {
  const out = new Set<string>();
  if (!config) return out;
  const { variables: _v, conditions: _c, ...rest } = config;
  void _v;
  void _c;
  const text = JSON.stringify(rest);
  for (const m of text.matchAll(VAR_PLACEHOLDER_RE)) out.add(m[1]!);
  return out;
}

function fill(value: unknown, variables: Record<string, string>): unknown {
  if (typeof value === 'string') {
    return value.includes('{var.') ? value.replace(VAR_PLACEHOLDER_RE, (whole, name: string) => variables[name] ?? whole) : value;
  }
  if (Array.isArray(value)) {
    let changed = false;
    const out = value.map((v) => {
      const f = fill(v, variables);
      if (f !== v) changed = true;
      return f;
    });
    return changed ? out : value;
  }
  if (value && typeof value === 'object') {
    let changed = false;
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value)) {
      const f = fill(v, variables);
      if (f !== v) changed = true;
      out[k] = f;
    }
    return changed ? out : value;
  }
  return value;
}

/**
 * The configuration with each `{var.<name>}` of its texts replaced by the
 * variable's value in the active version. A name with no value is left as
 * written (and reported by the content warnings). The configuration itself
 * is returned when it writes none.
 */
export function fillConfigVariables(config: PostextConfig | undefined): PostextConfig | undefined {
  if (!config?.variables || Object.keys(config.variables).length === 0) return config;
  const { variables, conditions, ...rest } = config;
  if (!JSON.stringify(rest).includes('{var.')) return config;
  const values = resolveConditionsConfig(conditions, variables, config.locale).variables;
  const filled = fill(rest, values) as typeof rest;
  return filled === rest ? config : { ...filled, variables, ...(conditions ? { conditions } : {}) };
}

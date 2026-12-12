// The output a preview builds a book for (#1960): the `output` axis of the
// book's conditions. The Canvas, the Folio and the paginator lay the print
// book out as `canvas` (where `pdf` and `print` content holds too), the PDF
// as `pdf`, the EPUB as `epub`; the HTML viewer sets `html` itself
// (`applyHtmlViewerOverrides`). A book without conditions, or one whose
// configuration names an output already, is returned as it is.

import type { ConditionOutput, PostextConfig } from 'postext';

const derived = new WeakMap<PostextConfig, Map<ConditionOutput, PostextConfig>>();

/** `config` built for `output`. One derived object per (config, output),
 *  so the fingerprints keyed on the object (layout records, the worker's
 *  document cache) hit instead of hashing the configuration again. */
export function withConditionsOutput(config: PostextConfig, output: ConditionOutput): PostextConfig {
  const conditions = config.conditions;
  if (!conditions || conditions.output !== undefined) return config;
  let byOutput = derived.get(config);
  if (!byOutput) {
    byOutput = new Map();
    derived.set(config, byOutput);
  }
  const hit = byOutput.get(output);
  if (hit) return hit;
  const next: PostextConfig = { ...config, conditions: { ...conditions, output } };
  byOutput.set(output, next);
  return next;
}

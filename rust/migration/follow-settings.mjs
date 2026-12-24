// Which settings follow another one. Each setting of the default document is
// changed alone and the script prints what else changes in the resolved
// settings of 1.x: deno run --no-check --sloppy-imports migration/follow-settings.mjs > 1x.jsonl
// The same requests go to the native example settings_probe.
import { resolveAllConfig } from '../../packages/postext/src/pipeline/config.ts';
const base = resolveAllConfig({});
const isColor = (v) => v && typeof v === 'object' && typeof v.hex === 'string';
const isLength = (v) => v && typeof v === 'object' && 'value' in v && 'unit' in v;
export const flat = (v, at = '', out = {}) => {
  if (isColor(v)) out[at] = v.hex.toLowerCase();
  else if (isLength(v)) out[at] = `${v.value}${v.unit}`;
  else if (Array.isArray(v)) v.forEach((x, i) => flat(x, `${at}[${i}]`, out));
  else if (v && typeof v === 'object') for (const k of Object.keys(v)) flat(v[k], at ? `${at}.${k}` : k, out);
  else if (v !== undefined) out[at] = v;
  return out;
};
const changed = (v, key) => {
  if (isColor(v)) return { hex: '#123456', model: 'hex' };
  if (isLength(v)) return { value: v.value + 1, unit: v.unit };
  if (typeof v === 'boolean') return !v;
  if (typeof v === 'number') return key === 'fontWeight' || key.endsWith('FontWeight') ? (v === 700 ? 600 : 500) : v > 0 && v < 1 ? v / 2 : v + 1;
  if (key === 'fontFamily' || key.endsWith('FontFamily')) return 'Lora';
  if (key === 'textAlign' || key === 'align') return v === 'center' ? 'right' : 'center';
  return undefined;
};
const requests = [];
const walk = (v, key, wrap) => {
  const own = v === null || typeof v !== 'object' || isColor(v) || isLength(v);
  if (own) {
    const value = changed(v, key);
    if (value !== undefined) requests.push(wrap(value));
  } else if (Array.isArray(v)) {
    v.forEach((x) => {
      if (!x || typeof x !== 'object') return;
      const name = 'id' in x ? 'id' : 'level' in x ? 'level' : undefined;
      if (name) for (const k of Object.keys(x)) if (k !== name) walk(x[k], k, (y) => wrap([{ [name]: x[name], [k]: y }]));
    });
  } else for (const k of Object.keys(v)) walk(v[k], k, (y) => wrap({ [k]: y }));
};
walk(base, '', (x) => x);
const start = flat(base);
for (const config of requests) {
  let now;
  try {
    now = flat(resolveAllConfig(structuredClone(config)));
  } catch {
    continue; // An element of a design that needs more than one setting.
  }
  const diff = {};
  for (const k of new Set([...Object.keys(start), ...Object.keys(now)])) if (start[k] !== now[k]) diff[k] = now[k] ?? null;
  console.log(`${JSON.stringify({ config, diff })}\n`.trimEnd());
}

import type { ConfigWarning } from '../../vdt.js';
import { PAGE_SIZE_PRESETS } from '../../defaults/page.js';
import { closestKey } from '../../util/closestKey.js';

const PAGE_OVERRIDE_KEYS = { sizePreset: true, width: true, height: true, margins: true } as const;
const PAGE_MARGINS_KEYS = { top: true, bottom: true, left: true, right: true, mirror: true } as const;
const PAGE_PRESET_CHOICES: readonly string[] = ['custom', ...Object.keys(PAGE_SIZE_PRESETS)];

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

function checkUnknown(node: unknown, allowed: Record<string, true>, path: string, push: (w: ConfigWarning) => void): void {
  if (!isRecord(node)) return;
  const known = Object.keys(allowed);
  for (const key of Object.keys(node)) {
    if (allowed[key]) continue;
    const suggestion = closestKey(key, known);
    push({ kind: 'unknownConfigKey', path: `${path}/${key}`, value: key, used: '', ...(suggestion ? { suggestion } : {}) });
  }
}

/** Validate a per-template `page` override (`sizePreset`, `width`, `height`, `margins`, #2307). */
export function checkTemplatePageOverride(page: unknown, path: string, push: (w: ConfigWarning) => void): void {
  if (page === undefined) return;
  if (!isRecord(page)) {
    push({ kind: 'unknownConfigValue', path, value: String(page), used: '' });
    return;
  }
  checkUnknown(page, PAGE_OVERRIDE_KEYS, path, push);
  if (page.sizePreset !== undefined && (typeof page.sizePreset !== 'string' || !PAGE_PRESET_CHOICES.includes(page.sizePreset))) {
    const suggestion = typeof page.sizePreset === 'string' ? closestKey(page.sizePreset, PAGE_PRESET_CHOICES) : undefined;
    push({ kind: 'unknownConfigValue', path: `${path}/sizePreset`, value: String(page.sizePreset), used: 'custom', ...(suggestion ? { suggestion } : {}) });
  }
  for (const axis of ['width', 'height'] as const) {
    const v = page[axis];
    if (v === undefined) continue;
    const ok = isRecord(v) && typeof v.value === 'number' && Number.isFinite(v.value) && v.value > 0 && typeof v.unit === 'string';
    if (!ok) push({ kind: 'unknownConfigValue', path: `${path}/${axis}`, value: JSON.stringify(v) ?? String(v), used: '' });
  }
  if (page.margins !== undefined) {
    if (!isRecord(page.margins)) {
      push({ kind: 'unknownConfigValue', path: `${path}/margins`, value: String(page.margins), used: '' });
    } else {
      checkUnknown(page.margins, PAGE_MARGINS_KEYS, `${path}/margins`, push);
    }
  }
}

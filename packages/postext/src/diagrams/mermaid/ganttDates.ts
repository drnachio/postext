// Dates of a Mermaid Gantt chart (#1969): `dateFormat` read as moment.js
// writes it, durations (`3d`, `12h`, `2w`), the days `excludes` leaves out.
// Every date is a UTC instant in ms, so a chart draws the same anywhere.

const DAY = 86_400_000;

/** Moment tokens `dateFormat` may hold, the longest first. */
const TOKENS: Array<[string, string, (d: DateParts, v: string) => void]> = [
  ['YYYY', '(\\d{4})', (d, v) => { d.y = Number(v); }],
  ['YY', '(\\d{2})', (d, v) => { d.y = 2000 + Number(v); }],
  ['MM', '(\\d{2})', (d, v) => { d.mo = Number(v) - 1; }],
  ['M', '(\\d{1,2})', (d, v) => { d.mo = Number(v) - 1; }],
  ['DD', '(\\d{2})', (d, v) => { d.d = Number(v); }],
  ['D', '(\\d{1,2})', (d, v) => { d.d = Number(v); }],
  ['HH', '(\\d{2})', (d, v) => { d.h = Number(v); }],
  ['H', '(\\d{1,2})', (d, v) => { d.h = Number(v); }],
  ['hh', '(\\d{2})', (d, v) => { d.h = Number(v) % 12; }],
  ['h', '(\\d{1,2})', (d, v) => { d.h = Number(v) % 12; }],
  ['mm', '(\\d{2})', (d, v) => { d.mi = Number(v); }],
  ['m', '(\\d{1,2})', (d, v) => { d.mi = Number(v); }],
  ['ss', '(\\d{2})', (d, v) => { d.s = Number(v); }],
  ['s', '(\\d{1,2})', (d, v) => { d.s = Number(v); }],
  ['SSS', '(\\d{3})', (d, v) => { d.ms = Number(v); }],
  ['A', '([AaPp][Mm])', (d, v) => { d.pm = /p/i.test(v); }],
  ['a', '([AaPp][Mm])', (d, v) => { d.pm = /p/i.test(v); }],
  ['X', '(\\d+)', (d, v) => { d.epoch = Number(v) * 1000; }],
  ['x', '(\\d+)', (d, v) => { d.epoch = Number(v); }],
];

interface DateParts {
  y?: number; mo?: number; d?: number; h?: number; mi?: number; s?: number; ms?: number; pm?: boolean; epoch?: number;
}

/** A reader for dates written in `format`; it answers ms or undefined. */
export function dateReader(format: string): (text: string) => number | undefined {
  let re = '';
  const sets: Array<(d: DateParts, v: string) => void> = [];
  for (let i = 0; i < format.length;) {
    const tok = TOKENS.find(([t]) => format.startsWith(t, i));
    if (tok) {
      re += tok[1];
      sets.push(tok[2]);
      i += tok[0].length;
      continue;
    }
    re += format[i]!.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    i++;
  }
  const rx = new RegExp(`^${re}$`);
  return (text: string) => {
    const t = text.trim();
    const m = rx.exec(t);
    if (m) {
      const d: DateParts = {};
      sets.forEach((set, k) => set(d, m[k + 1]!));
      if (d.epoch !== undefined) return d.epoch;
      const h = (d.h ?? 0) + (d.pm ? 12 : 0);
      return Date.UTC(d.y ?? 1970, d.mo ?? 0, d.d ?? 1, h, d.mi ?? 0, d.s ?? 0, d.ms ?? 0);
    }
    // ISO dates read whatever the format says, as Mermaid's fallback does.
    if (/^\d{4}-\d{2}-\d{2}(?:[T ][\d:.]+)?Z?$/.test(t)) {
      const v = Date.parse(/[T ]/.test(t) && !t.endsWith('Z') ? `${t.replace(' ', 'T')}Z` : t);
      return Number.isFinite(v) ? v : undefined;
    }
    return undefined;
  };
}

/** Whether `format` holds a time of day. */
export const formatHasTime = (format: string): boolean => /[Hhms]/.test(format.replace(/MM?/g, ''));

const UNIT_MS: Record<string, number> = { ms: 1, s: 1000, m: 60_000, h: 3_600_000, d: DAY, w: 7 * DAY };

/** A duration (`3d`, `1.5h`, `2w`, `1M`, `1y`): its length in ms from
 *  `start`, and whether it counts days (so excluded days stretch it). */
export function readDuration(text: string, start: number): { end: number; days: number | undefined } | undefined {
  const m = /^(\d+(?:\.\d+)?)\s*(ms|s|m|h|d|w|M|y)$/.exec(text.trim());
  if (!m) return undefined;
  const n = Number(m[1]);
  const unit = m[2]!;
  if (unit === 'M' || unit === 'y') {
    const d = new Date(start);
    const months = unit === 'M' ? n : n * 12;
    return { end: Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + months, d.getUTCDate(), d.getUTCHours(), d.getUTCMinutes()), days: undefined };
  }
  const end = start + n * UNIT_MS[unit]!;
  return { end, days: unit === 'd' || unit === 'w' ? n * (unit === 'w' ? 7 : 1) : undefined };
}

const WEEKDAYS: Record<string, number> = { sunday: 0, monday: 1, tuesday: 2, wednesday: 3, thursday: 4, friday: 5, saturday: 6 };

/** Read `excludes weekends, 2024-01-15, sunday`: weekdays and dates. */
export function readExcludes(list: string, read: (t: string) => number | undefined, weekend: 'saturday' | 'friday', into: { weekdays: number[]; dates: number[] }): string[] {
  const bad: string[] = [];
  for (const raw of list.split(/[,\s]+/)) {
    const item = raw.trim().toLowerCase();
    if (!item) continue;
    if (item === 'weekends') {
      const pair = weekend === 'friday' ? [5, 6] : [6, 0];
      for (const d of pair) if (!into.weekdays.includes(d)) into.weekdays.push(d);
      continue;
    }
    if (WEEKDAYS[item] !== undefined) {
      if (!into.weekdays.includes(WEEKDAYS[item]!)) into.weekdays.push(WEEKDAYS[item]!);
      continue;
    }
    const v = read(raw.trim());
    if (v !== undefined) into.dates.push(Math.floor(v / DAY) * DAY);
    else bad.push(raw.trim());
  }
  return bad;
}

/** Whether the day holding `t` is left out. */
export function isExcluded(t: number, ex: { weekdays: number[]; dates: number[] }): boolean {
  const day = Math.floor(t / DAY) * DAY;
  return ex.weekdays.includes(new Date(day).getUTCDay()) || ex.dates.includes(day);
}

/** `days` working days from `start`: each excluded day met on the way adds
 *  one, as Mermaid stretches a task over a weekend. */
export function addWorkingDays(start: number, days: number, ex: { weekdays: number[]; dates: number[] }): number {
  if (ex.weekdays.length === 0 && ex.dates.length === 0) return start + days * DAY;
  if (ex.weekdays.length >= 7) return start + days * DAY;
  let t = start;
  let left = days;
  let guard = 0;
  while (left > 1e-9 && guard++ < 20_000) {
    const step = Math.min(1, left);
    if (!isExcluded(t, ex)) left -= step;
    t += step * DAY;
  }
  return t;
}

export { DAY };

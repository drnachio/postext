// The dated axis of a Gantt chart (#1969): round tick steps (hours to
// years) chosen to fit the labels, and the labels in the book's language
// through Intl, or as an `axisFormat` (strftime) writes them, its month
// and day names in the book's language too. Every date is UTC.

const H = 3_600_000;
const D = 24 * H;

export interface TickStep {
  unit: 'hour' | 'day' | 'week' | 'month' | 'year';
  n: number;
}

/** Steps tried, the finest first. */
const STEPS: TickStep[] = [
  { unit: 'hour', n: 1 }, { unit: 'hour', n: 3 }, { unit: 'hour', n: 6 }, { unit: 'hour', n: 12 },
  { unit: 'day', n: 1 }, { unit: 'day', n: 2 }, { unit: 'week', n: 1 }, { unit: 'week', n: 2 },
  { unit: 'month', n: 1 }, { unit: 'month', n: 3 }, { unit: 'month', n: 6 }, { unit: 'year', n: 1 },
  { unit: 'year', n: 2 }, { unit: 'year', n: 5 }, { unit: 'year', n: 10 },
];

/** `tickInterval` as Mermaid writes it: `1day`, `2week`, `1month`. */
export function readTickInterval(s: string | undefined): TickStep | undefined {
  const m = /^(\d+)\s*(minute|hour|day|week|month|year)s?$/i.exec(s?.trim() ?? '');
  if (!m) return undefined;
  const unit = m[2]!.toLowerCase();
  if (unit === 'minute') return { unit: 'hour', n: 1 };
  return { unit: unit as TickStep['unit'], n: Math.max(1, Number(m[1])) };
}

/** The ticks of `step` from `lo` to `hi`. */
export function ticksOf(lo: number, hi: number, step: TickStep): number[] {
  const out: number[] = [];
  const d0 = new Date(lo);
  if (step.unit === 'month' || step.unit === 'year') {
    const months = step.unit === 'month' ? step.n : step.n * 12;
    let y = d0.getUTCFullYear();
    let m = d0.getUTCMonth();
    if (step.unit === 'year') { m = 0; y -= y % step.n; } else m -= m % step.n;
    for (let t = Date.UTC(y, m, 1); t <= hi && out.length < 400; ) {
      if (t >= lo) out.push(t);
      m += months;
      t = Date.UTC(y, m, 1);
    }
    return out;
  }
  const size = step.unit === 'hour' ? step.n * H : step.unit === 'day' ? step.n * D : step.n * 7 * D;
  let start = Math.ceil(lo / size) * size;
  if (step.unit === 'week') {
    // Weeks start on Monday.
    const day = Math.ceil(lo / D) * D;
    const back = (new Date(day).getUTCDay() + 6) % 7;
    start = back === 0 ? day : day + (7 - back) * D;
  }
  for (let t = start; t <= hi && out.length < 400; t += size) out.push(t);
  return out;
}

/** A step's length, roughly, in ms. */
export const stepMs = (s: TickStep): number => s.n * ({ hour: H, day: D, week: 7 * D, month: 30 * D, year: 365 * D })[s.unit];

function intl(lang: string | undefined, o: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  try {
    return new Intl.DateTimeFormat(lang || 'en', { timeZone: 'UTC', ...o });
  } catch {
    return new Intl.DateTimeFormat('en', { timeZone: 'UTC', ...o });
  }
}

const pad = (n: number, w = 2) => String(n).padStart(w, '0');

/** A date as an `axisFormat` (d3's strftime) writes it, names in `lang`. */
export function strftime(t: number, format: string, lang: string | undefined): string {
  const d = new Date(t);
  return format.replace(/%([-_0]?)([a-zA-Z%])/g, (_m, flag: string, c: string) => {
    const unpadded = flag === '-';
    const two = (n: number) => (unpadded ? String(n) : pad(n));
    switch (c) {
      case 'Y': return String(d.getUTCFullYear());
      case 'y': return pad(d.getUTCFullYear() % 100);
      case 'm': return two(d.getUTCMonth() + 1);
      case 'd': return two(d.getUTCDate());
      case 'e': return String(d.getUTCDate());
      case 'H': return two(d.getUTCHours());
      case 'I': return two(((d.getUTCHours() + 11) % 12) + 1);
      case 'M': return two(d.getUTCMinutes());
      case 'S': return two(d.getUTCSeconds());
      case 'p': return d.getUTCHours() < 12 ? 'AM' : 'PM';
      case 'b': return intl(lang, { month: 'short' }).format(d);
      case 'B': return intl(lang, { month: 'long' }).format(d);
      case 'a': return intl(lang, { weekday: 'short' }).format(d);
      case 'A': return intl(lang, { weekday: 'long' }).format(d);
      case 'j': return pad(Math.floor((t - Date.UTC(d.getUTCFullYear(), 0, 1)) / D) + 1, 3);
      case 'V':
      case 'W':
      case 'U': return two(isoWeek(d));
      case '%': return '%';
      default: return '';
    }
  });
}

function isoWeek(d: Date): number {
  const t = Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate());
  const day = (new Date(t).getUTCDay() + 6) % 7;
  const thursday = t + (3 - day) * D;
  const y = new Date(thursday).getUTCFullYear();
  return Math.floor((thursday - Date.UTC(y, 0, 1)) / (7 * D)) + 1;
}

/** The label of tick `t` of `step`, in `lang` (no `axisFormat`): hours as
 *  a time, days as day and month, months by name (the year on January and
 *  the first tick), years as years. */
export function tickLabel(t: number, step: TickStep, lang: string | undefined, first: boolean): string {
  const d = new Date(t);
  switch (step.unit) {
    case 'hour':
      return intl(lang, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }).format(d);
    case 'day':
    case 'week':
      return intl(lang, { day: 'numeric', month: 'short' }).format(d);
    case 'month':
      return first || d.getUTCMonth() === 0 ? intl(lang, { month: 'short', year: 'numeric' }).format(d) : intl(lang, { month: 'short' }).format(d);
    default:
      return intl(lang, { year: 'numeric' }).format(d);
  }
}

/** The finest step whose labels fit `width` px, `labelWidth` giving the
 *  width of a step's widest label. */
export function pickStep(lo: number, hi: number, width: number, labelWidth: (s: TickStep) => number, gap: number, hasTime: boolean): TickStep {
  const span = Math.max(hi - lo, H);
  for (const s of STEPS) {
    if (!hasTime && s.unit === 'hour') continue;
    const count = span / stepMs(s);
    if (count > 60) continue;
    if (count * (labelWidth(s) + gap) <= width) return s;
  }
  return STEPS[STEPS.length - 1]!;
}

export { D as DAY_MS };

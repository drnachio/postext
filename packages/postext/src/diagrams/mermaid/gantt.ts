// Mermaid Gantt charts (#1969): `dateFormat`, `axisFormat`, `tickInterval`,
// `excludes`, sections, and tasks with their tags (done, active, crit,
// milestone), ids, starts (`after a b`) and ends (a date, a duration,
// `until x`), read into the Gantt model.
import type { GanttModel, GanttTask } from '../model.js';
import { labelText, type SourceLine } from './common.js';
import { addWorkingDays, dateReader, formatHasTime, readDuration, readExcludes } from './ganttDates.js';

type Skipped = Array<{ line: number; text: string }>;

const TAGS = new Set(['done', 'active', 'crit', 'milestone']);

interface RawTask {
  task: GanttTask;
  line: number;
  text: string;
  startSpec?: string;
  endSpec: string;
  /** The task before it, whose end starts it when no start is written. */
  prev?: RawTask;
  resolved: boolean;
}

/** Statements Mermaid knows that do not change the drawing. */
const QUIET = /^(todayMarker|inclusiveEndDates|topAxis|displayMode|click|weekday|includes)\b/;

export function parseGantt(lines: SourceLine[]): { model: GanttModel; title?: string; skipped: Skipped } {
  const model: GanttModel = { kind: 'gantt', sections: [], tasks: [], excludes: { weekdays: [], dates: [] }, hasTime: false };
  const skipped: Skipped = [];
  let format = 'YYYY-MM-DD';
  let read = dateReader(format);
  let weekend: 'saturday' | 'friday' = 'saturday';
  const excludes: Array<{ text: string; line: number }> = [];
  const raw: RawTask[] = [];
  let section: number | undefined;
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^title\s+(.+)$/.exec(text))) { model.title = labelText(m[1]!); continue; }
    if ((m = /^dateFormat\s+(.+)$/.exec(text))) { format = m[1]!.trim(); read = dateReader(format); continue; }
    if ((m = /^axisFormat\s+(.+)$/.exec(text))) { model.axisFormat = m[1]!.trim(); continue; }
    if ((m = /^tickInterval\s+(.+)$/.exec(text))) { model.tickInterval = m[1]!.trim(); continue; }
    if ((m = /^excludes\s+(.+)$/.exec(text))) { excludes.push({ text: m[1]!, line }); continue; }
    if ((m = /^weekend\s+(friday|saturday)$/i.exec(text))) { weekend = m[1]!.toLowerCase() as 'friday' | 'saturday'; continue; }
    if ((m = /^section\s+(.+)$/.exec(text))) { model.sections.push(labelText(m[1]!)); section = model.sections.length - 1; continue; }
    if (QUIET.test(text)) continue;
    if ((m = /^(.+?)\s*:\s*(.*)$/.exec(text))) {
      const items = m[2]!.split(',').map((s) => s.trim()).filter((s) => s !== '');
      const task: GanttTask = { label: labelText(m[1]!), start: 0, end: 0, milestone: false, done: false, active: false, crit: false, ...(section !== undefined ? { section } : {}) };
      while (items.length && TAGS.has(items[0]!)) task[items.shift() as 'done' | 'active' | 'crit' | 'milestone'] = true;
      const isStart = (s: string) => /^after\s/.test(s) || read(s) !== undefined;
      let startSpec: string | undefined;
      let endSpec: string | undefined;
      if (items.length === 1) endSpec = items[0];
      else if (items.length === 2) {
        if (isStart(items[0]!)) [startSpec, endSpec] = items as [string, string];
        else { task.id = items[0]; endSpec = items[1]; }
      } else if (items.length >= 3) {
        task.id = items[0];
        startSpec = items[1];
        endSpec = items[2];
      }
      if (endSpec === undefined) { skipped.push({ line, text }); continue; }
      raw.push({ task, line, text, ...(startSpec ? { startSpec } : {}), endSpec, ...(raw.length ? { prev: raw[raw.length - 1]! } : {}), resolved: false });
      continue;
    }
    skipped.push({ line, text });
  }
  for (const ex of excludes) {
    const bad = readExcludes(ex.text, read, weekend, model.excludes);
    if (bad.length) skipped.push({ line: ex.line, text: `excludes ${bad.join(', ')}` });
  }
  model.hasTime = formatHasTime(format);
  resolveTasks(raw, read, model, skipped);
  return { model, ...(model.title ? { title: model.title } : {}), skipped };
}

/** Place every task: a start after the tasks it names or the one before
 *  it, an end at a date, after a duration (excluded days added) or at the
 *  start of the task it waits for. Tasks that name later tasks are placed
 *  on a later pass; those that never resolve are reported. */
function resolveTasks(raw: RawTask[], read: (t: string) => number | undefined, model: GanttModel, skipped: Skipped): void {
  const byId = new Map<string, RawTask>();
  for (const r of raw) if (r.task.id) byId.set(r.task.id, r);
  const endOf = (ids: string[]): number | undefined => {
    let best: number | undefined;
    for (const id of ids) {
      const r = byId.get(id);
      if (!r || !r.resolved) return undefined;
      best = best === undefined ? r.task.end : Math.max(best, r.task.end);
    }
    return best;
  };
  const failed = new Set<RawTask>();
  for (let pass = 0; pass < raw.length + 1; pass++) {
    let progress = false;
    for (const r of raw) {
      if (r.resolved || failed.has(r)) continue;
      let start: number | undefined;
      if (r.startSpec) {
        const after = /^after\s+(.+)$/.exec(r.startSpec);
        if (after) {
          const ids = after[1]!.split(/\s+/).filter(Boolean);
          if (ids.some((id) => !byId.has(id))) { failed.add(r); continue; }
          start = endOf(ids);
        } else {
          start = read(r.startSpec);
          if (start === undefined) { failed.add(r); continue; }
        }
      } else if (r.prev) {
        start = r.prev.resolved ? r.prev.task.end : undefined;
        if (start === undefined && failed.has(r.prev)) { failed.add(r); continue; }
      } else {
        failed.add(r);
        continue;
      }
      if (start === undefined) continue;
      let end: number | undefined;
      const until = /^until\s+(.+)$/.exec(r.endSpec);
      if (until) {
        const ids = until[1]!.split(/\s+/).filter(Boolean);
        if (ids.some((id) => !byId.has(id))) { failed.add(r); continue; }
        if (ids.some((id) => !byId.get(id)!.resolved)) continue;
        end = Math.min(...ids.map((id) => byId.get(id)!.task.start));
      } else {
        const date = read(r.endSpec);
        if (date !== undefined) {
          end = date;
        } else {
          const dur = readDuration(r.endSpec, start);
          if (!dur) { failed.add(r); continue; }
          end = dur.days !== undefined ? addWorkingDays(start, dur.days, model.excludes) : dur.end;
        }
      }
      r.task.start = start;
      r.task.end = r.task.milestone ? start : Math.max(start, end);
      r.resolved = true;
      progress = true;
    }
    if (!progress) break;
  }
  for (const r of raw) {
    if (r.resolved) model.tasks.push(r.task);
    else skipped.push({ line: r.line, text: r.text });
  }
}


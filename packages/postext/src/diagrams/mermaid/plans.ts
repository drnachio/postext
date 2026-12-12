// Mermaid timelines and user journeys (#1969): sections, periods with
// their events, and tasks with a score of 1 to 5 and the actors who take
// part, read into their models.
import type { JourneyModel, TimelineModel } from '../model.js';
import { labelText, type SourceLine } from './common.js';

type Skipped = Array<{ line: number; text: string }>;

/** Split `a : b : c` at colons standing between spaces or at the ends. */
const colonParts = (s: string): string[] => s.split(/\s*:\s*/).map((p) => p.trim());

export function parseTimeline(lines: SourceLine[]): { model: TimelineModel; title?: string; skipped: Skipped } {
  const model: TimelineModel = { kind: 'timeline', sections: [], periods: [] };
  const skipped: Skipped = [];
  let section: number | undefined;
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^title\s+(.+)$/.exec(text))) { model.title = labelText(m[1]!); continue; }
    if ((m = /^section\s+(.+)$/.exec(text))) { model.sections.push(labelText(m[1]!)); section = model.sections.length - 1; continue; }
    if (/^direction\s+/.test(text)) continue;
    if (text.startsWith(':')) {
      // A line of more events for the period above.
      const last = model.periods[model.periods.length - 1];
      if (!last) { skipped.push({ line, text }); continue; }
      last.events.push(...colonParts(text.slice(1)).filter(Boolean).map(labelText));
      continue;
    }
    const parts = colonParts(text);
    model.periods.push({ label: labelText(parts[0]!), ...(section !== undefined ? { section } : {}), events: parts.slice(1).filter(Boolean).map(labelText) });
  }
  return { model, ...(model.title ? { title: model.title } : {}), skipped };
}

export function parseJourney(lines: SourceLine[]): { model: JourneyModel; title?: string; skipped: Skipped } {
  const model: JourneyModel = { kind: 'journey', sections: [], actors: [], tasks: [] };
  const skipped: Skipped = [];
  let section: number | undefined;
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^title\s+(.+)$/.exec(text))) { model.title = labelText(m[1]!); continue; }
    if ((m = /^section\s+(.+)$/.exec(text))) { model.sections.push(labelText(m[1]!)); section = model.sections.length - 1; continue; }
    if ((m = /^(.+?)\s*:\s*(\d+(?:\.\d+)?)\s*(?::\s*(.*))?$/.exec(text))) {
      const score = Math.max(1, Math.min(5, Math.round(Number(m[2]))));
      const actors = (m[3] ?? '').split(',').map((a) => a.trim()).filter(Boolean);
      for (const a of actors) if (!model.actors.includes(a)) model.actors.push(a);
      model.tasks.push({ label: labelText(m[1]!), score, actors, ...(section !== undefined ? { section } : {}) });
      continue;
    }
    skipped.push({ line, text });
  }
  return { model, ...(model.title ? { title: model.title } : {}), skipped };
}

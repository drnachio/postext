// Mermaid sequence diagrams (#1958): participants and actors, messages
// with their arrows and activations, notes, the loop / alt / opt / par /
// critical / break / rect fragments, boxes and autonumber.
import type { SequenceEvent, SequenceHead, SequenceModel, SequenceParticipant } from '../model.js';
import { labelText, type SourceLine } from './common.js';

/** Arrows, the longest first: [token, line, head]. */
const ARROWS: Array<[string, 'solid' | 'dotted', SequenceHead]> = [
  ['-->>', 'dotted', 'arrow'],
  ['->>', 'solid', 'arrow'],
  ['--x', 'dotted', 'cross'],
  ['-x', 'solid', 'cross'],
  ['--)', 'dotted', 'async'],
  ['-)', 'solid', 'async'],
  ['-->', 'dotted', 'none'],
  ['->', 'solid', 'none'],
];

const MESSAGE_RE = /^([^\s:+-][^:]*?)\s*(<<-->>|<<->>|-->>|->>|--x|-x|--\)|-\)|-->|->)\s*([+-])?\s*([^:]+?)\s*:\s?(.*)$/;

export function parseSequence(lines: SourceLine[]): { model: SequenceModel; skipped: Array<{ line: number; text: string }> } {
  const model: SequenceModel = { kind: 'sequence', participants: [], events: [], boxes: [], autonumber: false };
  const skipped: Array<{ line: number; text: string }> = [];
  const byId = new Map<string, SequenceParticipant>();
  let box: number | undefined;
  let number = 1;
  const participant = (id: string, label?: string, actor = false): SequenceParticipant => {
    let p = byId.get(id);
    if (!p) {
      p = { id, label: label ?? id, actor, classes: [], ...(box !== undefined ? { box } : {}) };
      byId.set(id, p);
      model.participants.push(p);
    } else if (label !== undefined) {
      p.label = label;
      p.actor = actor || p.actor;
    }
    return p;
  };
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^(participant|actor)\s+(.+?)(?:\s+as\s+(.+))?$/.exec(text))) {
      // `participant A@{ "type": "database" }` reads as A.
      const id = m[2]!.replace(/@\{.*\}$/, '').trim();
      participant(id, m[3] !== undefined ? labelText(m[3]) : undefined, m[1] === 'actor');
      continue;
    }
    if ((m = /^create\s+(participant|actor)\s+(.+?)(?:\s+as\s+(.+))?$/.exec(text))) {
      participant(m[2]!.trim(), m[3] !== undefined ? labelText(m[3]) : undefined, m[1] === 'actor');
      continue;
    }
    if (/^destroy\s+/.test(text)) continue;
    if ((m = /^box\b\s*(.*)$/.exec(text))) {
      const rest = m[1]!.trim();
      const color = /^(rgba?\([^)]*\)|#[0-9a-f]{3,8}|[a-z]+(?=\s|$))/i.exec(rest);
      const label = color && !/^(transparent)$/i.test(color[1]!) && /^(rgb|#|aqua|blue|red|green|yellow|purple|grey|gray|orange|pink|white|black|lightblue|lightgreen|lightyellow)/i.test(color[1]!) ? rest.slice(color[0].length).trim() : rest;
      model.boxes.push({ label: labelText(label), ...(color && label !== rest ? { color: color[1]! } : {}) });
      box = model.boxes.length - 1;
      continue;
    }
    if ((m = /^autonumber\b/.exec(text))) { model.autonumber = !/\boff\b/.test(text); continue; }
    if ((m = /^(activate|deactivate)\s+(.+)$/.exec(text))) {
      const id = m[2]!.trim();
      participant(id);
      model.events.push({ type: m[1] as 'activate' | 'deactivate', id } as SequenceEvent);
      continue;
    }
    if ((m = /^note\s+(left of|right of|over)\s+([^:]+?)\s*:\s?(.*)$/i.exec(text))) {
      const over = m[2]!.split(',').map((s) => s.trim()).filter(Boolean);
      for (const id of over) participant(id);
      const side = m[1]!.toLowerCase().startsWith('left') ? 'left' : m[1]!.toLowerCase().startsWith('right') ? 'right' : 'over';
      model.events.push({ type: 'note', over, side, text: labelText(m[3]!) });
      continue;
    }
    if ((m = /^(loop|alt|opt|par|critical|break|rect)\b\s*(.*)$/.exec(text))) {
      const kind = m[1] as 'loop' | 'alt' | 'opt' | 'par' | 'critical' | 'break' | 'rect';
      if (kind === 'rect') model.events.push({ type: 'open', kind, text: '', color: m[2]!.trim() });
      else model.events.push({ type: 'open', kind, text: labelText(m[2]!) });
      continue;
    }
    if ((m = /^(else|and|option)\b\s*(.*)$/.exec(text))) {
      model.events.push({ type: 'else', kind: m[1] as 'else' | 'and' | 'option', text: labelText(m[2]!) });
      continue;
    }
    if (text === 'end') {
      // `end` closes the open fragment, else the box.
      const open = model.events.reduce((n, e) => n + (e.type === 'open' ? 1 : e.type === 'close' ? -1 : 0), 0);
      if (open > 0) model.events.push({ type: 'close' });
      else box = undefined;
      continue;
    }
    if ((m = MESSAGE_RE.exec(text))) {
      const token = m[2]!;
      const arrow = ARROWS.find(([t]) => t === token.replace(/^<</, '').replace(/>>$/, '>>'))
        ?? ARROWS.find(([t]) => token.endsWith(t))!;
      const from = participant(m[1]!.trim());
      const to = participant(m[4]!.trim());
      const ev: SequenceEvent = {
        type: 'message', from: from.id, to: to.id, text: labelText(m[5] ?? ''), line: arrow[1], head: arrow[2],
        ...(m[3] === '+' ? { activate: true } : {}),
        ...(m[3] === '-' ? { deactivate: true } : {}),
        ...(model.autonumber ? { number: number++ } : {}),
      };
      model.events.push(ev);
      continue;
    }
    if (/^(title|links?|properties|details)\b/.test(text)) continue;
    skipped.push({ line, text });
  }
  return { model, skipped };
}

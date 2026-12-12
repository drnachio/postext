// PlantUML sequence diagrams (#1969): participants of every kind (actors
// drawn as figures, the rest as boxes), messages with their arrows
// (`->`, `-->`, `->>`, `->x`, `-\`, `<-`) and `++` / `--` activations,
// `return`, notes (one line or up to `end note`), the alt / else / loop /
// opt / par / critical / break / group fragments, boxes and autonumber,
// read into the sequence model.
import type { ParsedDiagram, SequenceEvent, SequenceHead, SequenceModel, SequenceParticipant } from '../model.js';
import { labelText, unquote, type SourceLine } from '../mermaid/common.js';

const DECL = /^(participant|actor|boundary|control|entity|database|collections|queue)\s+(.+)$/;
const NAME = String.raw`("[^"]+"|[^\s"<>\-\\/:]+)`;
/** `A -> B : text`, its arrow in parts: left end, body, colour, right end. */
export const PLANT_MESSAGE = new RegExp(String.raw`^${NAME}\s*([<ox\\/]{0,2})(-{1,2}|\.{1,2})(?:\[[^\]]*\])?(-?)([>ox\\/]{0,2})\s*${NAME}\s*(\+\+|--|\*\*|!!)?\s*(?::\s?(.*))?$`);

/** Words PlantUML takes that change nothing Postext draws. */
const QUIET = /^(hide|show|scale|mainframe|newpage|footer|header|legend|endlegend|caption|left to right|top to bottom|destroy|create)\b/;

function participantDecl(rest: string): { id: string; label: string } {
  // `"Long name" as L`, `L as "Long name"`, `L`; trailing `#colour`,
  // `<<stereotype>>` and `order N` dropped.
  const r = rest.replace(/\s+order\s+-?\d+/, '').replace(/\s*<<[^>]*>>/, '').replace(/\s+#\S+$/, '').trim();
  const as = /^("[^"]+"|\S+)\s+as\s+("[^"]+"|\S+)$/.exec(r);
  if (as) {
    const a = unquote(as[1]!);
    const b = unquote(as[2]!);
    return as[1]!.startsWith('"') ? { id: b, label: labelText(a.replace(/\\n/g, '\n')) } : { id: a, label: labelText(b.replace(/\\n/g, '\n')) };
  }
  const id = unquote(r);
  return { id, label: labelText(id.replace(/\\n/g, '\n')) };
}

export function parsePlantSequence(lines: SourceLine[]): ParsedDiagram {
  const model: SequenceModel = { kind: 'sequence', participants: [], events: [], boxes: [], autonumber: false };
  const skipped: Array<{ line: number; text: string }> = [];
  const byId = new Map<string, SequenceParticipant>();
  let title: string | undefined;
  let box: number | undefined;
  let number = 1;
  let open = 0;
  let note: { side: 'left' | 'right' | 'over'; over: string[]; lines: string[] } | undefined;
  const calls: Array<{ from: string; to: string }> = [];
  const participant = (raw: string, label?: string, actor = false): SequenceParticipant => {
    const id = unquote(raw);
    let p = byId.get(id);
    if (!p) {
      p = { id, label: label ?? labelText(id.replace(/\\n/g, '\n')), actor, classes: [], ...(box !== undefined ? { box } : {}) };
      byId.set(id, p);
      model.participants.push(p);
    } else if (label !== undefined) {
      p.label = label;
      p.actor = actor || p.actor;
    }
    return p;
  };
  const noteSide = (s: string): 'left' | 'right' | 'over' => (/^left/i.test(s) ? 'left' : /^right/i.test(s) ? 'right' : 'over');
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if (note) {
      if (/^end\s*[hr]?note$/i.test(text)) {
        model.events.push({ type: 'note', over: note.over, side: note.side, text: labelText(note.lines.join('\n')) });
        note = undefined;
      } else note.lines.push(text);
      continue;
    }
    if ((m = /^title\s+(.+)$/.exec(text))) { title = labelText(m[1]!); continue; }
    if ((m = DECL.exec(text))) {
      const d = participantDecl(m[2]!);
      participant(d.id, d.label, m[1] === 'actor');
      continue;
    }
    if ((m = /^box\b\s*("[^"]*")?\s*(#\S+)?\s*$/.exec(text))) {
      model.boxes.push({ label: m[1] ? labelText(unquote(m[1])) : '', ...(m[2] ? { color: m[2] } : {}) });
      box = model.boxes.length - 1;
      continue;
    }
    if (/^end\s+box$/.test(text)) { box = undefined; continue; }
    if ((m = /^autonumber\b/.exec(text))) { model.autonumber = !/\b(stop|off)\b/.test(text); continue; }
    if ((m = /^(activate|deactivate)\s+(\S+)(?:\s+#\S+)?$/.exec(text))) {
      model.events.push({ type: m[1] as 'activate' | 'deactivate', id: participant(m[2]!).id } as SequenceEvent);
      continue;
    }
    if ((m = /^[hr]?note\s+(left of|right of|over|left|right)\s+([^:]+?)\s*(?::\s?(.*))?$/i.exec(text))) {
      const over = m[2]!.replace(/\s+#\S+$/, '').split(',').map((s) => participant(s.trim()).id);
      if (m[3] !== undefined) model.events.push({ type: 'note', over, side: noteSide(m[1]!), text: labelText(m[3].replace(/\\n/g, '\n')) });
      else note = { side: noteSide(m[1]!), over, lines: [] };
      continue;
    }
    if ((m = /^(alt|loop|opt|par|critical|break|group)\b\s*(.*)$/.exec(text))) {
      model.events.push({ type: 'open', kind: m[1] as 'alt', text: labelText(m[2]!) });
      open++;
      continue;
    }
    if ((m = /^else\b\s*(.*)$/.exec(text))) { model.events.push({ type: 'else', kind: 'else', text: labelText(m[1]!) }); continue; }
    if (/^end$/.test(text)) {
      if (open > 0) { model.events.push({ type: 'close' }); open--; } else skipped.push({ line, text });
      continue;
    }
    if ((m = /^return\b\s*(.*)$/.exec(text))) {
      const call = calls.pop();
      if (!call) { skipped.push({ line, text }); continue; }
      model.events.push({ type: 'message', from: call.to, to: call.from, text: labelText(m[1]!), line: 'dotted', head: 'arrow', deactivate: true, ...(model.autonumber ? { number: number++ } : {}) });
      continue;
    }
    if ((m = PLANT_MESSAGE.exec(text))) {
      const [, a, left, body, , right, b, mark, msg] = m;
      const reversed = /</.test(left!) && !/>/.test(right!);
      const end = reversed ? left! : right!;
      const head: SequenceHead = /x/.test(end) ? 'cross' : /\\|\//.test(end) ? 'async' : />>|<</.test(end) ? 'open' : /[<>]/.test(end) ? 'arrow' : 'none';
      const from = participant(reversed ? b! : a!).id;
      const to = participant(reversed ? a! : b!).id;
      const dotted = body!.length > 1 || m[4] === '-' || body!.startsWith('.');
      const ev: SequenceEvent = {
        type: 'message', from, to, text: labelText((msg ?? '').replace(/\\n/g, '\n')), line: dotted ? 'dotted' : 'solid', head,
        ...(mark === '++' ? { activate: true } : {}),
        ...(mark === '--' ? { deactivate: true } : {}),
        ...(model.autonumber ? { number: number++ } : {}),
      };
      model.events.push(ev);
      if (mark === '++' || !dotted) calls.push({ from, to });
      continue;
    }
    if (QUIET.test(text)) continue;
    // `== section ==`, `...` delays, `|||` spaces, `[->` arrows from the
    // edge and the rest: reported as left out.
    skipped.push({ line, text });
  }
  return { model, ...(title ? { title } : {}), classDefs: {}, skipped };
}

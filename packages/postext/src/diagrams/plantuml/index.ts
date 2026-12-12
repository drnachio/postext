// PlantUML (#1969): `@startuml` … `@enduml` sources read as a sequence
// diagram or a class diagram (the subsets Postext draws), told apart by
// what they declare. Other PlantUML diagrams (activity, use case,
// component, state, mind map, Gantt …) are reported by name.
import type { ParsedDiagram } from '../model.js';
import type { SourceLine } from '../mermaid/common.js';
import { parsePlantSequence, PLANT_MESSAGE } from './sequence.js';
import { parsePlantClass } from './class.js';

export type PlantUmlParse =
  | { ok: true; diagram: ParsedDiagram }
  | { ok: false; error: 'empty' | 'unsupported' | 'unknown'; type?: string; line?: number };

/** `@start…` words of diagrams PlantUML draws and Postext does not. */
const OTHER_STARTS: Record<string, string> = {
  startmindmap: 'mindmap', startgantt: 'gantt', startwbs: 'wbs', startjson: 'json', startyaml: 'yaml', startsalt: 'salt',
  startdot: 'dot', startditaa: 'ditaa', startebnf: 'ebnf', startregex: 'regex', startmath: 'math', startlatex: 'latex',
  startchen: 'chen', startchronology: 'chronology', startboard: 'board', startcreole: 'creole', startfiles: 'files', startnwdiag: 'nwdiag',
};

/** Lines of a PlantUML source: comments (`'`, `/' … '/`) and the
 *  `@start` / `@end` lines out, `skinparam` blocks and lines dropped
 *  (the book's style draws), each kept line with its number. */
export function plantLines(source: string): { lines: SourceLine[]; start?: string; startLine?: number; skinparams: string[] } {
  const raw = source.replace(/\r\n?/g, '\n').split('\n');
  const lines: SourceLine[] = [];
  const skinparams: string[] = [];
  let start: string | undefined;
  let startLine: number | undefined;
  let inComment = false;
  let skin = 0;
  for (let k = 0; k < raw.length; k++) {
    let t = raw[k]!;
    if (inComment) {
      const end = t.indexOf("'/");
      if (end < 0) continue;
      t = t.slice(end + 2);
      inComment = false;
    }
    t = t.replace(/\/'.*?'\//g, '');
    const open = t.indexOf("/'");
    if (open >= 0) { inComment = true; t = t.slice(0, open); }
    t = t.trim();
    if (t === '' || t.startsWith("'")) continue;
    const at = /^@(start\w+|end\w+)\b/.exec(t);
    if (at) {
      if (at[1]!.startsWith('start') && start === undefined) { start = at[1]!; startLine = k + 1; }
      continue;
    }
    if (skin > 0) {
      if (t.includes('{')) skin++;
      if (t.includes('}')) skin--;
      continue;
    }
    const sp = /^skinparam\s+(\w+)/.exec(t);
    if (sp) {
      if (!skinparams.includes(sp[1]!)) skinparams.push(sp[1]!);
      if (t.endsWith('{')) skin = 1;
      continue;
    }
    if (/^!(theme|include|define|pragma|function|procedure|\$)/.test(t)) {
      skinparams.push(t.split(/\s+/)[0]!);
      continue;
    }
    lines.push({ line: k + 1, text: t });
  }
  return { lines, ...(start ? { start, startLine: startLine! } : {}), skinparams };
}

const CLASS_DECL = /^(?:abstract\s+class|abstract|class|interface|enum|annotation|entity|struct|record|exception|metaclass|protocol)\s+["\w]/;
const CLASS_REL = /(<\|--|--\|>|<\|\.\.|\.\.\|>|\*--|--\*|o--|--o|<\|-|-\|>)/;
const SEQ_DECL = /^(participant|actor|boundary|control|entity|database|collections|queue)\s+/;
const OTHER_BODY: Array<[RegExp, string]> = [
  [/^(start|stop|end)$/, 'activity'],
  [/^:[^;]*;$/, 'activity'],
  [/^(if|while|repeat|fork)\s*\(/, 'activity'],
  [/^\(.+\)|^usecase\s|^:[\w\s]+:\s*-/, 'usecase'],
  [/^\[\*\]/, 'state'],
  [/^state\s+/, 'state'],
  [/^(component|node|artifact|cloud|frame|folder|rectangle)\s+/, 'component'],
  [/^\[[^\]]+\]\s*(-|$)/, 'component'],
  [/^object\s+/, 'object'],
  [/^(usecase|actor\/)\s+/, 'usecase'],
];

export function parsePlantUml(source: string): PlantUmlParse {
  const { lines, start, startLine, skinparams } = plantLines(source);
  if (start && OTHER_STARTS[start]) return { ok: false, error: 'unsupported', type: OTHER_STARTS[start], ...(startLine ? { line: startLine } : {}) };
  if (start && start !== 'startuml') return { ok: false, error: 'unknown', type: start.replace(/^start/, ''), ...(startLine ? { line: startLine } : {}) };
  if (lines.length === 0) return { ok: false, error: 'empty' };
  const body = lines.filter((l) => !/^(title|caption|header|footer|legend|hide|show|left to right|top to bottom|scale|note|end)\b/.test(l.text));
  const has = (re: RegExp) => body.some((l) => re.test(l.text));
  const seqDecl = body.some((l) => SEQ_DECL.test(l.text) && !/^entity\s+\S+\s*\{/.test(l.text));
  const seqWords = has(/^(alt|loop|opt|par|critical|break|group|activate|deactivate|autonumber|return)\b/);
  const classLike = has(CLASS_DECL) || has(CLASS_REL);
  if (classLike && !seqDecl && !seqWords) return { ok: true, diagram: withLook(parsePlantClass(lines), skinparams) };
  if (!seqDecl && !seqWords && !body.some((l) => PLANT_MESSAGE.test(l.text))) {
    for (const l of body) {
      const other = OTHER_BODY.find(([re]) => re.test(l.text));
      if (other) return { ok: false, error: 'unsupported', type: other[1], line: l.line };
    }
  }
  return { ok: true, diagram: withLook(parsePlantSequence(lines), skinparams) };
}

function withLook(d: ParsedDiagram, skinparams: string[]): ParsedDiagram {
  if (skinparams.length === 0) return d;
  return { ...d, ignoredStyles: [...(d.ignoredStyles ?? []), ...skinparams.map((s) => (s.startsWith('!') ? s : `skinparam ${s}`))] };
}

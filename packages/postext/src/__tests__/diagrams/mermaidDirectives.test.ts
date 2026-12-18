import { describe, it, expect } from 'vitest';
import { parseMermaid } from '../../diagrams/mermaid/index.js';
import { readPrelude } from '../../diagrams/mermaid/common.js';
import { renderDiagram } from '../../diagrams/render.js';
import { DEFAULT_RESOLVED_DIAGRAMS } from '../../defaults/resources/diagrams.js';
import type { GraphModel } from '../../diagrams/model.js';

// #2426: `%%{init: …}%%` over several lines, as GitHub, Obsidian and
// generated sources write it, is read and taken out before the comments.
const read = (src: string) => {
  const r = parseMermaid(src);
  if (!r.ok) throw new Error(`did not read: ${r.error}`);
  return r.diagram;
};
const book = { dpi: 96, bodyFamily: 'serif', bodySizePx: 14, monoFamily: 'monospace', textHex: '#222222', inkHex: '#2f4b7c' };
const draw = (src: string) =>
  renderDiagram(src, 'mermaid', { diagrams: DEFAULT_RESOLVED_DIAGRAMS, book, width: 480, lang: 'en', measure: (t, f) => t.length * f.size * 0.5 });

const MULTI = `%%{init: {
  'theme': 'base',
  'themeVariables': {
    'primaryColor': '#ffcc00'
  }
}}%%
flowchart LR
  A --> B`;

describe('multi-line Mermaid directives (#2426)', () => {
  it('reads a directive over several lines and keeps the line numbers after it', () => {
    const p = readPrelude(MULTI);
    expect(p.init).toEqual({ theme: 'base', themeVariables: { primaryColor: '#ffcc00' } });
    expect(p.lines).toEqual([{ line: 7, text: 'flowchart LR' }, { line: 8, text: 'A --> B' }]);
  });

  it('draws the diagram, with no syntax error and no failure', () => {
    const r = draw(MULTI);
    expect(r.failed).toBeFalsy();
    expect(r.warnings.filter((w) => w.kind === 'diagramSyntaxError')).toEqual([]);
    const g = read(MULTI).model as GraphModel;
    expect(g.edges.map((e) => `${e.from}-${e.to}`)).toEqual(['A-B']);
  });

  it('reports the theme it does not honour under the book look', () => {
    expect(draw(MULTI).warnings).toContainEqual({ kind: 'diagramStyleIgnored', name: 'theme base' });
  });

  it('reads a single-line directive as before, and two directives in a row', () => {
    const p = readPrelude(`%%{init: {"theme": "forest"}}%%\n%%{init: {'themeVariables': {'lineColor': '#333'}}}%%\nflowchart TB\n  a --> b`);
    expect(p.init).toEqual({ theme: 'forest', themeVariables: { lineColor: '#333' } });
    expect(p.lines.map((l) => l.line)).toEqual([3, 4]);
  });

  it('keeps what follows the closing `}%%` on its line, and drops a trailing comment', () => {
    const p = readPrelude(`%%{init: {\n  "theme": "dark"\n}}%% flowchart TD %% the press\n  x --> y`);
    expect(p.init?.theme).toBe('dark');
    expect(p.lines).toEqual([{ line: 3, text: 'flowchart TD' }, { line: 4, text: 'x --> y' }]);
  });

  it('works for every kind of Mermaid diagram', () => {
    const heads = ['sequenceDiagram\n  A->>B: hi', 'stateDiagram-v2\n  [*] --> S', 'classDiagram\n  class A', 'erDiagram\n  A ||--o{ B : has', 'pie\n  "a" : 1', 'gantt\n  title G\n  section S\n  T :a1, 2024-01-01, 3d', 'gitGraph\n  commit', 'mindmap\n  root', 'timeline\n  2020 : a'];
    for (const head of heads) {
      const src = `%%{init: {\n  'theme': 'neutral'\n}}%%\n${head}`;
      const p = readPrelude(src);
      expect(p.init?.theme, head).toBe('neutral');
      expect(p.lines[0]!.line, head).toBe(4);
      expect(parseMermaid(src).ok, head).toBe(true);
    }
  });

  it('an unclosed directive is a comment line and the lines after it are read', () => {
    const p = readPrelude(`%%{init: {\n  'theme': 'base'\nflowchart LR\n  A --> B`);
    expect(p.init).toBeUndefined();
    expect(p.lines[0]).toEqual({ line: 2, text: "'theme': 'base'" });
  });
});

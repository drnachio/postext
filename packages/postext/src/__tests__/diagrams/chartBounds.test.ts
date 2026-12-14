// Every word of a drawn chart lies inside the drawing's box (#2047): the
// box reserves the ascent of the words set at its edges.
import { describe, it, expect } from 'vitest';
import { renderDiagram } from '../../diagrams/render.js';
import { DEFAULT_RESOLVED_DIAGRAMS } from '../../defaults/resources/diagrams.js';

const book = { dpi: 96, bodyFamily: 'serif', bodySizePx: 14, monoFamily: 'monospace', textHex: '#222222', inkHex: '#2f4b7c' };
const measure = (t: string, f: { size: number }) => t.length * f.size * 0.5;

function outside(src: string, width = 480): string[] {
  const r = renderDiagram(src, 'mermaid', { diagrams: DEFAULT_RESOLVED_DIAGRAMS, book, width, lang: 'en', measure });
  const { widthPx: W, heightPx: H, items } = r.drawing as unknown as { widthPx: number; heightPx: number; items: Array<{ type: string; x: number; y: number; text: string; sizePx: number; anchor?: string }> };
  const out: string[] = [];
  for (const it of items) {
    if (it.type !== 'text') continue;
    const w = measure(it.text, { size: it.sizePx });
    const left = it.anchor === 'middle' ? it.x - w / 2 : it.anchor === 'end' ? it.x - w : it.x;
    const top = it.y - it.sizePx * 0.8;
    const bottom = it.y + it.sizePx * 0.25;
    if (top < -0.01 || bottom > H + 0.01 || left < -0.01 || left + w > W + 0.01) out.push(`${it.text} @${left.toFixed(1)},${top.toFixed(1)}..${(left + w).toFixed(1)},${bottom.toFixed(1)} in ${W.toFixed(1)}×${H.toFixed(1)}`);
  }
  return out;
}

describe('chart words stay inside the drawing (#2047)', () => {
  it('xychart: axis titles, ticks and chart title', () => {
    expect(outside('xychart-beta\n  x-axis [jan, feb, mar]\n  y-axis "Loans" 0 --> 100\n  bar [30, 60, 90]')).toEqual([]);
    expect(outside('xychart-beta\n  title "Sales"\n  x-axis "Month" [jan, feb, mar]\n  y-axis "Revenue" 0 --> 100\n  bar [30, 60, 90]\n  line [20, 50, 80]')).toEqual([]);
  });

  it('horizontal xychart', () => {
    expect(outside('xychart-beta horizontal\n  x-axis "Month" [jan, feb, mar]\n  y-axis "Revenue" 0 --> 100\n  bar [30, 60, 100]')).toEqual([]);
  });

  it('quadrant chart with points at its edges', () => {
    expect(outside('quadrantChart\n  title Reach\n  x-axis Low reach --> High reach\n  y-axis Low effort --> High effort\n  quadrant-1 Do\n  quadrant-2 Plan\n  quadrant-3 Drop\n  quadrant-4 Delegate\n  Top left: [0, 1]\n  Top right: [1, 1]\n  Bottom: [0.5, 0]')).toEqual([]);
  });

  it('pie with a long legend', () => {
    expect(outside('pie title Shares\n  "Books lent this month" : 40\n  "Renewed" : 35\n  "Lost" : 25')).toEqual([]);
  });
});

describe('other drawings keep their words inside (#2047)', () => {
  const cases: Record<string, string> = {
    gantt: 'gantt\n  title Release\n  dateFormat YYYY-MM-DD\n  section Build\n  Engine work :a1, 2026-01-01, 10d\n  Docs in twelve languages :after a1, 6d\n  section Ship\n  Release :2026-01-20, 1d',
    timeline: 'timeline\n  title Library history\n  1901 : Founded\n  1950 : New reading room : Card catalogue\n  2001 : Online catalogue',
    journey: 'journey\n  title Borrowing a book\n  section Find\n    Search the catalogue: 4: Reader\n    Ask at the desk: 3: Reader, Librarian\n  section Take\n    Check out: 5: Reader',
    gitgraph: 'gitGraph\n  commit id: "start"\n  branch feature\n  commit id: "work"\n  checkout main\n  merge feature id: "merge"',
    mindmap: 'mindmap\n  root((Library))\n    Lending\n      Renewals\n    Reading room\n    Catalogue',
    sequence: 'sequenceDiagram\n  title Loan\n  Reader->>Desk: Asks for a book\n  Desk-->>Reader: Hands it over\n  Note over Reader,Desk: Due in three weeks',
  };
  for (const [name, src] of Object.entries(cases)) it(name, () => expect(outside(src)).toEqual([]));
});

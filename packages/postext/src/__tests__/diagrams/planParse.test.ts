import { describe, it, expect } from 'vitest';
import { parseMermaid, MERMAID_OTHER_TYPES } from '../../diagrams/mermaid/index.js';
import type { GanttModel, GitGraphModel, JourneyModel, MindmapModel, TimelineModel } from '../../diagrams/model.js';
import { strftime, tickLabel, ticksOf, pickStep } from '../../diagrams/paint/dates.js';

// #1969: Gantt charts, timelines, mind maps, git graphs and user journeys.
const read = (src: string) => {
  const r = parseMermaid(src);
  if (!r.ok) throw new Error(`did not read: ${r.error}`);
  return r.diagram;
};
const day = (iso: string) => Date.parse(`${iso}T00:00:00Z`);

describe('gantt', () => {
  it('reads sections, tags, ids, after and durations', () => {
    const d = read(`gantt
      title Plan
      dateFormat YYYY-MM-DD
      section One
        First   :done, a1, 2026-01-05, 3d
        Second  :active, a2, after a1, 2d
      section Two
        Third   :crit, 2026-01-12, 2026-01-14
        Fourth  :1w
        Gate    :milestone, m1, after a2, 0d`);
    const m = d.model as GanttModel;
    expect(d.title).toBe('Plan');
    expect(m.sections).toEqual(['One', 'Two']);
    expect(m.tasks.map((t) => t.label)).toEqual(['First', 'Second', 'Third', 'Fourth', 'Gate']);
    const [a, b, c, e, g] = m.tasks;
    expect(a!.done && b!.active && c!.crit && g!.milestone).toBe(true);
    expect(a!.start).toBe(day('2026-01-05'));
    expect(a!.end).toBe(day('2026-01-08'));
    expect(b!.start).toBe(a!.end);
    expect(b!.end).toBe(day('2026-01-10'));
    expect(c!.start).toBe(day('2026-01-12'));
    expect(c!.end).toBe(day('2026-01-14'));
    // No start: after the task above.
    expect(e!.start).toBe(c!.end);
    expect(e!.end - e!.start).toBe(7 * 86_400_000);
    expect(g!.start).toBe(b!.end);
    expect(g!.end).toBe(g!.start);
    expect(c!.section).toBe(1);
  });

  it('stretches a task in days over the days excludes leaves out', () => {
    const m = read(`gantt
      dateFormat YYYY-MM-DD
      excludes weekends
      Work :w, 2026-01-08, 3d`).model as GanttModel;
    // Thursday + 3 working days: Thu, Fri, (Sat, Sun), Mon → ends Tuesday.
    expect(m.excludes.weekdays.sort()).toEqual([0, 6]);
    expect(m.tasks[0]!.end).toBe(day('2026-01-13'));
  });

  it('reads dates in the dateFormat, resolves forward references, reports what it cannot place', () => {
    const d = read(`gantt
      dateFormat DD/MM/YYYY
      Later  :b, after a, 2d
      Early  :a, 01/02/2026, 1d
      Lost   :after nowhere, 1d
      until  :u, 01/02/2026, until a`);
    const m = d.model as GanttModel;
    expect(m.tasks.map((t) => t.label)).toEqual(['Later', 'Early', 'until']);
    expect(m.tasks[1]!.start).toBe(day('2026-02-01'));
    expect(m.tasks[0]!.start).toBe(day('2026-02-02'));
    expect(m.tasks[2]!.end).toBe(m.tasks[1]!.start);
    expect(d.skipped.map((s) => s.text)).toEqual(['Lost   :after nowhere, 1d']);
  });

  it('keeps axisFormat and tickInterval; hours when the format holds a time', () => {
    const m = read(`gantt
      dateFormat YYYY-MM-DD HH:mm
      axisFormat %H:%M
      tickInterval 1hour
      A :2026-01-01 09:00, 2h`).model as GanttModel;
    expect(m.axisFormat).toBe('%H:%M');
    expect(m.tickInterval).toBe('1hour');
    expect(m.hasTime).toBe(true);
    expect(m.tasks[0]!.end - m.tasks[0]!.start).toBe(2 * 3_600_000);
  });
});

describe('gantt axis dates', () => {
  it('writes strftime with names in the book language', () => {
    const t = day('2026-03-05');
    expect(strftime(t, '%Y-%m-%d', 'en')).toBe('2026-03-05');
    expect(strftime(t, '%-d %B', 'es')).toBe('5 marzo');
    expect(strftime(t, '%b %e', 'fr')).toMatch(/^mars 5$/);
  });

  it('labels ticks in the book language and aligns weeks to Monday', () => {
    const lo = day('2026-01-01');
    const ticks = ticksOf(lo, day('2026-02-01'), { unit: 'week', n: 1 });
    expect(new Date(ticks[0]!).getUTCDay()).toBe(1);
    expect(tickLabel(day('2026-01-05'), { unit: 'day', n: 1 }, 'de', false)).toBe('5. Jan.');
    expect(tickLabel(day('2026-01-01'), { unit: 'month', n: 1 }, 'en', true)).toBe('Jan 2026');
    const step = pickStep(lo, day('2026-12-31'), 300, () => 30, 8, false);
    expect(step.unit).toBe('month');
  });
});

describe('timeline', () => {
  it('reads sections, periods and events, continued lines included', () => {
    const d = read(`timeline
      title Printing
      section Early
        1450 : Press
        1470 : Roman type : Italic
             : Pocket books
      1501 : Aldus`);
    const m = d.model as TimelineModel;
    expect(d.title).toBe('Printing');
    expect(m.sections).toEqual(['Early']);
    expect(m.periods.map((p) => p.label)).toEqual(['1450', '1470', '1501']);
    expect(m.periods[1]!.events).toEqual(['Roman type', 'Italic', 'Pocket books']);
    expect(m.periods[2]!.section).toBe(0);
  });
});

describe('mindmap', () => {
  it('reads the tree by indentation, with shapes, icons and classes', () => {
    const d = read(`mindmap
  root((Books))
    Fonts
      Serif[Serif faces]
      ::icon(fa fa-font)
      Sans(Sans)
    Layout
      Grid))Bang((
      Cloud)Cloud(
      Hex{{Hex}}
      :::urgent
    Plain words (aside)`);
    const m = d.model as MindmapModel;
    expect(m.root!.label).toBe('Books');
    expect(m.root!.shape).toBe('circle');
    expect(m.root!.children.map((c) => c.label)).toEqual(['Fonts', 'Layout', 'Plain words (aside)']);
    const fonts = m.root!.children[0]!;
    expect(fonts.children.map((c) => [c.label, c.shape])).toEqual([['Serif faces', 'rect'], ['Sans', 'round']]);
    expect(fonts.children[0]!.icon).toBe('fa fa-font');
    const layout = m.root!.children[1]!;
    expect(layout.children.map((c) => c.shape)).toEqual(['bang', 'cloud', 'hexagon']);
    expect(layout.children[2]!.classes).toEqual(['urgent']);
    expect(m.root!.children[2]!.shape).toBe('default');
  });
});

describe('gitGraph', () => {
  it('reads commits, branches, checkouts, merges, cherry-picks and tags', () => {
    const d = read(`gitGraph TB:
      commit id: "init"
      branch develop order: 2
      commit id: "a" tag: "alpha"
      checkout main
      commit type: HIGHLIGHT
      merge develop id: "m" tag: "v1"
      branch fix
      switch fix
      cherry-pick id: "a"
      checkout nowhere`);
    const m = d.model as GitGraphModel;
    expect(m.direction).toBe('TB');
    expect(m.branches.map((b) => b.name)).toEqual(['main', 'develop', 'fix']);
    expect(m.branches[1]!.order).toBe(2);
    const byId = (id: string) => m.commits.find((c) => c.id === id)!;
    expect(byId('a').parents).toEqual(['init']);
    expect(byId('a').tags).toEqual(['alpha']);
    expect(m.commits[2]!.type).toBe('highlight');
    expect(m.commits[2]!.named).toBe(false);
    expect(byId('m').type).toBe('merge');
    expect(byId('m').parents).toEqual([m.commits[2]!.id, 'a']);
    const pick = m.commits[m.commits.length - 1]!;
    expect(pick.type).toBe('cherryPick');
    expect(pick.source).toBe('a');
    expect(pick.branch).toBe('fix');
    expect(d.skipped.map((s) => s.text)).toEqual(['checkout nowhere']);
  });
});

describe('journey', () => {
  it('reads sections, tasks, scores and actors', () => {
    const d = read(`journey
      title A day
      section Morning
        Make tea: 5: Me
        Commute: 2: Me, Cat
      section Evening
        Sleep: 9: Cat`);
    const m = d.model as JourneyModel;
    expect(d.title).toBe('A day');
    expect(m.actors).toEqual(['Me', 'Cat']);
    expect(m.tasks.map((t) => [t.label, t.score, t.actors.length, t.section])).toEqual([['Make tea', 5, 1, 0], ['Commute', 2, 2, 0], ['Sleep', 5, 1, 1]]);
  });
});

describe('types', () => {
  it('no longer reports the five types as not drawn', () => {
    for (const t of ['gantt', 'journey', 'gitGraph', 'mindmap', 'timeline']) expect(MERMAID_OTHER_TYPES).not.toContain(t);
    expect(parseMermaid('sankey-beta\n a,b,1')).toMatchObject({ ok: false, error: 'unsupported', type: 'sankey-beta' });
  });
});

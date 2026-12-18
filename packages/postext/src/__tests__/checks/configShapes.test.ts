import { describe, it, expect } from 'vitest';
import { collectConfigWarnings } from '../../checks/configWarnings.js';
import { checkConfigShapes } from '../../checks/configShapes.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { renderDiagramFor } from '../../pipeline/resources/diagramStandalone.js';
import { formatWarning } from '../../pipeline/contentWarnings/formatWarning.js';
import type { PostextConfig } from '../../types.js';

// #2427: a headless config's lists given as object maps, and the diagram
// keys and sections a hand-written config misplaces.
const cfg = (c: unknown) => c as PostextConfig;
const keyWarnings = (c: unknown) => collectConfigWarnings(cfg(c)).filter((w) => w.kind === 'unknownConfigKey').map((w) => [w.path, w.suggestion]);
const measure = (t: string, f: { size: number }) => t.length * f.size * 0.5;

describe('lists given as something else (#2427)', () => {
  const bad = cfg({ diagrams: { classes: { neutral: { node: { fill: { hex: '#eeeeee' } } } } } });

  it('diagrams.classes as an object map: no crash, a warning with its path', () => {
    expect(() => resolveAllConfig(bad)).not.toThrow();
    const d = renderDiagramFor({ source: 'flowchart LR\n  A --> B', format: 'mermaid' }, bad, { measure });
    expect(d.failed).toBeFalsy();
    const w = collectConfigWarnings(bad).filter((x) => x.kind === 'configTypeMismatch');
    expect(w).toEqual([{ kind: 'configTypeMismatch', path: 'diagrams.classes', value: 'object', used: 'array' }]);
    expect(formatWarning(w[0]!)).toContain('diagrams.classes: must be an array');
  });

  it('every top-level list, a theme\'s classes and the HTML viewer\'s overrides', () => {
    const c = cfg({
      calloutStyles: { note: {} }, colorPalette: 'red', resourceTypes: { figure: {} }, headings: { levels: { 1: {} } },
      diagramThemes: [{ id: 'mine', classes: { a: {} } }],
      htmlViewer: { overrides: { paragraphStyles: { lead: {} } } },
    });
    expect(() => resolveAllConfig(c)).not.toThrow();
    const paths = collectConfigWarnings(c).filter((w) => w.kind === 'configTypeMismatch').map((w) => [w.path, w.value]);
    expect(paths).toEqual(expect.arrayContaining([
      ['calloutStyles', 'object'], ['colorPalette', 'string'], ['resourceTypes', 'object'], ['headings.levels', 'object'],
      ['diagramThemes[0].classes', 'object'], ['htmlViewer.overrides.paragraphStyles', 'object'],
    ]));
  });

  it('a well-formed config is the same object', () => {
    const ok = cfg({ diagrams: { classes: [{ id: 'a' }] }, calloutStyles: [] });
    expect(checkConfigShapes(ok).config).toBe(ok);
  });
});

describe('diagram keys and plain sections (#2427)', () => {
  it('reports diagrams.fontFamily with the path it lives at', () => {
    expect(keyWarnings({ diagrams: { fontFamily: 'Inter', fontSize: { value: 9, unit: 'pt' }, font: { famly: 'Inter' } } })).toEqual(expect.arrayContaining([
      ['diagrams.fontFamily', 'font.family'], ['diagrams.fontSize', 'font.size'], ['diagrams.font.famly', 'family'],
    ]));
  });

  it('reports a class\'s flat fill / stroke / color under node', () => {
    expect(keyWarnings({ diagrams: { classes: [{ id: 'warm', fill: 'x', stroke: 'y', color: 'z', node: { colour: 'w' } }] } })).toEqual(expect.arrayContaining([
      ['diagrams.classes[0].fill', 'node.fill'], ['diagrams.classes[0].stroke', 'node.stroke'], ['diagrams.classes[0].color', 'node.textColor'],
      ['diagrams.classes[0].node.colour', undefined],
    ]));
  });

  it('reads the themes, their types and grid', () => {
    expect(keyWarnings({ diagramThemes: [{ id: 't', strokeWidth: 1, grid: { colour: 'x' }, types: { flowchart: { node: { fil: 'x' } }, flowchrt: {} } }] })).toEqual(expect.arrayContaining([
      ['diagramThemes[0].strokeWidth', 'node.strokeWidth'], ['diagramThemes[0].grid.colour', 'color'],
      ['diagramThemes[0].types.flowchart.node.fil', 'fill'], ['diagramThemes[0].types.flowchrt', 'flowchart'],
    ]));
  });

  it('top-level aliases, $schema accepted, and the plain sections', () => {
    const w = keyWarnings({ $schema: 'https://postext.dev/schema/config.json', code: {}, table: {}, page: { marginz: {} }, bodyText: { fontsize: 1 }, markdown: { compact: 'gfm' } });
    expect(w).toEqual(expect.arrayContaining([
      ['code', 'codeStyle'], ['table', 'tableStyle'], ['page.marginz', 'margins'], ['bodyText.fontsize', 'fontSize'], ['markdown.compact', 'compat'],
    ]));
    expect(w.some(([p]) => p === '$schema')).toBe(false);
  });

  it('a config with only known keys reports none', () => {
    expect(keyWarnings({ diagrams: { font: { family: 'Inter' }, classes: [{ id: 'a', node: { fill: { hex: '#fff' } } }], types: { flowchart: { spacing: { rank: { value: 4, unit: 'mm' } } } } }, page: { dpi: 300 } })).toEqual([]);
  });
});

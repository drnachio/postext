import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { officeMarginIssues, preflightDocument, type PreflightIssue } from '../../checks/preflight.js';
import { OFFICE_PRINTER_MARGIN, resolvePrintConfig, resolvePrintPreflightConfig, stripPrintDefaults } from '../../defaults/output/print.js';
import type { PostextConfig } from '../../types.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const mm = (value: number) => ({ value, unit: 'mm' as const });
const hex = (h: string) => ({ hex: h, model: 'hex' as const });

type Office = Extract<PreflightIssue, { kind: 'officeMargin' }>;
const office = (issues: PreflightIssue[]): Office[] => issues.filter((i): i is Office => i.kind === 'officeMargin');

/** A page with tight margins (a "fit to page" report): 5 mm all round, a
 *  running head and a rule at the top of the page. */
function tight(extra: PostextConfig = {}): PostextConfig {
  return {
    page: { width: mm(150), height: mm(200), dpi: 300, margins: { top: mm(5), bottom: mm(5), left: mm(5), right: mm(5) } },
    layout: { layoutType: 'single' },
    header: {
      elements: [
        { kind: 'text', id: 'rh', content: 'Quarterly report', fontSize: pt(8), placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(20), y: mm(3) }, size: { width: 'auto' } } } as never,
        { kind: 'rule', id: 'rule', placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(20), y: mm(7) }, size: { width: mm(60) } }, thickness: pt(1), color: hex('#000000') } as never,
      ],
    },
    footer: { elements: [] },
    ...extra,
  };
}

const markdown = 'A paragraph of the body that runs close to the edge of the sheet.\n\nAnother one.';

describe('office-printer margin (#2415)', () => {
  it('is off by default and stays silent', () => {
    expect(resolvePrintPreflightConfig().minOfficeMargin).toBeUndefined();
    expect(resolvePrintPreflightConfig({ minOfficeMargin: mm(0) }).minOfficeMargin).toBeUndefined();
    const doc = buildDocument({ markdown }, tight());
    expect(office(preflightDocument(doc))).toEqual([]);
    expect(officeMarginIssues(doc)).toEqual([]);
  });

  it('reports the running head, its rule and the body text within the margin, with the page', () => {
    const doc = buildDocument({ markdown }, tight({ print: { preflight: { minOfficeMargin: OFFICE_PRINTER_MARGIN } } }));
    const issues = office(preflightDocument(doc));
    const head = issues.find((i) => i.element === 'header' && i.part === 'text');
    expect(head).toMatchObject({ severity: 'warning', pageIndex: 0, edge: 'top', marginMm: 8, text: 'Quarterly report', elementId: 'rh' });
    expect(head!.distanceMm).toBeCloseTo(3, 0);
    expect(head!.rect).toBeDefined();
    const rule = issues.find((i) => i.element === 'header' && i.part === 'rule');
    expect(rule).toMatchObject({ severity: 'warning', edge: 'top', elementId: 'rule' });
    expect(rule!.distanceMm).toBeCloseTo(7, 0);
    // The body text: one issue per page and part, the line nearest the edge.
    const body = issues.filter((i) => i.element === 'text');
    expect(body).toHaveLength(1);
    expect(body[0]).toMatchObject({ part: 'text', severity: 'warning' });
    expect(body[0]!.distanceMm).toBeLessThan(8);
    expect(body[0]!.sourceStart).toBeDefined();
    // The same issues alone, for a book not set up for press.
    expect(officeMarginIssues(doc)).toEqual(issues);
  });

  it('stays silent when everything is inside the margin', () => {
    const doc = buildDocument({ markdown }, tight({
      page: { width: mm(150), height: mm(200), dpi: 300, margins: { top: mm(20), bottom: mm(20), left: mm(20), right: mm(20) } },
      header: { elements: [{ kind: 'text', id: 'rh', content: 'Quarterly report', fontSize: pt(8), placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(20), y: mm(10) }, size: { width: 'auto' } } } as never] },
      print: { preflight: { minOfficeMargin: mm(8) } },
    }));
    expect(office(preflightDocument(doc))).toEqual([]);
  });

  it('notes a decorative band bleeding off the page as information', () => {
    const doc = buildDocument({ markdown }, tight({
      page: { width: mm(150), height: mm(200), dpi: 300, margins: { top: mm(20), bottom: mm(20), left: mm(20), right: mm(20) } },
      header: { elements: [{ kind: 'box', id: 'band', placement: { anchor: { to: 'page', edge: 'top-left' }, size: { width: mm(150), height: mm(12) } }, style: { backgroundColor: hex('#336699') } } as never] },
      print: { preflight: { minOfficeMargin: mm(8) } },
    }));
    const band = office(preflightDocument(doc)).find((i) => i.part === 'box');
    expect(band).toMatchObject({ element: 'header', severity: 'info', distanceMm: 0, elementId: 'band' });
  });

  it('follows preflight.enabled and keeps the margin through stripPrintDefaults', () => {
    const doc = buildDocument({ markdown }, tight({ print: { preflight: { enabled: false, minOfficeMargin: mm(8) } } }));
    expect(officeMarginIssues(doc)).toEqual([]);
    const print = resolvePrintConfig({ preflight: { minOfficeMargin: mm(6.35) } });
    expect(print.preflight.minOfficeMargin).toEqual(mm(6.35));
    expect(stripPrintDefaults(print)?.preflight).toEqual({ minOfficeMargin: mm(6.35) });
  });
});

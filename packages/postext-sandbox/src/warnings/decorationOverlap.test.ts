// A decoration text a frame's content meets (#2276): mapped from the
// engine's warning, categorised, titled and described in the Checks panel.
import { describe, expect, it } from 'vitest';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { computeWarnings } from './compute.js';
import { warningCategory } from './categories.js';
import { isComposedCheckKind } from './composedChecks.js';
import type { WarningPayload } from './types.js';
import { titleFor } from '../sidebar/WarningsPanel/titles.js';
import { detailFor } from '../sidebar/WarningsPanel/details.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });

describe('decorationOverlap in the Sandbox (#2276)', () => {
  it('lists the label the second paragraph runs onto', () => {
    const g = globalThis as unknown as { OffscreenCanvas?: unknown };
    g.OffscreenCanvas ??= class { getContext() { return { font: '', measureText: (t: string) => ({ width: t.length * 7 }) }; } };
    const config = {
      locale: 'en',
      page: { sizePreset: 'custom', width: pt(300), height: pt(400) },
      bodyText: { fontSize: pt(12) },
      pageTemplates: [{
        id: 'sheet', area: 'trim', header: false, footer: false,
        frames: [{ name: 'story', flow: true, width: pt(240), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(30), y: pt(344) } } }],
        decoration: { elements: [{ kind: 'text', id: 'running', content: '{attr.foot}', fontSize: pt(11), lineHeight: 1, align: 'left', placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: pt(30), y: pt(368) }, size: { width: pt(240) } } }] },
      }],
    } as unknown as PostextConfig;
    const md = '::::page{template="sheet" foot="Running label at the foot"}\n\nThe first line of the text.\n\nThe second paragraph.\n\n::::\n';
    const doc = buildDocument({ markdown: md }, config);
    const all = computeWarnings({ markdown: md, config, doc, resources: [] });
    const hits = all.filter((w): w is typeof w & { payload: Extract<WarningPayload, { kind: 'decorationOverlap' }> } => w.payload.kind === 'decorationOverlap');
    expect(hits).toHaveLength(1);
    const { payload } = hits[0]!;
    expect(payload).toMatchObject({ template: 'sheet', frame: 'story', element: 'running', elementPath: '/pageTemplates/0/decoration/elements/0', page: 1, decorationText: 'Running label at the foot' });
    // Pointed at the frame's content.
    expect(hits[0]!.line).toBe(3);
    expect(warningCategory('decorationOverlap')).toBe('typesetting');
    expect(isComposedCheckKind('decorationOverlap')).toBe(true);
    expect(titleFor(payload, DEFAULT_LABELS)).toBe(DEFAULT_LABELS.warningsDecorationOverlapTitle);
    const detail = detailFor(payload, DEFAULT_LABELS, 'en');
    expect(detail).toContain('page 1');
    expect(detail).toContain('story');
    expect(detail).toContain('Running label at the foot');
    expect(detail).not.toContain('__');
  });
});

import { describe, expect, it } from 'vitest';
import { chapter, harness } from './testHarness.js';

describe('WebMCP v2 consolidated interface & Postext 1.139.12 coverage', () => {
  it('registers 27 lean tools with strict 3-tier annotations under 42 KB', () => {
    const { list, tools } = harness();
    expect(list).toHaveLength(27);
    expect(tools.size).toBe(27);

    const readOnly = list.filter((t) => t.annotations?.readOnlyHint).map((t) => t.name);
    expect(readOnly).toEqual([
      'sandbox_get_state',
      'sandbox_render_page',
      'sandbox_render_diagram',
      'sandbox_inspect',
      'sandbox_read_text',
      'sandbox_get_config',
      'sandbox_get_warnings',
      'sandbox_list_assets',
      'sandbox_list_books',
    ]);

    const consequential = list.filter((t) => t.annotations?.consequentialHint).map((t) => t.name);
    expect(consequential).toEqual(['sandbox_delete', 'sandbox_replace_book']);

    // No tool mixes readOnlyHint and consequentialHint
    for (const t of list) {
      expect(t.annotations?.readOnlyHint && t.annotations?.consequentialHint).toBeFalsy();
      expect(t.description.length).toBeGreaterThan(60);
      expect(t.inputSchema.additionalProperties).toBe(false);
    }

    // Minimal payload budget guard (baseline was 169,273 bytes)
    const serialized = JSON.stringify(
      list.map(({ name, title, description, inputSchema, annotations }) => ({
        name,
        ...(title ? { title } : {}),
        description,
        inputSchema,
        ...(annotations ? { annotations } : {}),
      })),
    );
    expect(new TextEncoder().encode(serialized).byteLength).toBeLessThan(42_000);
  });

  it('supports PaintFill gradients, #rrggbbaa alpha hex, { paletteId }, and union config types', async () => {
    const { call, get } = harness();

    // 1. GradientFill on solid-default calloutStyles[id=note].background
    const grad = {
      kind: 'linear',
      angle: 135,
      stops: [
        { offset: 0, color: '#1f3a5f' },
        { offset: 1, color: '#3b82f680' },
      ],
    };
    const g = await call('sandbox_set_config', {
      changes: [{ path: 'calloutStyles[id=note].background', value: grad }],
      wait: false,
    });
    expect(g.ok).toBe(true);
    expect(g.notes ?? []).not.toEqual(expect.arrayContaining([expect.stringMatching(/resolves/)]));

    // Switch gradient back to 8-digit hex string
    const solid = await call('sandbox_set_config', {
      changes: [{ path: 'calloutStyles[id=note].background', value: '#1f3a5fcc' }],
      wait: false,
    });
    expect(solid.ok).toBe(true);
    expect(get().config.calloutStyles?.find((s) => s.id === 'note')?.background).toEqual({ hex: '#1f3a5fcc', model: 'hex' });

    // 2. Palette link without hex
    const pal = await call('sandbox_set_config', {
      changes: [{ path: 'bodyText.color', value: { paletteId: 'main', tint: 80 } }],
      wait: false,
    });
    expect(pal.ok).toBe(true);

    // 3. Union types: typography.quotes ('auto' -> 'keep') and conditions.review ('plain')
    const q1 = await call('sandbox_set_config', { changes: [{ path: 'typography.quotes', value: 'auto' }], wait: false });
    expect(q1.ok).toBe(true);
    const q2 = await call('sandbox_set_config', { changes: [{ path: 'typography.quotes', value: 'keep' }], wait: false });
    expect(q2.ok).toBe(true);
    expect(get().config.typography?.quotes).toBe('keep');

    const rev = await call('sandbox_set_config', { changes: [{ path: 'conditions.review', value: 'plain' }], wait: false });
    expect(rev.ok).toBe(true);
    expect(get().config.conditions?.review).toBe('plain');

    // 4. [name=...] identity paths on name-keyed arrays
    const fv = await call('sandbox_set_config', {
      changes: [{ path: 'fontVariations[name=Display].family', value: 'Fraunces' }],
      wait: false,
    });
    expect(fv.ok).toBe(true);
    const fvRead = await call('sandbox_get_config', { path: 'fontVariations[name=Display].family' });
    expect(fvRead.ok).toBe(true);
    expect(fvRead.effective).toBe('Fraunces');
  });

  it('reads and writes structured article front matter and normalizes GFM', async () => {
    const md = '# Intro\n\n| A | B |\n| - | - |\n| 1 | 2 |\n';
    const { call } = harness({
      chapters: [chapter('a', 'Intro', md)],
      markdown: md,
    });

    const w = await call('sandbox_edit_text', {
      action: 'set_article',
      article: { title: 'Test Paper', doi: '10.1234/test.1', journal: { title: 'J. Test' } },
      wait: false,
    });
    expect(w.ok).toBe(true);

    const r = await call('sandbox_read_text', { action: 'article' });
    expect(r.ok).toBe(true);
    expect(r.article?.title).toBe('Test Paper');

    const gfm = await call('sandbox_edit_text', { action: 'normalize_gfm', wait: false });
    expect(gfm.ok).toBe(true);
  });

  it('exposes formula accessibility inspection via sandbox_inspect(target="formula")', async () => {
    const { call } = harness();
    const f = await call('sandbox_inspect', { target: 'formula', tex: '\\frac{a}{b}', display: false });
    expect(f.ok).toBe(true);
    expect(f.tex).toBe('\\frac{a}{b}');
    expect(typeof f.altText).toBe('string');
  });
});

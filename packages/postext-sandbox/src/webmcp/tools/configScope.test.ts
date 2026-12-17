import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { applyConfigLayerOp } from './config.js';
import { harness } from './testHarness.js';

// #1209: the settings tools of a book in several languages write the
// general settings or the edition on screen.

const pt = (value: number) => ({ value, unit: 'pt' as const });

describe('settings of a book in several languages', () => {
  const shared = { bodyText: { fontSize: pt(11) } } as PostextConfig;
  const edition = { locale: 'ar', bodyText: { fontSize: pt(11), fontFamily: 'Amiri' } } as PostextConfig;

  it('read and write the general settings, the edition keeping its own fields', async () => {
    const { call, get } = harness({ config: edition, configLayers: { shared, scope: 'all' } });
    const read = await call('sandbox_get_config', {});
    expect(read).toMatchObject({ scope: 'all', ownFields: ['bodyText.fontFamily', 'locale'] });
    expect(read.set).toEqual(shared);

    const set = await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSize', value: pt(12) }, { path: 'bodyText.fontFamily', value: 'Lora' }], wait: false });
    expect(set.scope).toBe('all');
    expect(set.keptBy).toEqual(['ar']);
    expect(get().configLayers?.shared.bodyText).toEqual({ fontSize: pt(12), fontFamily: 'Lora' });
    expect(get().config.bodyText).toEqual({ fontSize: pt(12), fontFamily: 'Amiri' });
    expect(get().config.locale).toBe('ar');
  });

  it('write the edition on screen alone', async () => {
    const { call, get } = harness({ config: edition, configLayers: { shared, scope: 'all' } });
    await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSize', value: pt(13) }], scope: 'edition', wait: false });
    expect(get().configLayers?.shared).toEqual(shared);
    expect(get().config.bodyText?.fontSize).toEqual(pt(13));
    expect((await call('sandbox_get_config', { scope: 'edition' })).ownFields).toEqual(['bodyText.fontSize', 'bodyText.fontFamily', 'locale']);
  });

  it('refuse the general scope for a book in one language', async () => {
    const { call } = harness({ config: edition });
    expect((await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSize', value: pt(13) }], scope: 'all' })).error).toMatch(/one language/);
  });

  it('supports useGeneral and promote edition layer operations', async () => {
    const { call, get } = harness({ config: edition, configLayers: { shared, scope: 'edition' } });
    // Promote bodyText.fontFamily from edition to general settings.
    const promoted = await call('sandbox_set_config', {
      layerOp: { op: 'promote', paths: ['bodyText.fontFamily'] },
      wait: false,
    });
    expect(promoted.ok).toBe(true);
    expect(get().configLayers?.shared.bodyText?.fontFamily).toBe('Amiri');
    expect(promoted.ownFields).not.toContain('bodyText.fontFamily');

    // Override fontSize in edition, then reset back to general via useGeneral.
    await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSize', value: pt(14) }], scope: 'edition', wait: false });
    expect(get().config.bodyText?.fontSize).toEqual(pt(14));
    const reset = await call('sandbox_set_config', {
      layerOp: { op: 'useGeneral', paths: ['bodyText.fontSize'] },
      wait: false,
    });
    expect(reset.ok).toBe(true);
    expect(get().config.bodyText?.fontSize).toEqual(pt(11));
  });

  it('supports useGeneral and promote for a chapter style via applyConfigLayerOp', async () => {
    const { host, get } = harness({
      config: {
        bodyText: { fontSize: pt(11) },
        chapterStyles: [{ id: 'notes', name: 'Notes', config: { bodyText: { fontSize: pt(9), fontFamily: 'Lora' } } }],
      },
    });
    await applyConfigLayerOp(host, { op: 'promote', paths: ['bodyText.fontFamily'], chapterStyle: 'notes', wait: false });
    expect(get().config.bodyText?.fontFamily).toBe('Lora');
    expect((get().config.chapterStyles![0]!.config.bodyText as { fontFamily?: string } | undefined)?.fontFamily).toBeUndefined();

    await applyConfigLayerOp(host, { op: 'useGeneral', paths: ['bodyText.fontSize'], chapterStyle: 'notes', wait: false });
    expect(get().config.chapterStyles![0]!.config.bodyText).toBeUndefined();
  });

  it('resolves GradientFill on calloutStyles background without false mismatch notes', async () => {
    const { call, get } = harness({
      config: {
        calloutStyles: [{ id: 'note', name: 'Note', label: { background: { hex: '#eeeeee', model: 'hex' } } }],
      },
    });
    const grad = {
      kind: 'linear',
      angle: 90,
      stops: [
        { offset: 0, color: '#ff0000' },
        { offset: 1, color: '#0000ff' },
      ],
    };
    const res = await call('sandbox_set_config', {
      changes: [
        { path: 'calloutStyles[id=note].background', value: grad },
        { path: 'calloutStyles[id=note].label.background', value: grad },
      ],
      wait: false,
    });
    expect(res.ok).toBe(true);
    const notes = (res.notes ?? []) as string[];
    expect(notes.filter((n) => n.includes('but the engine resolves'))).toEqual([]);
    expect(res.changed[0].effective.to).toMatchObject({ kind: 'linear', angle: 90 });
    expect(get().config.calloutStyles![0]!.background).toMatchObject({ kind: 'linear', angle: 90 });

    // Editing a leaf of the stored gradient also avoids false mismatch or unknown-key notes.
    const angled = await call('sandbox_set_config', {
      changes: [{ path: 'calloutStyles[id=note].background.angle', value: 45 }],
      wait: false,
    });
    expect(angled.ok).toBe(true);
    expect((angled.notes ?? []) as string[]).toEqual([]);
  });
});

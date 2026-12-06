import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../index.js';
import type { PostextConfig } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';

// #1792: the config warnings of a build are kept for the next one while
// the configuration, the resources' anchors and the front matter they
// read are the same.

installSizedStub();

const kinds = (config: PostextConfig, markdown = 'A paragraph.', resources?: Parameters<typeof buildDocument>[0]['resources']) =>
  (buildDocument({ markdown, resources }, config).configWarnings ?? []).map((w) => `${w.kind}:${w.path}`);

describe('the config warnings of one build after another', () => {
  it('are the same list, in a new array each time', () => {
    const config = { layout: { openerFloats: 'never' } } as unknown as PostextConfig;
    const first = buildDocument({ markdown: 'One.' }, config);
    const second = buildDocument({ markdown: 'Two.' }, config);
    expect(first.configWarnings?.length).toBeGreaterThan(0);
    expect(second.configWarnings).toEqual(first.configWarnings);
    expect(second.configWarnings).not.toBe(first.configWarnings);
  });

  it('follow a configuration changed in place', () => {
    const config = { layout: { openerFloats: 'never' } } as unknown as PostextConfig;
    const layout = (config as { layout: { openerFloats: string } }).layout;
    expect(kinds(config).length).toBeGreaterThan(0);
    layout.openerFloats = 'allow';
    expect(kinds(config)).toEqual([]);
    layout.openerFloats = 'sometimes';
    expect(kinds(config).length).toBeGreaterThan(0);
  });

  it('follow the front matter a design text may repeat', () => {
    const config = {
      design: { elements: [{ id: 'head', type: 'text', content: 'The Keeper of the Light and Other Stories of the Northern Coast', anchor: { to: 'page', point: 'top-left' } }] },
    } as unknown as PostextConfig;
    const plain = kinds(config, 'A paragraph.');
    const titled = kinds(config, '---\ntitle: The Keeper of the Light and Other Stories of the Northern Coast\n---\n\nA paragraph.');
    const again = kinds(config, 'A paragraph.');
    expect(again).toEqual(plain);
    // Whatever the check says of a design text that repeats the title, it
    // says it for the document that has that title, not for the one before.
    expect(titled).toEqual(kinds({ ...config }, '---\ntitle: The Keeper of the Light and Other Stories of the Northern Coast\n---\n\nA paragraph.'));
    expect(plain).toEqual(kinds({ ...config }, 'A paragraph.'));
  });

  it('follow the anchors of the resources', () => {
    const config = { labelStyles: [{ id: 'known' }] } as unknown as PostextConfig;
    const picture = (style: string) => [{ id: 'fig', kind: 'image', src: 'x.png', width: 10, height: 10, anchors: [{ id: 'a', x: 0.5, y: 0.5, style }] }] as unknown as Parameters<typeof buildDocument>[0]['resources'];
    const right = kinds(config, 'A paragraph.', picture('known'));
    const wrong = kinds(config, 'A paragraph.', picture('unknown'));
    expect(wrong).toEqual(kinds({ ...config }, 'A paragraph.', picture('unknown')));
    expect(right).toEqual(kinds({ ...config }, 'A paragraph.', picture('known')));
    expect(wrong).not.toEqual(right);
  });
});

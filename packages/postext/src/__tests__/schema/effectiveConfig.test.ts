/* eslint-disable @typescript-eslint/ban-ts-comment -- Node built-ins: the package compiles without @types/node */
// @ts-nocheck
/* #2428: the effective configuration `postext config --effective` and the
   Sandbox's sandbox_get_config print: every section with its defaults, the
   diagram settings and their theme's look included, in the shapes the
   schema describes. */
import { describe, it, expect } from 'vitest';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { CONFIG_SCHEMA, CONFIG_SECTIONS, effectiveConfig } from '../../schema/index.js';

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

const require = createRequire(join(__dirname, '../../../package.json'));
const Ajv2020 = require('ajv/dist/2020').default as new (o: object) => { compile: (s: object) => ((d: unknown) => boolean) & { errors?: unknown }; addKeyword: (k: string) => void };
const ajv = new Ajv2020({ allErrors: true, strict: false });
ajv.addKeyword('x-postext-configVersion');
const defOf = (name: string) => ajv.compile({ $schema: CONFIG_SCHEMA.$schema, $defs: CONFIG_SCHEMA.$defs, $ref: `#/$defs/${name}` });

describe('the effective configuration (#2428)', () => {
  const effective = effectiveConfig({});

  it('has every section a book with no settings resolves', () => {
    for (const section of ['page', 'layout', 'bodyText', 'headings', 'codeStyle', 'diagrams', 'diagramThemes', 'markdown', 'header', 'footer', 'resourceTypes', 'print', 'links']) {
      expect(effective[section], section).toBeDefined();
    }
    for (const key of Object.keys(effective)) expect(CONFIG_SECTIONS as readonly string[], key).toContain(key);
  });

  it('spells the diagram settings out: defaults and the book theme\'s look', () => {
    const d = effective.diagrams as Record<string, Record<string, unknown>>;
    expect(d.theme).toBe('book');
    expect(d.fit).toBe('column');
    expect(d.font!.family).toBe('body');
    expect(d.node!.strokeWidth).toEqual({ value: 0.6, unit: 'pt' });
    expect(d.node!.fill).toEqual({ hex: '#ffffff', model: 'hex' });
    expect(d.edge!.routing).toBe('orthogonal');
    expect(d.classes).toEqual([]);
    expect(effective.diagramThemes).toEqual([]);
    const valid = defOf('DiagramsConfig');
    expect(valid(d), JSON.stringify(valid.errors)).toBe(true);
  });

  it('lays the book\'s own diagram keys over its theme', () => {
    const own = { hex: '#b3261e', model: 'hex' as const };
    const d = effectiveConfig({ diagrams: { theme: 'blueprint', node: { stroke: own } } }).diagrams as Record<string, Record<string, unknown>>;
    expect(d.theme).toBe('blueprint');
    expect(d.font!.family).toBe('mono');
    expect(d.node!.stroke).toEqual(own);
    expect(d.node!.textColor).toEqual({ hex: '#ffffff', model: 'hex' });
    expect(d.background).toEqual({ hex: '#1e4d8c', model: 'hex' });
  });

  it('resolves the code listings and the Markdown reading', () => {
    const code = effective.codeStyle as Record<string, unknown>;
    expect(typeof code.fontFamily).toBe('string');
    expect(effective.markdown).toEqual({ compat: 'gfm', mathml: true });
  });
});

/* eslint-disable @typescript-eslint/ban-ts-comment -- Node built-ins: the package compiles without @types/node */
// @ts-nocheck
/* #2428: the JSON Schema of a configuration, generated from the config
   types. It is what the types say (the committed files equal a fresh
   generation, so the two cannot drift), it is valid draft 2020-12, it takes
   a hand-written configuration and refuses the slips the engine reports. */
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { CONFIG_SCHEMA, CONFIG_SCHEMA_VERSION, configSchemaUrl } from '../../schema/index.js';
import { CONFIG_VERSION } from '../../bundle/configVersion.js';

const PKG = join(__dirname, '../../..');
const require = createRequire(join(PKG, 'package.json'));
const Ajv2020 = require('ajv/dist/2020').default as new (o: object) => { compile: (s: object) => Validate; validateSchema: (s: object) => boolean; errors: unknown; addKeyword: (k: string) => void };
type Validate = ((d: unknown) => boolean) & { errors?: { instancePath: string; keyword: string; params: Record<string, unknown> }[] | null };

interface SchemaScript {
  generateConfigSchema: () => Record<string, unknown>;
  schemaFiles: (schema?: Record<string, unknown>) => Record<string, string>;
}
const script = (): Promise<SchemaScript> => import(/* @vite-ignore */ join(PKG, 'scripts/config-schema.mjs')) as Promise<SchemaScript>;

const ajv = () => {
  const a = new Ajv2020({ allErrors: true, strict: true, strictTypes: false, strictTuples: false });
  a.addKeyword('x-postext-configVersion');
  return a;
};

describe('the configuration schema (#2428)', () => {
  it('is what the types give today: the committed files are a fresh generation', async () => {
    const { generateConfigSchema, schemaFiles } = await script();
    const fresh = generateConfigSchema();
    expect(fresh).toEqual(CONFIG_SCHEMA);
    for (const [path, text] of Object.entries(schemaFiles(fresh))) {
      expect(readFileSync(path, 'utf8'), `${path} is out of date: run node packages/postext/scripts/config-schema.mjs`).toBe(text);
    }
  }, 60_000);

  it('is stamped with the bundle format\'s configVersion and served at its address', () => {
    expect(CONFIG_SCHEMA_VERSION).toBe(CONFIG_VERSION);
    expect(CONFIG_SCHEMA['x-postext-configVersion']).toBe(CONFIG_VERSION);
    expect(CONFIG_SCHEMA.$id).toBe(configSchemaUrl(CONFIG_VERSION));
    expect(configSchemaUrl()).toBe('https://postext.dev/schemas/postext-config.schema.json');
  });

  it('is valid JSON Schema draft 2020-12', () => {
    const a = ajv();
    expect(CONFIG_SCHEMA.$schema).toBe('https://json-schema.org/draft/2020-12/schema');
    expect(a.validateSchema(CONFIG_SCHEMA), JSON.stringify(a.errors)).toBe(true);
    expect(() => a.compile(CONFIG_SCHEMA)).not.toThrow();
  });

  const validate = ajv().compile(CONFIG_SCHEMA);
  const errors = (config: unknown) => (validate(config) ? [] : (validate.errors ?? []).map((e) => `${e.instancePath} ${e.keyword}`));

  it('takes a hand-written configuration, $schema included', () => {
    const config = {
      $schema: configSchemaUrl(),
      page: { sizePreset: '17x24', margins: { top: { value: 2, unit: 'cm' } } },
      bodyText: { fontFamily: 'EB Garamond', fontSize: { value: 10.5, unit: 'pt' }, color: { hex: '#222222', model: 'hex' } },
      codeStyle: { fontFamily: 'JetBrains Mono' },
      diagrams: {
        theme: 'ink',
        font: { family: 'body', size: { value: 0.85, unit: 'em' } },
        node: { fill: 'none', stroke: { hex: '#1f3a5f', model: 'hex' }, textColor: { hex: '#1f3a5f', model: 'hex' } },
        classes: [{ id: 'neutral', node: { fill: { hex: '#eeeeee', model: 'hex' }, dash: true } }],
      },
      diagramThemes: [{ id: 'house', extends: 'book', edge: { routing: 'spline' } }],
      header: { elements: [{ kind: 'text', id: 'folio', content: '{pageNumber}' }] },
      locale: 'es',
      calloutStyles: [{ id: 'note', title: 'Nota' }],
    };
    expect(errors(config)).toEqual([]);
  });

  it('refuses the slips #2427 reports: an object map for a list, a misplaced key, a wrong type', () => {
    expect(errors({ diagrams: { classes: { neutral: { node: {} } } } })).toContain('/diagrams/classes type');
    expect(errors({ diagrams: { fontFamily: 'Inter' } })).toContain('/diagrams additionalProperties');
    expect(errors({ diagrams: { classes: [{ id: 'a', fill: { hex: '#fff', model: 'hex' } }] } })).toContain('/diagrams/classes/0 additionalProperties');
    expect(errors({ code: { fontFamily: 'Mono' } })).toContain(' additionalProperties');
    expect(errors({ page: { dpi: '300' } })).toContain('/page/dpi type');
    expect(errors({ direction: 'sideways' })).toContain('/direction enum');
    expect(errors({ bodyText: { fontSize: { value: 10 } } })).toContain('/bodyText/fontSize required');
  });

  it('describes each field with its documentation', () => {
    const defs = CONFIG_SCHEMA.$defs as Record<string, { properties?: Record<string, { description?: string }> }>;
    expect(defs.DiagramFontConfig!.properties!.family!.description).toMatch(/body/);
    expect((CONFIG_SCHEMA.properties as Record<string, { description?: string }>).codeStyle!.description).toMatch(/Code listings/);
  });
});

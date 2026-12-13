import { describe, expect, it } from 'vitest';
import { exportDocx } from '../semantic/fixtures/harness.js';
import { applyDocxEdits, rebuildExportMap } from './index.js';
import { editPart } from './googleDocs.test-helper.js';

// #2010: a listing's callout markers in Word are generated "(1)" runs at
// the line ends; the code keeps its marker in the Markdown.
const MD = '```js {callouts}\nconst a = 1; // <1>\nconst b = 2;\n```\n\n1. One.\n';
const target = { chapters: [{ id: 'ch1', title: 'Chapter 1', markdown: MD }], resources: [] };

describe('code callouts in the Word export (#2010)', () => {
  it('writes the marker as (1) after the line, not inside the code', async () => {
    const e = await exportDocx([MD], { config: {} as never });
    expect(e.doc).toContain('(1)');
    expect(e.doc).not.toContain('&lt;1&gt;');
  });

  it('brings an edited marked line back with its marker', async () => {
    const e = await exportDocx([MD], { config: {} as never });
    const bytes = editPart(e.bytes, 'word/document.xml', (xml) => xml.replace('const a = 1;', 'const a = 10;'));
    const rebuilt = await rebuildExportMap(bytes, { ...target, config: {} as never });
    const r = applyDocxEdits(bytes, target, rebuilt ? { rebuilt } : {});
    expect(r.chapters[0]!.markdown).toBe(MD.replace('const a = 1; // <1>', 'const a = 10; // <1>'));
  });
});

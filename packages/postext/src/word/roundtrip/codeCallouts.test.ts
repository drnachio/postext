import { describe, expect, it } from 'vitest';
import { exportDocx } from '../semantic/fixtures/harness.js';
import { applyDocxEdits, rebuildExportMap } from './index.js';
import { editPart } from './googleDocs.test-helper.js';

// #2010: a listing's callout markers in Word are generated runs at
// the line ends; the code keeps its marker in the Markdown.
const MD = '```js {callouts}\nconst a = 1; // <1>\nconst b = 2;\n```\n\n1. One.\n';
const target = { chapters: [{ id: 'ch1', title: 'Chapter 1', markdown: MD }], resources: [] };

describe('code callouts in the Word export (#2010)', () => {
  it('writes the configured marker after the line, outside the code', async () => {
    const e = await exportDocx([MD], { config: {} as never });
    // 1.x always substituted parentheses. Rust applies the code style's
    // configured negative circled digit, as the printed page does.
    const marker = e.map.engine.startsWith('postext-native-word-') ? '❶' : '(1)';
    expect(e.doc).toContain(marker);
    expect(e.map.fragments.find(f => f.text.trim() === marker)?.role).toBe('code:callout');
    expect(e.doc).not.toContain('&lt;1&gt;');
  });

  it('brings an edited marked line back with its marker', async () => {
    const e = await exportDocx([MD], { config: {} as never });
    const bytes = editPart(e.bytes, 'word/document.xml', (xml) => {
      // Syntax highlighting can put the number in its own text run.
      return xml.includes('const a = 1;')
        ? xml.replace('const a = 1;', 'const a = 10;')
        : xml.replace('>1</w:t>', '>10</w:t>');
    });
    const rebuilt = await rebuildExportMap(bytes, { ...target, config: {} as never });
    const r = applyDocxEdits(bytes, target, rebuilt ? { rebuilt } : {});
    expect(r.chapters[0]!.markdown).toBe(MD.replace('const a = 1; // <1>', 'const a = 10; // <1>'));
  });
});

// Resolves with 1.x the configurations that `effective.py` reads the table
// of defaults from. `bun effective.ts OUT.json [CASES.json]`: with the
// stored chapters, also the configuration of one chapter in six.
(globalThis as any).OffscreenCanvas = class {
  getContext() {
    const box = { actualBoundingBoxAscent: 8, actualBoundingBoxDescent: 2, fontBoundingBoxAscent: 10, fontBoundingBoxDescent: 3, actualBoundingBoxLeft: 0, actualBoundingBoxRight: 8 };
    return { font: '', measureText: (t: string) => ({ width: t.length * 8, ...box }) };
  }
};
import { readFileSync, writeFileSync } from 'node:fs';
import { effectiveConfig } from '../../../packages/postext/src/schema/effective';

const effective = (config: unknown, options = {}): any => effectiveConfig(config as any, options);
const [target, cases] = process.argv.slice(2);
if (cases) {
  const out = [{ key: 'empty', config: {}, effective: effective({}) }];
  const seen = new Set<string>();
  for (const [i, { key, config, resources }] of JSON.parse(readFileSync(cases, 'utf8')).cases.entries()) {
    const text = JSON.stringify(config);
    if (i % 6 || seen.has(text)) continue;
    seen.add(text);
    out.push({ key, config, effective: effective(config, { locale: config.locale ?? 'en', resources }) });
  }
  writeFileSync(target!, JSON.stringify(out));
  process.exit();
}

const lists = ['tableStyles', 'scoreStyles', 'paragraphStyles', 'calloutStyles', 'chipStyles', 'markStyles', 'characterStyles', 'headingStyles', 'labelStyles', 'frameLooks', 'exerciseStyles', 'resourceTypes', 'pageTemplates'];
const entries = Object.fromEntries(lists.map((list) => [list, [{ id: 'zz', name: 'ZZ' }]]));
const pt = (value: number) => ({ value, unit: 'pt' });
const hex = (hex: string) => ({ hex, model: 'hex' });
const alt = {
  page: { margins: { top: pt(91), bottom: pt(92), left: pt(93), right: pt(94) } },
  bodyText: { fontFamily: 'Zfont', fontSize: pt(17), lineHeight: pt(23), fontWeight: 510, boldFontWeight: 810, color: hex('#123456'), boldColor: hex('#223344'), textAlign: 'right', firstLineIndent: pt(31), maxLetterSpacing: 0.07 },
  colorPalette: [{ id: 'main-color', name: 'Main', value: hex('#654321') }],
  headings: { fontFamily: 'Hfont', fontWeight: 650, color: hex('#abcdef'), lineHeight: { value: 1.9, unit: 'em' }, textAlign: 'center' },
};
const out: any = { empty: effective({}), alt: effective(alt), entries: effective(entries), entriesAlt: effective({ ...alt, ...entries }), elements: {}, languages: {} };

const placement = { anchor: { to: 'container', edge: 'top' } };
for (const kind of ['text', 'rule', 'box', 'image', 'path', 'connector']) {
  const element = { kind, id: 'zz', placement, from: placement, to: placement, text: 'x', content: 'x', template: 'x', src: 'x', resourceId: 'x', d: 'M0 0' };
  out.elements[kind] = effective({ header: { elements: [element] } }).header.elements[0];
}
const label = effective({ calloutStyles: [{ id: 'a', label: { icon: {}, rule: {} } }] });
out.label = label.calloutStyles[0].label;
const types = JSON.parse(readFileSync(new URL('../../crates/engine/data/resource-types.json', import.meta.url), 'utf8'));
for (const locale of Object.keys(types)) if (locale !== 'colorPalette') out.languages[locale] = effective({ locale });
writeFileSync(target!, JSON.stringify(out));

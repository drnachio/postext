// Settings of versions, print editions, covers and conformance with parts
// that do not read, and what 1.x says about them. Run from the repository
// root:
//   bun rust/migration/config/notice-cases.ts > rust/migration/config/notice-cases.json
import { collectProductionWarnings } from '../../../packages/postext/src/checks/configWarnings/production.ts';
import { collectCoverWarnings } from '../../../packages/postext/src/checks/configWarnings/cover.ts';
import { collectConformanceWarnings } from '../../../packages/postext/src/checks/configWarnings/conformance.ts';
import { collectConditionConfigWarnings } from '../../../packages/postext/src/conditions/index.ts';

const base = {
  conditions: {
    axes: { audience: { values: ['student', 'teacher'], default: 'teacher' }, region: { values: ['eu', 'us'] } },
    variants: { one: { audience: 'student', region: 'eu' }, two: { audience: 'teacher', output: 'html' } },
    active: 'one', output: 'pdf',
  },
  variables: { price: { $by: 'region', eu: '1', $default: '2' }, name: 'Ada', only: { $by: 'audience', student: 'x' } },
  toc: { title: '{var.name} {var.price}' },
  production: {
    versions: [
      { id: 'soft', name: 'Soft', binding: 'perfect', isbn: '978-0-306-40615-7', isbnAddOn: '51995', flaps: true, spineOverride: 9, barcodeBy: 'book', overrides: { bleed: 3, boardSetback: -1 }, spineText: { direction: 'topToBottom', minSpine: 5, minPages: 80 } },
      { id: 'hard', binding: { id: 'own', style: 'caseFlat', printer: 'A', accepts: { trim: { min: { width: 1, height: 2 } }, spine: { max: 40 }, pages: { min: 24 } }, signature: 16, spineTable: [{ upToPages: 100, mm: 6 }], barcodeBox: { width: 1, height: 2, fromSpine: 3, fromFoot: 4 }, listing: { platform: 'x', bannedTerms: ['a'], keywords: { max: 7 }, description: { maxChars: 4000, tags: ['b'] } }, measures: { bleed: 3, board: [{ mm: 2, upTo: { width: 1, height: 1 } }, { mm: 3 }], flapWidth: { ratio: 0.5, of: 'width', min: 1 } }, spineText: { minPages: 1 } }, caseMaterial: 'cloth', workIsbn: '0-306-40615-2' },
    ],
    bindings: [{ id: 'b', style: 'perfect', name: 'B' }],
    papers: [{ id: 'p', name: 'P', grammage: 90, bulk: 1.2, supplier: 'S', shade: 'cream' }],
    collection: { name: 'C', isbn: '9780306406157', catalogue: [{ id: 'v1', title: 'One', resource: 'a' }, { id: 'v2', title: 'Two' }], volume: 'v1' },
  },
  cover: {
    background: { hex: '#112233' }, verticalAlign: 'top', mirrorMargin: 4, barcodeMagnification: 1,
    zones: { front: { hex: '#ffffff' }, spine: { hex: '#00000080' } },
    elements: [{ id: 'a', zone: 'front', kind: 'box', color: { hex: '#abcdef' } }, { id: 'c', zone: 'back', kind: 'catalogue', columns: 2, first: 1, last: 3, gap: 2 }],
    effects: [{ id: 'e', zone: 'spine' }], logos: [{ id: 'l', zone: 'spine', kind: 'image' }],
    finishes: [{ id: 'f', process: 'foil', ink: { hex: '#000000', model: 'spot', spot: { name: 'Gold' } }, shape: { element: 'a' } }, { id: 'g', process: 'emboss' }],
    textBoxes: [{ name: 'one', rect: { x: 1, y: 2, width: 3, height: 40 }, rotate: 90, next: 'two', anchor: { to: 'front', edge: 'top', x: 1, y: 2 } }, { name: 'two', verticalAlign: 'middle', maxHeight: 60, rect: { height: 50 }, anchor: { to: 'one', edge: 'below' }, fit: { shrinkText: true, minScale: 0.8 } }],
    barcode: { zone: 'back', edge: 'bottom-left', x: 1, y: 2 },
    sheets: { case: { background: { hex: '#000000' } }, jacket: { elements: [{ id: 'j', zone: 'front' }] } },
  },
  pdfGeneration: { conformance: ['pdfa-2a', 'pdfua-1'], accessible: true, archive: { attach: ['source'] }, formulaMathML: 'none' },
  print: { standard: 'none' },
};

const LIMIT = 250;
let seed = 20261225;
const next = (n: number) => {
  seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
  return (seed >>> 8) % n;
};
const VALUES: unknown[] = ['', 'x', 'back', 'two', 'student', 'pdfa-4', '{var.gone}', '{{var.gone}}', 0, -2, 0.5, 3, 90, true, false, null, [], {}, [1, 'x'], { id: 'own' }, { hex: '#12' }, { max: 1 }];
const TARGETS = ['pdfa-1b', 'pdfa-2a', 'pdfa-3u', 'pdfa-4', 'pdfa-4f', 'pdfa-1u', 'pdfa-4a', 'pdfua-1', 'pdfua-2', 'x', 7];
type Node = Record<string, unknown>;

/** Change one place of a tree: another value, a new key, or nothing there. */
function change(node: Node): void {
  const keys = Object.keys(node);
  if (keys.length === 0) return;
  const key = keys[next(keys.length)]!;
  const inner = node[key];
  if (inner && typeof inner === 'object' && next(6)) return change(inner as Node);
  const how = next(10);
  if (how < 6) node[key] = structuredClone(VALUES[next(VALUES.length)]);
  else if (how === 6 && !Array.isArray(node)) node[`${key}x`] = inner;
  else if (how === 7 && Array.isArray(node)) node.push(structuredClone(inner));
  else if (!Array.isArray(node)) delete node[key];
}

const cases = [];
for (let i = 0; i < 20 * LIMIT && cases.length < LIMIT; i++) {
  const config = structuredClone(base) as unknown as Node;
  const section = ['conditions', 'production', 'cover', 'pdfGeneration', 'production', 'cover', 'variables'][next(7)]!;
  for (const key of Object.keys(config)) if (key !== section && !(section === 'variables' && key === 'conditions') && !(section === 'conditions' && key === 'variables') && key !== 'toc') delete config[key];
  for (let n = 1 + next(4); n > 0; n--) change({ [section]: config[section] } as Node);
  if (section === 'pdfGeneration') {
    config.pdfGeneration = { conformance: Array.from({ length: 1 + next(3) }, () => TARGETS[next(TARGETS.length)]), ...(next(3) ? {} : { accessible: false }), ...(next(3) ? {} : { archive: { attach: ['a', 'b'] } }), ...(next(2) ? {} : { formulaMathML: ['auto', 'associated', 'structure'][next(3)] }) };
    config.print = { standard: ['none', 'x4', undefined][next(3)] };
  }
  try {
    const notices = [collectProductionWarnings, collectCoverWarnings, collectConditionConfigWarnings, collectConformanceWarnings].flatMap((read) => read(config as never));
    // A variant that is no list of values is read in another way, and the
    // report says so with other words.
    const variants = Object.values((config.conditions as Node | undefined)?.variants ?? {});
    const plain = variants.every((v) => v && typeof v === 'object' && Object.values(v).every((x) => typeof x === 'string'));
    if (notices.length > 0 && plain) cases.push({ config, notices });
  } catch {
    // 1.x cannot read these settings at all.
  }
}
console.log(JSON.stringify(cases));

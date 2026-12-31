// A book's versions as InDesign conditional text, its variables as text
// variables (#1985): conditions per axis value in the axis's colour, the
// text each holds marked with them, condition sets per variant.

import { describe, expect, it } from 'vitest';
import { strFromU8, unzipSync } from 'fflate';
import { applyConditions, resolveConditionsConfig, type PostextConfig } from 'postext';
import { idmlToPostext } from '../import/index.js';
import { build, config } from '../testing/kit.test-helper.js';
import { children, descendants, parseXml, str as attr } from '../xml/read.js';
import { idmlDocument, idmlLayoutConfig, type IdmlOptions } from './index.js';

export const CONDITIONS_MD = [
  '# Lantern',
  '',
  'Call :when[900 123 456]{region=eu}:when[1-800-555-0100]{region=us} for help with :var{product}.',
  '',
  ':::when{audience=teacher}',
  'Start with the diagram before the definition.',
  ':::',
  ':::otherwise',
  'Try the exercise before you read on.',
  ':::',
  '',
  ':::when{audience=teacher and region=us}',
  'Grade the answers with the state rubric.',
  ':::',
  '',
  'Everyone reads this line.',
  '',
].join('\n');

export const CONDITIONS_CONFIG = config({
  conditions: {
    axes: {
      audience: { values: ['student', 'teacher'], label: 'Audience', labels: { student: 'Student', teacher: 'Teacher' }, color: '#c0392b' },
      region: { values: ['eu', 'us'], label: 'Region' },
    },
    variants: { 'student-eu': { audience: 'student', region: 'eu' }, 'teacher-us': { audience: 'teacher', region: 'us' } },
    active: 'student-eu',
  },
  variables: { product: 'Lantern' },
} as unknown as Partial<PostextConfig>);

type Files = Record<string, Uint8Array>;

/** The package of the book, checked as InDesign opens one: every part the
 *  map names there and well formed, ids unique. */
export function conditionsIdml(cfg: PostextConfig, opts: Partial<IdmlOptions> = {}, md = CONDITIONS_MD): Files {
  const { bytes } = idmlDocument({ docs: [build(md, cfg)], sources: [md], text: 'frames', ...opts });
  expect(strFromU8(bytes.subarray(30, 38))).toBe('mimetype');
  const f = unzipSync(bytes);
  const map = strFromU8(f['designmap.xml']!);
  for (const src of [...map.matchAll(/src="([^"]+)"/g)].map((m) => m[1]!)) expect(f[src], src).toBeDefined();
  const raw = Object.entries(f).filter(([p]) => p.endsWith('.xml')).map(([p, d]) => [p, strFromU8(d)] as const);
  for (const [path, source] of raw) expect(() => parseXml(source), path).not.toThrow();
  const selfs = raw.flatMap(([, source]) => [...source.matchAll(/ Self="([^"]+)"/g)].map((m) => m[1]!));
  expect(selfs.filter((s, i) => selfs.indexOf(s) !== i)).toEqual([]);
  return f;
}

const stories = (f: Files) => Object.keys(f).filter((p) => p.startsWith('Stories/')).map((p) => strFromU8(f[p]!)).join('');

/** The words of every range with `conditions` applied. */
function wordsUnder(f: Files, conditions: string): string {
  const doc = parseXml(`<x>${stories(f).replace(/<\?xml[^>]*\?>/g, '').replace(/<\/?idPkg:Story[^>]*>/g, '')}</x>`);
  return descendants(doc, 'CharacterStyleRange')
    .filter((r) => attr(r, 'AppliedConditions') === conditions)
    .map((r) => children(r, 'Content').map((c) => c.children.map((t) => (typeof t === 'string' ? t : '')).join('')).join(''))
    .join(' ');
}

describe('conditional text', () => {
  const f = conditionsIdml(idmlLayoutConfig(CONDITIONS_CONFIG));
  const map = parseXml(strFromU8(f['designmap.xml']!));

  it('makes a condition of each axis value, in the axis colour, shown as the active version is', () => {
    const conditions = children(map, 'Condition');
    const names = conditions.map((c) => attr(c, 'Name'));
    expect(names).toEqual(expect.arrayContaining(['Region: eu', 'Region: us', 'Audience: Teacher', 'Audience: Student']));
    const teacher = conditions.find((c) => attr(c, 'Name') === 'Audience: Teacher')!;
    expect(attr(teacher, 'Visible')).toBe('false');
    expect(attr(conditions.find((c) => attr(c, 'Name') === 'Region: eu')!, 'Visible')).toBe('true');
    const rgb = descendants(teacher, 'IndicatorColor')[0]!.children.filter((c) => typeof c !== 'string').map((c) => (c as { children: string[] }).children.join(''));
    expect(rgb).toEqual(['192', '57', '43']);
    const label = descendants(teacher, 'KeyValuePair').map((k) => `${attr(k, 'Key')}=${attr(k, 'Value')}`);
    expect(label).toEqual(['postext:axis=audience', 'postext:value=teacher']);
  });

  it('gives a condition on two axes one condition of its own', () => {
    const both = children(map, 'Condition').find((c) => attr(c, 'Name') === 'audience=teacher and region=us')!;
    expect(both).toBeDefined();
    expect(attr(both, 'Visible')).toBe('false');
    expect(wordsUnder(f, 'Condition/audience=teacher%20and%20region=us')).toContain('rubric');
  });

  it('marks each phrase and block with the conditions it is shown under', () => {
    expect(wordsUnder(f, 'Condition/Region%253a%20eu')).toContain('900 123 456');
    expect(wordsUnder(f, 'Condition/Region%253a%20us')).toContain('1-800-555-0100');
    expect(wordsUnder(f, 'Condition/Audience%253a%20Teacher')).toContain('diagram');
    expect(wordsUnder(f, 'Condition/Audience%253a%20Student')).toContain('exercise');
    // Text every version shows carries none.
    expect(stories(f)).toMatch(/Everyone/);
    expect(wordsUnder(f, 'Condition/Audience%253a%20Teacher')).not.toContain('Everyone');
  });

  it('keeps the text the active version leaves out hidden, its paragraph return with it', () => {
    const all = stories(f);
    expect(all).toMatch(/<HiddenText><ParagraphStyleRange [^>]+><CharacterStyleRange [^>]*AppliedConditions="Condition\/Region%253a%20us"/);
    expect(all).not.toMatch(/<HiddenText>(?:(?!<\/HiddenText>).)*AppliedConditions="Condition\/Region%253a%20eu"/s);
    // In a thread, a paragraph all of whose text is hidden ends hidden.
    const thread = stories(conditionsIdml(idmlLayoutConfig(CONDITIONS_CONFIG), { text: 'thread' }));
    expect(thread).toMatch(/<HiddenText><ParagraphStyleRange [^>]+><CharacterStyleRange [^>]*AppliedConditions="Condition\/Audience%253a%20Teacher"[^>]*><Br\/><\/CharacterStyleRange><\/ParagraphStyleRange><\/HiddenText>/);
    // One with some conditional words ends in a range of none.
    expect(thread).toMatch(/Condition\/Region%253a%20us"[^>]*>(?:(?!<Br\/>).)*?<CharacterStyleRange AppliedCharacterStyle="CharacterStyle\/\$ID\/\[No character style\]"><Br\/>/s);
  });

  it('writes a condition set per variant and makes the active one current', () => {
    const sets = children(map, 'ConditionSet');
    expect(sets.map((s) => attr(s, 'Name'))).toEqual(['student-eu', 'teacher-us']);
    const pairs = (name: string) => {
      const set = sets.find((s) => attr(s, 'Name') === name)!;
      return Object.fromEntries(descendants(set, 'ListItem').filter((l) => attr(l, 'type') === 'list').map((l) => {
        const [c, v] = children(l, 'ListItem').map((x) => x.children.join(''));
        return [c, v];
      }));
    };
    expect(pairs('teacher-us')).toMatchObject({ 'Condition/Audience%3a Teacher': 'true', 'Condition/Region%3a us': 'true', 'Condition/Region%3a eu': 'false', 'Condition/audience=teacher and region=us': 'true' });
    expect(pairs('student-eu')).toMatchObject({ 'Condition/Audience%3a Teacher': 'false', 'Condition/Audience%3a Student': 'true', 'Condition/audience=teacher and region=us': 'false' });
    expect(attr(children(map, 'ConditionalTextPreference')[0]!, 'ActiveConditionSet')).toBe('ConditionSet/student-eu');
  });

  it('prints a variable as an InDesign text variable', () => {
    const variable = children(map, 'TextVariable').find((v) => attr(v, 'Name') === 'product')!;
    expect(attr(variable, 'VariableType')).toBe('CustomTextType');
    expect(attr(children(variable, 'CustomTextVariablePreference')[0]!, 'Contents')).toBe('Lantern');
    expect(stories(f)).toMatch(/<TextVariableInstance [^>]*Name="product" ResultText="Lantern" AssociatedTextVariable="dTextVariablenproduct"\/>/);
  });
});

describe('the active version only', () => {
  const f = conditionsIdml(idmlLayoutConfig(CONDITIONS_CONFIG, 'active'));
  const map = strFromU8(f['designmap.xml']!);

  it('writes what the PDF prints and no condition', () => {
    expect(map).not.toContain('<Condition ');
    expect(stories(f)).not.toContain('diagram');
    expect(stories(f)).not.toContain('AppliedConditions');
    expect(stories(f)).toContain('exercise');
  });

  it('still makes the variables text variables', () => {
    expect(map).toContain('VariableType="CustomTextType"');
  });

  it('writes no condition or variable without the Markdown', () => {
    const { bytes } = idmlDocument({ docs: [build(CONDITIONS_MD, idmlLayoutConfig(CONDITIONS_CONFIG))], text: 'frames' });
    const files = unzipSync(bytes);
    expect(strFromU8(files['designmap.xml']!)).not.toMatch(/<Condition |CustomTextType/);
  });
});

describe('kept lines and threads', () => {
  it('marks the lines of a thread and of reflowed paragraphs', () => {
    for (const opts of [{ text: 'thread' as const }, { lineBreaks: 'reflow' as const }]) {
      const f = conditionsIdml(idmlLayoutConfig(CONDITIONS_CONFIG), opts);
      expect(wordsUnder(f, 'Condition/Audience%253a%20Teacher')).toContain('diagram');
      expect(wordsUnder(f, 'Condition/Region%253a%20us')).toContain('1-800-555-0100');
    }
  });

  it('warns that a variable which follows an axis is set as text', () => {
    const found: string[] = [];
    const cfg = { ...CONDITIONS_CONFIG, variables: { product: { $by: 'region', eu: 'Lantern EU', us: 'Lantern US' } } } as unknown as PostextConfig;
    const f = conditionsIdml(idmlLayoutConfig(cfg), { onWarning: (w) => found.push(w.code) });
    expect(found).toContain('variable.byAxis');
    expect(stories(f)).not.toContain('TextVariableInstance');
  });
});

// Postext → IDML → Postext: the versions come back as the book's.
describe('export → import', () => {
  for (const text of ['frames', 'thread'] as const) {
    describe(`with the text in ${text}`, () => {
      const { bytes } = idmlDocument({ docs: [build(CONDITIONS_MD, idmlLayoutConfig(CONDITIONS_CONFIG))], sources: [CONDITIONS_MD], text });
      const result = idmlToPostext(bytes, { layout: 'flow' });
      const md = result.chapters.map((c) => c.markdown).join('\n\n');

      it('reads the axes, their labels, the variants and the active one back', () => {
        const c = result.config.conditions!;
        // Every value comes back, used in the text or not, in its order.
        expect(c.axes).toEqual({
          audience: { values: ['student', 'teacher'], label: 'Audience', labels: { student: 'Student', teacher: 'Teacher' } },
          region: { values: ['eu', 'us'], label: 'Region' },
        });
        expect(c.variants).toEqual({ 'student-eu': { audience: 'student', region: 'eu' }, 'teacher-us': { audience: 'teacher', region: 'us' } });
        expect(c.active).toBe('student-eu');
        expect(result.config.variables).toEqual({ product: 'Lantern' });
      });

      it('marks phrases with :when and whole paragraphs with :::when', () => {
        expect(md).toContain(':when[900 123 456]{region=eu}');
        expect(md).toContain(':when[1-800-555-0100]{region=us}');
        expect(md).toMatch(/:::when\{audience=teacher\}\nStart with the diagram before the definition\.\n:::/);
        expect(md).toMatch(/:::when\{audience=student\}\nTry the exercise/);
        expect(md).toMatch(/:::when\{audience=teacher and region=us\}\nGrade the answers/);
        expect(md).toContain(':var{product}');
        expect(md).not.toMatch(/:::when\{[^}]*\}\nEveryone/);
      });

      it('prints each version as the source does', () => {
        const words = (source: string, variant: string, cfg: PostextConfig) => {
          const rc = resolveConditionsConfig({ ...cfg.conditions, active: variant }, cfg.variables);
          return (applyConditions(source, rc)?.text ?? source).replace(/:::\S*|#+ /g, '').replace(/\\\n/g, ' ').split(/\s+/).filter((w) => /\w/.test(w)).join(' ');
        };
        for (const variant of ['student-eu', 'teacher-us']) {
          const before = words(CONDITIONS_MD, variant, CONDITIONS_CONFIG);
          const after = words(md, variant, result.config);
          expect(after, variant).toBe(before);
        }
      });
    });
  }
});

// Check the advances that a default-language comparison cannot explain.
// Use HarfBuzz directly, outside both Postext implementations. The two
// remaining digits in a vertical number form an upright cell (one em).
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-6, a + ' != ' + b);
const widthChecks = new Map();

// Korean horizontal bars are a pair of shared marks. They can now
// occupy a separate segment without becoming a Japanese dash rule.
export function checkBars(before, after, family) {
  // Compare the public wire fields. The 1.x JS object also includes
  // optional bold and italic keys with value undefined.
  const expected = JSON.parse(JSON.stringify(before));
  const text = '그래――그리고';
  const kr = family === 'Noto Serif KR';
  assert.ok(kr || family === 'EB Garamond');
  const parts = ['그래', '――', '그리고'];
  const widths = kr ? [38.64, 40, 57.96] : [20, 80, 30];
  if (kr) {
    const face = join(process.env.POSTEXT_NAMED_FONTS, 'public/noto-serif-kr/400-normal.ttf');
    for (const [i, part] of [...parts, text].entries()) {
      const glyphs = JSON.parse(execFileSync('hb-shape', [
        '-O', 'json', '--font-size=20000', '--no-glyph-names', '--language=ko', face, part,
      ], { encoding: 'utf8' }));
      assert.ok(glyphs.length && glyphs.every(g => g.g > 0));
      near(glyphs.reduce((sum, g) => sum + g.ax, 0) / 1000, widths[i] ?? 136.6);
    }
  }
  assert.equal(expected.lines.length, 1);
  const [line] = expected.lines;
  assert.equal(line.text, text);
  assert.deepEqual(line.segments, [{ kind: 'text', text, width: line.bbox.width }]);
  near(line.bbox.width, widths.reduce((a, b) => a + b));
  assert.equal(after.lines[0].segments.length, 3);
  line.segments = parts.map((text, i) => {
    const { width } = after.lines[0].segments[i];
    near(width, widths[i]);
    return { kind: 'text', text, width };
  });
  assert.deepEqual(JSON.parse(JSON.stringify(after)), expected);
}

// Rebuild the answer from the recorded 1.x result. Only the advances
// of these four runs and the widths of their lines may change (#2869).
export function koreanAdvances(before, tracking) {
  const expected = structuredClone(before);
  const face = join(process.env.POSTEXT_NAMED_FONTS, 'public/noto-serif-kr/400-normal.ttf');
  const marks = new Map([
    ['“안녕하세요”', [90.896, 92.160]], ['김철수·', [51.600, 51.664]],
    ['걸었다—', [60.608, 63.824]], ['정말로.', [51.600, 51.664]],
  ]);
  for (const line of expected.lines) {
    for (const part of line.segments) {
      if (!marks.has(part.text)) continue;
      const [old, corrected] = marks.get(part.text);
      marks.delete(part.text);
      for (const [language, px] of [['en', old], ['ko', corrected]]) {
        const key = JSON.stringify([face, part.text, language]);
        if (!widthChecks.has(key)) {
          const glyphs = JSON.parse(execFileSync('hb-shape', [
            '-O', 'json', '--font-size=16000', '--no-glyph-names',
            '--language=' + language, face, part.text,
          ], { encoding: 'utf8' }));
          assert.ok(glyphs.length && glyphs.every(g => g.g > 0));
          widthChecks.set(key, glyphs.reduce((sum, g) => sum + g.ax, 0) / 1000);
        }
        near(widthChecks.get(key), px);
      }
      near(part.width, old + tracking * part.text.length);
      part.width += corrected - old;
      line.bbox.width += corrected - old;
    }
  }
  assert.equal(marks.size, 0);
  return expected;
}

function advance(s, px) {
  const { text, runs, scriptContext } = s;
  const family = runs ? 'noto-naskh-arabic' : 'noto-serif-jp';
  const face = weight => join(process.env.POSTEXT_NAMED_FONTS, family, weight + '-normal.ttf');
  const key = JSON.stringify([text, runs, scriptContext, !!s.bold, px]);
  if (widthChecks.has(key)) return widthChecks.get(key);
  // All examples here are BMP. hb-shape's cluster indices count Unicode
  // characters. Keep the whole word for both calls to preserve joining.
  assert.equal(Array.from(text).length, text.length);
  const bold = (runs ?? [s]).flatMap(r => Array(r.text.length).fill(!!r.bold));
  assert.equal(bold.length, text.length);
  let units = 0;
  let glyphs = 0;
  for (const weight of new Set(bold.map(b => b ? 700 : 400))) {
    const data = execFileSync('hb-shape', [
      '-O', 'json', '--font-size=' + px * 1000, '--no-glyph-names',
      ...(scriptContext ? ['--script=' + scriptContext] : []), face(weight), text,
    ], { encoding: 'utf8' });
    for (const g of JSON.parse(data)) {
      assert.ok(g.g > 0 && g.cl >= 0 && g.cl < bold.length, text);
      if (bold[g.cl] === (weight === 700)) {
        units += g.ax;
        glyphs++;
      }
    }
  }
  assert.ok(glyphs);
  widthChecks.set(key, units / 1000);
  return units / 1000;
}

function upright(after, px, region) {
  const line = start => after.lines.find(l => l.text.startsWith(start));
  const tail = line('99）');
  // The vertical composition expands the space after a one-em cell by
  // up to half an em. The mainland line consumes its entire width already.
  const full = region === 'mainland';
  assert.equal(tail.text, full ? '99）《“。」】》' : '99）');
  for (const item of [line('9將'), tail]) {
    const expected = full && item === tail ? px : px * 1.5;
    near(item.segments[0].width, expected);
    near(item.segments.reduce((sum, s) => sum + s.width, 0), item.bbox.width);
  }
  near(tail.bbox.width, full ? 5 * px : 2 * px);
}


// Segmentation alone is not evidence that the glyphs stayed in place.
// Check all shared pen positions and all attributes on the same text.
// Some justified lines hide a corrected Latin advance in their tracking.
function pen(line) {
  let text = '';
  let width = 0;
  const stops = new Map();
  const chars = [];
  for (const { text: part, width: w, ...attributes } of line.segments ?? []) {
    text += part;
    width += w;
    stops.set(text.length, width);
    for (const char of part) chars.push({ char, ...attributes });
  }
  return { text, width, stops, chars };
}

function checkRuns(before, after, counters) {
  assert.equal(before.lines.length, after.lines.length);
  for (const [i, line] of after.lines.entries()) {
    const a = pen(before.lines[i]);
    const b = pen(line);
    assert.equal(a.text, b.text);
    near(a.width, b.width);
    const moved = [...b.stops].some(([k, v]) => a.stops.has(k) && Math.abs(a.stops.get(k) - v) > 1e-6);
    for (const [j, char] of b.chars.entries()) {
      const was = a.chars[j];
      for (const k of Object.keys({ ...was, ...char })) {
        if (char[k] === was[k] || Math.abs(char[k] - was[k]) < 1e-6) continue;
        if (moved && ['tracking', 'inkOffset'].includes(k)) continue;
        assert.equal(was[k], undefined);
        if (k === 'level') {
          assert.deepEqual([char.char, char.inserted, char.level], ['x', true, 2]);
          counters.level++;
        } else {
          assert.deepEqual([k, char.char, char[k]], ['scriptContext', '·', 'Latn']);
          counters.script++;
        }
      }
    }
    if (!moved) continue;
    const parts = line.segments;
    const index = parts.findIndex(r => ['l·l25℃§', 'l·l25℃§3', '25℃iPhone', 'Phone', '9', '99'].includes(r.text));
    assert.ok(index >= 0);
    const r = parts[index];
    near(b.width, line.bbox.width);
    if (/^9+$/.test(r.text)) {
      near(r.width, 16);
      counters.upright++;
    } else {
      const pair = r.text === 'l·l25℃§';
      const last = pair ? parts[index + 1] : r;
      const text = pair ? r.text + last.text : r.text;
      near(r.width + (pair ? last.width : 0) - (last.tracking || 0), advance({ text }, 16));
      counters.justified++;
    }
  }
}

export function checkAdvances(file) {
  widthChecks.clear();
  const segments = { level: 0, script: 0, upright: 0, justified: 0 };
  let shaped = 0;
  let cells = 0;
  let changed = 0;
  for (const row of readFileSync(file, 'utf8').trimEnd().split('\n')) {
    const { cause, before, after, args, s } = JSON.parse(row);
    if (['segments', 'breakAddresses'].includes(cause)) checkRuns(before, after, segments);
    if (!['geometry', 'verticalTail'].includes(cause)) continue;
    const px = Number(args[1].match(/([\d.]+)px/)[1]);
    const old = before.lines.flatMap(l => l.segments);
    const current = after.lines.flatMap(l => l.segments);
    assert.deepEqual(current.map(r => r.text), old.map(r => r.text));
    if (s.writingMode === 'vertical-rl' && after.lines.some(l => l.text.startsWith('9將'))) {
      upright(after, px, args.at(-1).cjkComposition.region);
      cells++;
      continue;
    }
    const start = changed;
    for (const [i, part] of current.entries()) {
      if (Math.abs(part.width - old[i].width) < 1e-6) continue;
      near(part.width, advance(part, px));
      changed++;
    }
    assert.ok(changed > start);
    shaped++;
  }
  return { shaped, cells, changed, distinct: widthChecks.size, segments };
}

// The former residual could accumulate the difference in kerning at
// thousands of cuts. Compare the final fragment with a second layout
// and with an independent shaper, including the 1.x failure in the report.
function rich(api) {
  api.setMeasureLanguage(undefined);
  api.setHyphenationLocale('en-US');
  api.setCjkComposition(undefined);
  api.setCjkLineBreak('gb');
  const normal = '400 16px "Noto Serif JP"';
  return (text, width = 160) => api.measureRichBlock(
    [{ text, bold: false, italic: false }], normal, normal, normal, normal,
    width, 20, { textAlign: 'justify' },
  ).lines;
}

function endOfRun(measure, count, candidate) {
  const full = '中文' + 'x'.repeat(count) + '中文';
  const lines = measure(full);
  const tail = lines.flatMap(l => l.segments).filter(r => r.text.includes('x')).at(-1);
  assert.match(tail.text, /^x+$/);
  const isolated = measure(tail.text, 9999)[0].bbox.width;
  near(advance(tail, 16), isolated);
  near(measure('中' + tail.text + '文', 9999)[0].segments.find(r => r.text.includes('x')).width, isolated);
  if (candidate) {
    near(tail.width, isolated);
    assert.ok(lines.every(l => l.bbox.width <= 160 + 1e-6));
    assert.equal(lines.map(l => l.text.replace(/-$/, '')).join(''), full);
  }
  return { lines: lines.length, chars: tail.text.length, reported: +tail.width.toFixed(6), isolated: +isolated.toFixed(6) };
}

export function checkLongRuns(old, current) {
  const reference = rich(old);
  const candidate = rich(current);
  const runs = [40, 2000, 32000].map(count => ({
    count, before: endOfRun(reference, count, false), after: endOfRun(candidate, count, true),
  }));
  const addresses = [];
  for (const count of [4, 40, 120, 400, 800]) {
    const text = '参见https://example.org/' + 'segment/'.repeat(count) + 'end的说明';
    const start = performance.now();
    const lines = candidate(text);
    // Keep timings out of the signed-off report.
    console.log('URL', count, 'parts,', (performance.now() - start).toFixed(2), 'ms');
    assert.equal(lines.map(l => l.text).join(''), text);
    assert.ok(lines.every(l => l.bbox.width <= 160 + 1e-6));
    const breaks = lines.map(l => l.text);
    addresses.push({
      count, lines: lines.length,
      linesSha256: createHash('sha256').update(JSON.stringify(breaks)).digest('hex'),
    });
  }
  return { runs, addresses };
}

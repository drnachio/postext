// Alphabetical order of the scripts Postext sets, read from the collation
// data of Node's ICU (CLDR root and the languages that depart from it).
// Ideographs are in han.bin and hangul syllables follow their code points.
//   node migration/collation.mjs > crates/engine/data/collation.txt
//
// Lines of the first section, in order: one primary weight each. A tab
// parts the characters that differ in more than case. Then come sections
// headed by "@": "marks" in order, "pairs" for the letters that stand for
// two, "pinyin" and "strokes" for the order of ideographs, and one per
// language with its script order, its own letters after the letter they
// follow, and whether capitals go first.
import { readFileSync } from 'node:fs';
const SCRIPTS = ['Latin', 'Greek', 'Cyrillic', 'Georgian', 'Armenian', 'Hebrew', 'Arabic', 'Syriac', 'Thaana', 'Ethiopic',
  'Devanagari', 'Bengali', 'Gurmukhi', 'Gujarati', 'Oriya', 'Tamil', 'Telugu', 'Kannada', 'Malayalam', 'Sinhala', 'Thai', 'Lao',
  'Tibetan', 'Myanmar', 'Khmer', 'Mongolian', 'Hiragana', 'Katakana', 'Bopomofo'];
const collator = (tag, sensitivity) => new Intl.Collator(tag, { sensitivity });
const three = (tag) => ({ base: collator(tag, 'base').compare, accent: collator(tag, 'accent').compare, variant: collator(tag, 'variant').compare });
const root = three('en');
const known = new RegExp(`[${SCRIPTS.map((s) => `\\p{sc=${s}}`).join('')}]`, 'u');
const chars = [];
const composed = [];
const marks = [];
for (let cp = 0x20; cp < 0x20000; cp++) {
  if (cp >= 0xac00 && cp < 0xfb00 && !(cp >= 0xf900)) continue;
  const c = String.fromCodePoint(cp);
  if (/\p{Cn}|\p{Co}|\p{Cs}|\p{Cc}|\p{Cf}|\p{sc=Han}|\p{sc=Hangul}|\p{Nd}/u.test(c)) continue;
  const own = known.test(c);
  if (!own && !(/[\p{sc=Common}\p{sc=Inherited}]/u.test(c) && cp < 0x10000)) continue;
  if (root.base(c, '') === 0) {
    if (c.normalize('NFD') === c && root.accent(c, '') !== 0) marks.push(c);
    continue;
  }
  const nfd = c.normalize('NFD');
  if (nfd !== c) { if (own) composed.push(c); continue; }
  const kd = c.normalize('NFKD');
  if (kd !== c && root.base(c, kd) === 0) continue;
  chars.push(c);
}
const bare = (c) => c.normalize('NFD').replace(/\p{M}/gu, '') || c;
// Composed letters with a weight of their own in the root, as й.
for (const c of composed) if ((bare(c) === c || root.base(c, bare(c)) !== 0) && root.base(c, [...c.normalize('NFD')][0]) !== 0) chars.push(c);
const byRoot = (a, b) => root.base(a, b) || root.accent(a, b) || root.variant(a, b) || (a < b ? -1 : 1);
chars.sort(byRoot);
// Letters weighed as two.
const pairs = [];
const letters = chars.filter((c) => /\p{L}/u.test(c));
const singles = chars.filter((c) => {
  if (!/\p{L}/u.test(c)) return true;
  const latin = /\p{sc=Latin}/u.test(c);
  const set = latin ? [...'abcdefghijklmnopqrstuvwxyz'] : letters.filter((x) => x !== c && root.base(x, c) !== 0 && [...scriptsOf(c)].some((s) => new RegExp(`\\p{sc=${s}}`, 'u').test(x)) && !/\p{Lu}/u.test(x)).slice(0, 80);
  for (const x of set) {
    if (root.base(x, c) >= 0) continue;
    for (const y of set) {
      if (root.base(c, x + y) === 0) { pairs.push([c, x + y]); return false; }
    }
  }
  return true;
});
function scriptsOf(c) { return SCRIPTS.filter((s) => new RegExp(`\\p{sc=${s}}`, 'u').test(c)); }
const classes = (list, t) => {
  const out = [];
  let last;
  for (const c of list) {
    if (last !== undefined && t.base(last, c) === 0) out[out.length - 1].push([t.accent(last, c) !== 0, c]);
    else out.push([[false, c]]);
    last = c;
  }
  return out;
};
const line = (members) => members.map(([secondary, c], i) => (i && secondary ? '\t' : '') + c).join('');
const rootClasses = classes(singles, root);
const digit = rootClasses.findIndex((k) => root.base(k[0][1], '0') > 0);
const lines = rootClasses.map(line);
lines.splice(digit, 0, '0');
process.stdout.write(`${lines.join('\n')}\n`);
marks.sort((a, b) => root.accent(a, b) || root.variant(a, b));
const markClasses = (t, list = marks) => { let out = ''; list.forEach((c, i) => { out += (i && t.accent(list[i - 1], c) !== 0 ? '\t' : '') + c; }); return out; };
process.stdout.write(`@marks\n${markClasses(root)}\n@pairs\n`);
for (const [c, s] of pairs) process.stdout.write(`${c}\t${s}\n`);

const lis = (seq) => { // longest increasing run of ranks, as a set of positions
  const tails = []; const at = []; const prev = [];
  seq.forEach((v, i) => {
    let lo = 0; let hi = tails.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (seq[tails[m]] < v) lo = m + 1; else hi = m; }
    prev[i] = lo ? tails[lo - 1] : -1; tails[lo] = i; at[i] = lo;
  });
  const keep = new Set(); let i = tails[tails.length - 1];
  while (i !== undefined && i >= 0) { keep.add(i); i = prev[i]; }
  return keep;
};

// Ideographs. han.bin has more characters than ICU tailors, so say which
// of them keep their rank and where the others stand.
const table = readFileSync(new URL('../crates/engine/data/han.bin', import.meta.url));
const every = [...'々〇〆〻'];
for (let cp = 0x3400; cp < 0x34000; cp++) if (cp < 0xa000 || cp >= 0x20000) { const c = String.fromCodePoint(cp); if (/\p{sc=Han}/u.test(c) && c.normalize('NFC') === c) every.push(c); }
for (const [name, n, tag, rest] of [['pinyin', 0, 'zh-u-co-pinyin', '兙'], ['strokes', 1, 'zh-Hant-u-co-stroke', '龴']]) {
  const base = collator(tag, 'base').compare;
  const rankOf = (c) => { const cp = c.codePointAt(0); return cp >= 0x3400 && cp < 0xa000 ? table.readUInt16LE((cp - 0x3400 + n * (0xa000 - 0x3400)) * 2) : 0; };
  // What ICU leaves out follows, by code point, from this character on.
  const tailored = every.filter((c) => base(c, rest) < 0).sort(base);
  const keep = lis(tailored.map((c) => rankOf(c) || -1));
  const kept = new Set(tailored.filter((c, i) => keep.has(i) && rankOf(c)));
  const own = [];
  let at = 0;
  for (const c of tailored) {
    if (kept.has(c)) at = rankOf(c);
    else if (own.length && own[own.length - 1][0] === at) own[own.length - 1][1] += c;
    else own.push([at, c]);
  }
  process.stdout.write(`@${name}\n`);
  // The rank before the head of each group.
  const markers = n === 0 ? [...'ABCDEFGHJKLMNOPQRSTWXYZ'].map((c) => [c, c]) : [...Array(48).keys()].map((k) => k + 1).filter((k) => k < 34 || [35, 36, 39, 48].includes(k)).map((k) => [k, String.fromCharCode(0x2800 + k)]);
  for (const [label, m] of markers) {
    let before = 0; let tail = 0;
    for (const c of tailored) { if (base(c, `\ufdd0${m}`) > 0) break; if (kept.has(c)) { before = rankOf(c); tail = 0; } else tail++; }
    process.stdout.write(`${label}\t${before}\t${tail}\n`);
  }
  // Ranked characters above U+4DFF that ICU leaves out, those below it
  // that it ranks, and the ones that stand elsewhere, after a rank.
  process.stdout.write(`-\t${every.filter((c) => c >= '\u4e00' && c < '\ua000' && !kept.has(c)).join('')}\n+\t${every.filter((c) => c >= '\u3400' && c < '\u4e00' && kept.has(c)).join('')}\n`);
  for (const [r, list] of own) process.stdout.write(`${r}\t${list}\n`);
}

// --- Languages ------------------------------------------------------------
const rank = new Map();
rootClasses.forEach((k, i) => k.forEach(([, c]) => rank.set(c, i)));
const LEADS = { Latin: 'a', Greek: 'α', Cyrillic: 'а', Georgian: 'ა', Armenian: 'ա', Hebrew: 'א', Arabic: 'ب', Syriac: 'ܐ', Thaana: 'ހ',
  Ethiopic: 'ሀ', Devanagari: 'क', Bengali: 'ক', Gurmukhi: 'ਕ', Gujarati: 'ક', Oriya: 'କ', Tamil: 'க', Telugu: 'క', Kannada: 'ಕ',
  Malayalam: 'ക', Sinhala: 'ක', Thai: 'ก', Lao: 'ກ', Tibetan: 'ཀ', Myanmar: 'က', Khmer: 'ក', Mongolian: 'ᠠ', Hiragana: 'あ',
  Bopomofo: 'ㄅ', Hangul: '가', Han: '一' };
const scriptLead = Object.entries(LEADS).sort((a, b) => root.base(a[1], b[1]));
const scriptAt = scriptLead.map(([s]) => s);
const alphabet = 'abcdefghijklmnopqrstuvwxyz';
const tags = [];
const az = [...alphabet];
for (const a of az) for (const b of az) { tags.push(a + b); for (const c of az) tags.push(a + b + c); }
const seen = new Map();
let plain = new Set();
for (const tag of ['en'].concat( tags.filter((t) => t !== 'en').concat(['zh-Hant', 'sr-Latn', 'uz-Cyrl', 'az-Cyrl', 'bs-Cyrl']))) {
  if (Intl.Collator.supportedLocalesOf(tag, { localeMatcher: 'lookup' }).length === 0) continue;
  if (new Intl.Locale(tag).maximize().language !== tag.split('-')[0]) continue;
  const t = three(tag);
  let out = '';
  const order = [...scriptLead].sort((a, b) => t.base(a[1], b[1])).map(([s]) => s);
  // The scripts brought forward: the rest keep the order of the root.
  let n = order.length;
  while (n > 0 && lis(order.slice(n - 1).map((s) => scriptAt.indexOf(s))).size === order.length - n + 1) n--;
  if (n > 0) out += `scripts\t${order.slice(0, n).join(' ')}\n`;
  if (t.variant('a', 'A') > 0) out += 'capitals\n';
  // The accents its own letters add, one by one, as Vietnamese orders tones.
  const common = [...'\u0300\u0301\u0302\u0303\u0304\u0306\u0307\u0308\u0309\u030a\u030b\u030c\u031b\u0323\u0327\u0328'].sort(root.accent);
  const own = [...common].sort(t.accent);
  if (own.join('') !== common.join('')) out += `marks\t${own.join('')}\n`;
  const home = tag.startsWith('zh') || tag === 'ja' || tag === 'ko' ? /[\p{sc=Latin}]/u
    : /[\p{sc=Latin}\p{sc=Greek}\p{sc=Cyrillic}\p{sc=Arabic}\p{sc=Hebrew}\p{sc=Armenian}\p{sc=Georgian}\p{sc=Ethiopic}\p{sc=Devanagari}\p{sc=Bengali}\p{sc=Gurmukhi}\p{sc=Gujarati}\p{sc=Oriya}\p{sc=Tamil}\p{sc=Telugu}\p{sc=Kannada}\p{sc=Malayalam}\p{sc=Sinhala}\p{sc=Thai}\p{sc=Lao}\p{sc=Myanmar}\p{sc=Khmer}\p{sc=Mongolian}]/u;
  const body = [];
  const shifted = t.base('-', '') === 0;
  if (shifted) out += 'shifted\n';
  for (const s of SCRIPTS) {
    if (s === 'Thai' || (shifted && s !== 'Latin')) continue;
    const inScript = new RegExp(`\\p{sc=${s}}`, 'u');
    const leads = rootClasses.filter((k) => inScript.test(k[0][1]) && home.test(k[0][1])).map((k) => k[0][1]);
    if (leads.length === 0) continue;
    const moved = new Set();
    const sorted = [...leads].sort((a, b) => t.base(a, b) || rank.get(a) - rank.get(b));
    const keep = lis(sorted.map((c) => rank.get(c)));
    sorted.forEach((c, i) => { if (!keep.has(i) || (i && t.base(sorted[i - 1], c) === 0)) moved.add(c); });
    const extra = new Set();
    for (const c of moved) for (const [, m] of rootClasses[rank.get(c)]) if (t.base(m, c) === 0) extra.add(m);
    for (const c of singles) if (inScript.test(c) && !extra.has(c) && t.base(c, rootClasses[rank.get(c)][0][1]) !== 0) extra.add(c);
    for (const c of composed) if (inScript.test(c) && !rank.has(c)) {
      const first = [...bare(c)];
      if (t.base(c, first.join('')) !== 0) {
        // One more accent on a letter of its own is not a letter.
        const nfd = [...c.normalize('NFD')];
        const inner = nfd.slice(0, -1).join('').normalize('NFC');
        if (nfd.length > 2 && [...inner].length === 1 && t.base(c, inner) === 0) continue;
        extra.add(c);
      }
    }
    for (const [c, s2] of pairs) if (inScript.test(c) && t.base(c, s2) !== 0) extra.add(c);
    // Contractions.
    const lower = leads.filter((c) => !/\p{Lu}/u.test(c));
    const abc = s === 'Latin' ? az : lower.slice(0, 120);
    const high = leads[leads.length - 1];
    const add = (x) => { for (const v of new Set([x, x[0].toUpperCase() + x.slice(1), x.toUpperCase()])) extra.add(v); };
    const contracted = new Set();
    const units = s === 'Latin' ? [...abc, ...[...extra].filter((c) => [...c].length === 1 && c === c.toLowerCase())] : abc;
    const joins = ['Latin', 'Cyrillic', 'Arabic', 'Tamil'].includes(s);
    if (joins) for (const x of units) for (const y of units) {
      if (t.base(x + y, x) < 0 || t.base(x + y, x + high.repeat(2)) > 0) { contracted.add(x + y); add(x + y); }
    }
    if (s === 'Latin') for (const d of [...contracted]) for (const z of units) {
      if (t.base(d + z, d) < 0 || t.base(d + z, d + high.repeat(2)) > 0) add(d + z);
    }
    if (extra.size === 0) continue;
    const anchors = leads.filter((c) => !moved.has(c));
    const isAnchor = new Set(anchors);
    const all = [...anchors, ...extra].sort((a, b) => t.base(a, b) || isAnchor.has(b) - isAnchor.has(a) || t.accent(a, b) || t.variant(a, b));
    let open;
    let last;
    for (const c of all) {
      const same = last !== undefined && t.base(last, c) === 0;
      if (isAnchor.has(c)) { open = c; last = c; continue; }
      const sep = !same ? '<' : t.accent(last, c) !== 0 ? '\t' : '=';
      if (body.length && body[body.length - 1][0] === open) body[body.length - 1][1] += sep + c;
      else body.push([open, sep + c]);
      last = c;
    }
  }
  if (tag === 'en') { plain = new Set(body.map(String)); continue; }
  for (const [open, rest] of body) if (!plain.has(String([open, rest]))) out += `${open ?? ''}${rest}\n`;
  if (out) seen.set(tag, out);
}
const byText = new Map();
for (const [tag, out] of seen) { const k = byText.get(out); if (k) k.push(tag); else byText.set(out, [tag]); }
for (const [out, list] of byText) process.stdout.write(`@${list.join(' ')}\n${out}`);

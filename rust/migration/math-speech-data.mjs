// Words and rules that read formulas aloud, for math/speech of the engine.
// Speech Rule Engine loads and settles its own rules; this script writes
// down what it ends with, one language in one process, because the engine
// keeps the words of every language it has loaded.
// Usage: node rust/migration/math-speech-data.mjs [output]
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";
import { deflateRawSync } from "node:zlib";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const require = createRequire(resolve(root, "packages/postext/package.json"));
const engine = resolve(root, "packages/postext/node_modules/speech-rule-engine/js");
export const SETS = [
  ["en", "clearspeak"],
  ...["en", "es", "ca", "fr", "de", "it", "da", "nb", "nn", "sv", "af", "hi", "ko"].map((l) => [l, "mathspeak"]),
];

async function dump(locale, domain) {
  const sre = (path) => require(`${engine}/${path}.js`);
  const system = sre("common/system");
  const { Engine } = sre("common/engine");
  const { LOCALE } = sre("l10n/locale");
  const { SpeechRuleEngine } = sre("rule_engine/speech_rule_engine");
  const words = sre("rule_engine/math_compound_store");
  const { SemanticMap } = sre("semantic_tree/semantic_attr");
  const { INTERVALS } = sre("speech_rules/alphabet");
  await system.setupEngine({ locale, domain, modality: "speech" });
  await system.engineReady();
  const e = Engine.getInstance();
  const out = { symbols: {}, units: {}, plurals: {}, categories: {}, rules: [] };
  for (const [key, store] of words.subStores) {
    const category = store.base?.category;
    if (category) out.categories[key] = category;
    if (!key.endsWith(":unit")) {
      const word = words.lookupString(key, e.dynamicCstr);
      if (word !== null) out.symbols[key] = word;
      continue;
    }
    e.strict = true;
    for (const [style, to] of [["default", out.units], ["plural", out.plurals]]) {
      const word = words.lookupString(key, e.defaultParser.parse(`${locale}.speech.default.${style}`));
      if (word) to[key.slice(0, -5)] = word;
    }
    e.strict = false;
  }
  const top = SpeechRuleEngine.getInstance().trie.byConstraint([locale, "speech", domain, "default"]);
  (function walk(node, path) {
    const rule = node.getRule?.();
    if (rule) {
      const { priority, rank, constraints } = rule.precondition;
      out.rules.push({ path, priority: String(priority), rank: rank ?? null, count: constraints.length, says: rule.action.components });
    }
    for (const child of node.getChildren()) walk(child, [...path, child.getConstraint()]);
  })(top, []);
  out.meanings = [...SemanticMap.Meaning];
  out.second = [...SemanticMap.Secondary];
  out.alphabets = [...INTERVALS.values()].map((v) => [v.base, v.font, v.unicode]);
  const { MESSAGES, ALPHABETS, NUMBERS } = LOCALE;
  const digits = [...Array(60).keys()].map((n) => String(n));
  Object.assign(out, { MESSAGES, ALPHABETS, NUMBERS, digits, spelled: digits.map((n) => String(NUMBERS.numberToWords(+n))) });
  process.stdout.write(`\n${JSON.stringify(out)}`);
}

const FIELD = "\x1f";
const NONE = "\x01";
const SPELLED = "\x02";
const safe = (s) => {
  if (s !== NONE && s !== SPELLED && /[\x00-\x1e]/.test(s)) throw new Error(`control character in ${JSON.stringify(s)}`);
  return s;
};
const table = (rows) => rows.map((r) => r.map((c) => safe(String(c))).join("\t")).join("\n");

// The rule engine answers these forms itself, and not always as XPath does.
function constraint(text) {
  const denied = /^@(\w+)!="([\w\d ]+)"$/.exec(text);
  if (denied) return `not(@${denied[1]}="${denied[2]}")`;
  const live = /^(not\(\s*)?contains\(\s*@grammar\s*,\s*"([\w\d ]+)"\s*\)(?:\s*\))?$/.exec(text);
  if (live) return live[1] ? `not(grammar("${live[2]}"))` : `grammar("${live[2]}")`;
  const kind = /^(.+)\[@category="(.+)"\]$/.exec(text);
  if (kind) return `category(${kind[1]}, "${kind[2]}")`;
  if (/^string-length\(.+\)\W+\d+/.test(text)) return text.replace("string-length", "characters");
  return text;
}

function languageSection(d, base) {
  const m = d.MESSAGES;
  const settings = [
    ["text", m.regexp.TEXT],
    // What parts the thousands: a comma, only a space, or any character.
    ["group", m.regexp.NUMBER.includes("(?=(.| )") ? "." : m.regexp.NUMBER.includes("(?=(,| )") ? "," : ""],
    ["decimal", m.regexp.DECIMAL_MARK.replace(/\\/g, "")],
    ["thousands", m.regexp.DIGIT_GROUP.replace(/\\/g, "")],
    ["scripts", m.regexp.JOINER_SUBSUPER],
    ["fractions", m.regexp.JOINER_FRAC],
    ["times", m.unitTimes ?? ""],
    ["cap", d.ALPHABETS.capPrefix[d.domain] ?? d.ALPHABETS.capPrefix.default],
  ];
  const word = (v) => (Array.isArray(v) ? v[0] : v);
  for (const kind of ["MS", "MSroots", "font", "role", "enclose"])
    for (const [k, v] of Object.entries(m[kind])) settings.push([`${kind}.${k}`, word(v)]);
  const n = d.NUMBERS;
  const list = (l) => l.map((w) => safe(String(w))).join(FIELD);
  const numbers = [`zero\t${n.zero}`, `vulgar\t${n.vulgarSep}`, `between\t${n.numSep}`];
  const tens = n.special["tens-fr"] ?? n.tens;
  for (const [k, v] of [["ones", n.ones], ["tens", tens], ["large", n.large], ...Object.entries(n.special)])
    if (!k.startsWith("tens-")) numbers.push(`${k}\t${Array.isArray(v) ? list(v) : safe(v)}`);

  // Letters of an alphabet differ only in what is said around them.
  const letters = (name) => d.ALPHABETS[name];
  const patterns = (of) => d.alphabets.map(([name, , chars]) => {
    const names = name === "digit" ? of : letters(name);
    const seen = new Map();
    chars.forEach((c, i) => {
      const said = d.symbols[c];
      const letter = names[i];
      for (let at = said && letter ? said.indexOf(letter) : -1; at >= 0; at = said.indexOf(letter, at + 1)) {
        const key = said.slice(0, at) + FIELD + said.slice(at + letter.length);
        seen.set(key, (seen.get(key) ?? 0) + 1);
      }
    });
    const best = [...seen].sort((a, b) => b[1] - a[1])[0];
    return best ?? [FIELD, 0];
  });
  const total = (p) => p.reduce((s, [, n]) => s + n, 0);
  const digits = total(patterns(d.digits)) >= total(patterns(d.spelled)) ? d.digits : d.spelled;
  const around = patterns(digits);
  const spelled = new Map();
  d.alphabets.forEach(([name, , chars], a) => {
    const names = name === "digit" ? digits : letters(name);
    const [before, after] = around[a][0].split(FIELD);
    chars.forEach((c, i) => names[i] !== undefined && spelled.set(c, before + names[i] + after));
  });
  const alphabets = [
    ...["latinCap", "latinSmall", "greekCap", "greekSmall"].map((n) => list(letters(n))), list(digits),
    ...around.map(([p]) => p),
  ];
  const known = new Set(base.symbols);
  const said = base.symbols.map((k) => {
    const w = d.symbols[k];
    return w === undefined ? NONE : w === spelled.get(k) ? SPELLED : safe(w);
  });
  const more = Object.entries(d.symbols).filter(([k]) => !known.has(k));
  const units = [...new Set([...Object.keys(d.units), ...Object.keys(d.plurals)])]
    .map((k) => [k, d.units[k] ?? NONE, d.plurals[k] === d.units[k] ? SPELLED : d.plurals[k] ?? NONE]);
  const functions = d.meanings.filter(([k]) => !base.known.has(k)).map(([k, v]) => [k, v.type, v.role, v.font]);

  // Conditions in the order they are tried, each under the one before it.
  const rules = [];
  let path = [];
  for (const r of d.rules) {
    if (r.path[0] === "self::*[@alternative]") continue;
    let depth = 0;
    while (depth < path.length && depth < r.path.length && path[depth] === r.path[depth]) depth++;
    for (let at = depth; at < r.path.length; at++) rules.push([at, base.expression(constraint(r.path[at]))]);
    path = r.path;
    const says = r.says.map((c) => {
      const content = c.content ?? "";
      const plain = content.startsWith('"') || content.startsWith("CSF") || content.startsWith("CQF") || !content;
      const fields = [c.type[0] + (plain ? content : `#${base.expression(content)}`)];
      for (const [k, v] of Object.entries(c.attributes ?? {})) if (k !== "span") fields.push(`${k}=${v}`);
      for (const [k, v] of Object.entries(c.grammar ?? {})) fields.push(v === true ? `:${k}` : v === false ? `:!${k}` : `:${k}=${v}`);
      return fields.map(safe).join(FIELD);
    });
    rules.at(-1).push(r.priority === "Infinity" ? "" : r.priority, r.count, r.rank ?? "", ...says);
  }
  return [
    table(settings), numbers.join("\n"), alphabets.join("\n"), said.join("\n"), table(more), table(units),
    table(functions), rules.map((r) => r.join("\t")).join("\n"),
  ].join("\x1d");
}

function baseSection(d, base) {
  const meanings = new Map();
  for (const [k, v] of d.meanings) {
    const name = [v.type, v.role, v.font].join("\t");
    if (!meanings.has(name)) meanings.set(name, []);
    meanings.get(name).push(k);
  }
  const span = (keys) => {
    const codes = keys.filter((k) => [...k].length === 1).map((k) => k.codePointAt(0)).sort((a, b) => a - b);
    const runs = [];
    for (const c of codes) runs.at(-1)?.[1] === c - 1 ? (runs.at(-1)[1] = c) : runs.push([c, c]);
    const names = keys.filter((k) => [...k].length > 1);
    return [runs.map(([a, b]) => (a === b ? a.toString(16) : `${a.toString(16)}-${b.toString(16)}`)).join(" "), names.join(" ")];
  };
  const second = d.second.filter(([k]) => /^(bar|tilde|d) /.test(k)).map(([k, v]) => {
    const at = k.indexOf(" ");
    return [k.slice(0, at), k.slice(at + 1), v];
  });
  const wanted = ["Lu", "Hyperbolic", "Logarithm", "unit:currency", "unit:length"].map((c) => {
    const unit = c.startsWith("unit:");
    const keys = Object.entries(d.categories).filter(([k, v]) => k.endsWith(":unit") === unit && v === c.replace("unit:", ""));
    return [c, ...keys.map(([k]) => k.replace(/:unit$/, ""))];
  });
  return [
    table([...meanings].map(([name, keys]) => [...name.split("\t"), ...span(keys)])),
    table(second), base.symbols.map(safe).join("\n"), table(wanted),
    table(d.alphabets.map(([name, font, chars]) => [name, font, chars.join("")])), base.expressions.join("\n"),
  ].join("\x1d");
}

function build(output) {
  const dumps = SETS.map(([locale, domain]) => {
    const text = execFileSync(process.execPath, [fileURLToPath(import.meta.url), "--dump", locale, domain], { maxBuffer: 1 << 28 });
    return { ...JSON.parse(text.toString().split("\n").at(-1)), locale, domain };
  });
  const letters = new Set(dumps[0].alphabets.flatMap(([, , chars]) => chars));
  const common = Object.keys(dumps[0].symbols).filter((k) => dumps.every((d) => d.symbols[k] !== undefined));
  const base = {
    symbols: [...common.filter((k) => !letters.has(k)), ...common.filter((k) => letters.has(k))],
    known: new Set(dumps[0].meanings.map(([k]) => k)),
    expressions: [],
    expression(text) {
      const at = this.expressions.indexOf(text);
      return at >= 0 ? at : this.expressions.push(safe(text)) - 1;
    },
  };
  const sections = dumps.map((d) => [d.domain === "clearspeak" ? "clear" : d.locale, languageSection(d, base)]);
  sections.unshift(["base", baseSection(dumps[0], base)]);
  const parts = [];
  for (const [name, text] of sections) {
    const raw = Buffer.from(text);
    const packed = deflateRawSync(raw, { level: 9 });
    const head = Buffer.alloc(13);
    head.write(name, 0, "latin1");
    head.writeUInt32LE(raw.length, 5);
    head.writeUInt32LE(packed.length, 9);
    parts.push(head, packed);
    console.log(name, raw.length, packed.length);
  }
  const data = Buffer.concat(parts);
  writeFileSync(output, data);
  console.log(output, data.length);
}

if (process.argv[2] === "--dump") await dump(process.argv[3], process.argv[4]);
else build(resolve(process.argv[2] ?? resolve(here, "../crates/engine/data/math-speech.bin")));

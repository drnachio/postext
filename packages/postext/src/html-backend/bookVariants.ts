// A book as one HTML page that carries several of its versions (#1986):
// each variant of `conditions.variants` laid out on its own (its pages
// differ), written in the page once, and a switcher the reader picks the
// version with. The first version's pages are in the `<main>`, as a page of
// one version has them, and read without a script; the others wait in
// `<template>` elements. The fonts are declared once, for every version.
// A picture served as a data URI is written once: in the first version's
// pages, marked (`#pt-asset-N`), when it shows there, else in the page's
// data; the other versions' pages name it (`pt-asset:N`) and the script
// puts the URI back when it shows them.

import type { ConditionsConfig } from '../types.js';
import type { VDTBlock, VDTDocument } from '../vdt.js';
import { EXERCISE_SCRIPT } from '../exercises/runtime.js';
import { fontNoteWarning, htmlBookBody, htmlBookPage, exerciseScriptTag, type RenderHtmlBookOptions } from './book.js';
import { VERSION_PARAM, VERSION_SWITCH_CSS, VERSION_SWITCH_SCRIPT, versionSwitchWords, type VersionSwitchWords } from './versionSwitch.js';

/** One version of the book: its name (the variant's), the label the
 *  switcher lists and its chapters as laid out for it. */
export interface HtmlBookVersion {
  name: string;
  label: string;
  docs: readonly VDTDocument[];
}

export interface RenderHtmlBookVersionsOptions extends RenderHtmlBookOptions {
  /** The version the page opens with when the address and the browser
   *  name none (`?version=…`, then the reader's last choice). Default: the
   *  first. */
  initial?: string;
  /** The switcher's words. Default: those of the book's language
   *  ({@link versionSwitchWords} of `lang`). */
  words?: VersionSwitchWords;
}

/** The label of a variant for a reader: the labels of the values it
 *  gives (`conditions.axes.*.labels`), in the order of the axes, joined;
 *  the variant's name when it gives none. */
export function htmlVersionLabel(conditions: ConditionsConfig | undefined, name: string): string {
  const values = conditions?.variants?.[name];
  if (!values) return name;
  const axes = conditions?.axes ?? {};
  const order = Object.keys(axes);
  const keys = Object.keys(values).sort((a, b) => (order.indexOf(a) + 1 || 1e9) - (order.indexOf(b) + 1 || 1e9));
  const parts = keys.map((axis) => axes[axis]?.labels?.[values[axis]!] ?? values[axis]!).filter(Boolean);
  return parts.length > 0 ? parts.join(' · ') : name;
}

/** Each page's place in the source, in the order the page writes them:
 *  `[chapter, first offset, last offset]` (−1, −1 on a page with no text
 *  of the chapter's Markdown). The offsets are the Markdown's as written,
 *  before the conditions, so they compare between versions. */
export function htmlVersionPageSources(docs: readonly VDTDocument[]): Array<[number, number, number]> {
  const out: Array<[number, number, number]> = [];
  docs.forEach((doc, chapter) => {
    for (const page of doc.pages) {
      let start = Infinity;
      let end = -1;
      const visit = (b: VDTBlock) => {
        if (b.hidden) return;
        if (b.sourceStart !== undefined && b.sourceStart < start) start = b.sourceStart;
        if (b.sourceEnd !== undefined && b.sourceEnd > end) end = b.sourceEnd;
      };
      for (const col of page.columns) col.blocks.forEach(visit);
      page.floats?.forEach(visit);
      out.push(start === Infinity ? [chapter, -1, -1] : [chapter, start, Math.max(start, end)]);
    }
  });
  return out;
}

const escapeAttr = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);
/** JSON in a `<script>`: nothing in it closes the element. */
const scriptJson = (value: unknown) => JSON.stringify(value).replace(/</g, '\\u003c');

const GO = "  function go() {\n    var handle = runtime.attach(document, {});\n    if (typeof window !== 'undefined') window.PostextExercises = { getAnswers: handle.getAnswers, applyFeedback: handle.applyFeedback };\n  }";
/** The exercise script of a page with versions: the exercises of the
 *  version shown are answerable, and those of the version left are put
 *  back as they were written. */
export const EXERCISE_VERSIONS_SCRIPT = (() => {
  if (!EXERCISE_SCRIPT.includes(GO)) throw new Error('postext: the exercise script changed; update bookVariants.ts');
  return EXERCISE_SCRIPT.replace(GO, [
    '  var off = null;',
    '  function go() {',
    '    if (off) off();',
    '    off = runtime.attach(document, {});',
    "    if (typeof window !== 'undefined') window.PostextExercises = { getAnswers: off.getAnswers, applyFeedback: off.applyFeedback };",
    '  }',
    "  document.addEventListener('postext:versionleave', function () { if (off) off(); off = null; });",
    "  document.addEventListener('postext:version', go);",
  ].join('\n'));
})();

/**
 * Every version of a book as one HTML page with a version switcher
 * (#1986). `versions` are the variants in the order the switcher lists
 * them, each with the chapters laid out for it (a run of `renderHtmlBook`'s
 * input each); the options are `renderHtmlBook`'s, with the faces of every
 * version. A version named by `?version=` or chosen before (kept in
 * `localStorage`) opens in its place; switching keeps the place, on the
 * page of the other version that starts at or before the text in view.
 * One version alone is written as `renderHtmlBook` writes it.
 */
export function renderHtmlBookVersions(versions: readonly HtmlBookVersion[], options: RenderHtmlBookVersionsOptions): string {
  if (versions.length === 0) throw new Error('renderHtmlBookVersions: no version to write');
  for (const note of options.fontNotes ?? []) options.onWarning?.(fontNoteWarning(note));
  const quiet = { ...options, fontNotes: [] };
  const initialAt = Math.max(0, versions.findIndex((v) => v.name === options.initial));
  const ordered = [versions[initialAt]!, ...versions.filter((_, i) => i !== initialAt)];

  // A data URI is written once; every other URL (a file beside the page)
  // as it is, in every version.
  const tokens = new Map<string, number>();
  const uris: string[] = [];
  const tokenOf = (url: string | undefined): string | undefined => {
    if (!url || !url.startsWith('data:')) return url;
    let n = tokens.get(url);
    if (n === undefined) {
      n = uris.length;
      tokens.set(url, n);
      uris.push(url);
    }
    return `pt-asset:${n}`;
  };
  const seen = new Set<string>();
  const bodies = ordered.map((v) => htmlBookBody(v.docs, {
    ...quiet,
    pictureUrl: (id) => tokenOf(options.pictureUrl(id)),
    videoUrl: (id) => tokenOf(options.videoUrl?.(id)),
    // A picture missing in every version is told once.
    onWarning: (w) => {
      const tag = `${w.kind}\u0000${w.message}`;
      if (seen.has(tag)) return;
      seen.add(tag);
      options.onWarning?.(w);
    },
  }));
  const TOKEN = /pt-asset:(\d+)/g;
  const inFirst = new Set<number>();
  const firstBody = bodies[0]!.body.replace(TOKEN, (_, n: string) => {
    inFirst.add(Number(n));
    return `${uris[Number(n)]!}#pt-asset-${n}`;
  });
  const assets: Record<string, string> = {};
  uris.forEach((uri, n) => { if (!inFirst.has(n)) assets[String(n)] = uri; });
  if (versions.length === 1) {
    return htmlBookPage(ordered[0]!.docs, quiet, { body: firstBody, ...(bodies[0]!.exercises ? { script: exerciseScriptTag(EXERCISE_SCRIPT) } : {}) });
  }

  const words = options.words ?? versionSwitchWords(options.lang);
  const rtl = ordered[0]!.docs[0]?.config.direction === 'rtl';
  const data = {
    param: VERSION_PARAM,
    initial: ordered[0]!.name,
    words,
    versions: ordered.map((v) => ({ name: v.name, label: v.label, pages: htmlVersionPageSources(v.docs) })),
    assets,
  };
  const bar = [
    `<div class="pt-versions" id="pt-versions" role="group" aria-labelledby="pt-version-label"${rtl ? ' dir="rtl"' : ''} hidden>`,
    `<label id="pt-version-label" for="pt-version">${escapeAttr(words.version)}</label>`,
    '<select id="pt-version">',
    ...versions.map((v) => `<option value="${escapeAttr(v.name)}"${v.name === ordered[0]!.name ? ' selected' : ''}>${escapeAttr(v.label)}</option>`),
    '</select>',
    '</div>',
    '<div class="pt-version-status" id="pt-version-status" role="status" aria-live="polite"></div>',
  ].join('\n');
  const templates = ordered.slice(1).map((v, i) => `<template data-pt-version="${escapeAttr(v.name)}">${bodies[i + 1]!.body}</template>`);
  const exercises = bodies.some((b) => b.exercises);
  return htmlBookPage(ordered[0]!.docs, quiet, {
    body: firstBody,
    css: VERSION_SWITCH_CSS,
    before: bar,
    after: [...templates, `<script type="application/json" id="pt-versions-data">${scriptJson(data)}</script>`].join('\n'),
    script: [`<script>${VERSION_SWITCH_SCRIPT}</script>`, ...(exercises ? [exerciseScriptTag(EXERCISE_VERSIONS_SCRIPT)] : [])].join('\n'),
  });
}

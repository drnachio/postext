// The reader's version switcher of an HTML book that carries several
// versions (#1986): its words in the book's language, its CSS and the
// script that swaps the pages. The script keeps to the syntax the exercise
// script keeps to (no spread, no `for…of`, no arrow functions), so every
// browser that reads the page runs it as written.

import { stringsKeyOf } from '../hyphenation/locale.js';
import { INDIC_VERSION_WORDS } from '../defaults/text/indicLanguageWords.js';
import { SEA_VERSION_WORDS } from '../defaults/text/seaLanguageWords.js';

/** What the switcher says: the name of its list and the line read out
 *  when the version changes (`{version}`: the version's label). */
export interface VersionSwitchWords {
  version: string;
  showing: string;
}

const WORDS: Record<string, VersionSwitchWords> = {
  en: { version: 'Version', showing: 'Now showing: {version}' },
  es: { version: 'Versión', showing: 'Se muestra: {version}' },
  ca: { version: 'Versió', showing: 'Es mostra: {version}' },
  pt: { version: 'Versão', showing: 'Versão exibida: {version}' },
  fr: { version: 'Version', showing: 'Version affichée : {version}' },
  de: { version: 'Fassung', showing: 'Angezeigt: {version}' },
  it: { version: 'Versione', showing: 'Versione mostrata: {version}' },
  el: { version: 'Έκδοση', showing: 'Εμφανίζεται: {version}' },
  ru: { version: 'Версия', showing: 'Показана версия: {version}' },
  'zh-hans': { version: '版本', showing: '当前版本：{version}' },
  'zh-hant': { version: '版本', showing: '目前版本：{version}' },
  ja: { version: 'バージョン', showing: '表示中：{version}' },
  ko: { version: '버전', showing: '표시 중: {version}' },
  ar: { version: 'النسخة', showing: 'تُعرض الآن: {version}' },
  ...INDIC_VERSION_WORDS,
  ...SEA_VERSION_WORDS,
};

/** The switcher's words for a book in `locale` (English for a language
 *  with none of its own). */
export function versionSwitchWords(locale: string | undefined): VersionSwitchWords {
  const key = stringsKeyOf(locale ?? 'en');
  return WORDS[key] ?? WORDS[key.split('-')[0]!] ?? WORDS.en!;
}

/** The query parameter that names the version (`?version=teacher`). */
export const VERSION_PARAM = 'version';

/** The switcher's CSS: a bar fixed at the top corner where the lines
 *  end, a list at least 44 px high, a focus ring, nothing in print. */
export const VERSION_SWITCH_CSS = [
  'body.pt-has-versions{padding-top:68px}',
  '.pt-versions{position:fixed;top:12px;inset-inline-end:12px;z-index:10;display:flex;align-items:center;gap:8px;margin:0;padding:6px;padding-inline-start:12px;' +
    'background:#ffffff;color:#141414;border:1px solid #6b6b6b;border-radius:8px;box-shadow:0 1px 4px rgba(0,0,0,.25);font:16px/1.25 system-ui,-apple-system,"Segoe UI",sans-serif}',
  '.pt-versions[hidden]{display:none}',
  '.pt-versions label{font-weight:600}',
  '.pt-versions select{min-height:44px;min-width:44px;max-width:70vw;padding:0 10px;font:inherit;color:#141414;background:#ffffff;border:1px solid #4d4d4d;border-radius:6px}',
  '.pt-versions select:focus-visible{outline:3px solid #0b57d0;outline-offset:2px}',
  '.pt-version-status{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0}',
  '@media print{.pt-versions{display:none}body.pt-has-versions{padding-top:0}}',
];

/** The data URIs the first version's pages carry, by their number:
 *  each written once, marked `#pt-asset-N` (the fragment a data URI
 *  ignores). Runs in the page as written: no arrow, no spread. */
export function versionSharedAssets(html: string): Record<string, string> {
  const out: Record<string, string> = {};
  const re = /data:[^"'#\s)]+#pt-asset-(\d+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(html))) out[m[1]!] = m[0];
  return out;
}

/** Where the reader lands in the other version: the last page of the same
 *  chapter that starts at or before the text the page in view starts with
 *  (a page with no text of its own counts from the end of the one before
 *  it); the same depth down the page when it starts with the same text,
 *  else its top. `src` and `dst` are the versions' page sources
 *  (`[chapter, start, end]`). Runs in the page as written. */
export function versionPlace(src: ReadonlyArray<readonly number[]>, dst: ReadonlyArray<readonly number[]>, index: number, frac: number): { index: number; frac: number } {
  const page = src[index];
  if (!page || dst.length === 0) return { index: 0, frac: 0 };
  const chapter = page[0]!;
  let start = page[1]!;
  for (let k = index; start < 0 && k > 0; k--) if (src[k - 1]![0] === chapter) start = src[k - 1]![2]!;
  let pick = -1;
  let first = -1;
  for (let j = 0; j < dst.length; j++) {
    if (dst[j]![0] !== chapter) continue;
    if (first < 0) first = j;
    if (dst[j]![1]! >= 0 && dst[j]![1]! <= start) pick = j;
  }
  if (pick < 0) pick = first >= 0 ? first : Math.min(index, dst.length - 1);
  return { index: pick, frac: dst[pick]![1] === start && start >= 0 ? frac : 0 };
}

/** The script that swaps the versions (it reads `#pt-versions-data`). */
export const VERSION_SWITCH_SCRIPT = `(function () {
  var dataEl = document.getElementById('pt-versions-data');
  var main = document.querySelector('main.postext-book');
  var bar = document.getElementById('pt-versions');
  var select = document.getElementById('pt-version');
  var status = document.getElementById('pt-version-status');
  if (!dataEl || !main || !bar || !select) return;
  var data = JSON.parse(dataEl.textContent);
  var current = data.initial;
  var kept = {};
  var shared = null;
  var key = 'postext.version:' + location.pathname;

  function byName(name) {
    for (var i = 0; i < data.versions.length; i++) if (data.versions[i].name === name) return data.versions[i];
    return null;
  }
  var assetsIn = (${versionSharedAssets.toString()});
  var placeOf = (${versionPlace.toString()});
  // The pictures the first version shows are written in its pages once,
  // marked; the other versions' pages name them.
  function sharedAssets() {
    if (!shared) shared = assetsIn(main.innerHTML);
    return shared;
  }
  function pages() {
    var out = [];
    for (var d = main.firstElementChild; d; d = d.nextElementSibling) {
      if (!d.classList.contains('pt-doc')) continue;
      for (var p = d.firstElementChild; p; p = p.nextElementSibling) if (p.classList.contains('pt-page')) out.push(p);
    }
    return out;
  }
  // The page most in view, and how far down it the window's top is.
  function where() {
    var list = pages();
    var vw = window.innerWidth, vh = window.innerHeight;
    var best = 0, area = -1, frac = 0;
    for (var i = 0; i < list.length; i++) {
      var r = list[i].getBoundingClientRect();
      var h = Math.max(0, Math.min(r.bottom, vh) - Math.max(r.top, 0));
      var w = Math.max(0, Math.min(r.right, vw) - Math.max(r.left, 0));
      if (h * w > area) { area = h * w; best = i; frac = r.height > 0 ? Math.max(0, -r.top) / r.height : 0; }
    }
    return { index: best, frac: frac };
  }
  function placeIn(from, to, at) {
    return placeOf(byName(from).pages, byName(to).pages, at.index, at.frac);
  }
  function nodesOf(name) {
    if (kept[name]) return kept[name];
    var templates = document.querySelectorAll('template[data-pt-version]');
    var tpl = null;
    for (var i = 0; i < templates.length; i++) if (templates[i].getAttribute('data-pt-version') === name) tpl = templates[i];
    if (!tpl) return null;
    var assets = data.assets || {};
    var html = tpl.innerHTML.replace(/pt-asset:(\\d+)/g, function (all, n) { return assets[n] || sharedAssets()[n] || all; });
    var frag = document.createRange().createContextualFragment(html);
    var out = [];
    for (var c = frag.firstChild; c; c = c.nextSibling) out.push(c);
    return out;
  }
  function go(at) {
    var el = pages()[at.index];
    if (!el) return;
    el.scrollIntoView({ block: 'start', inline: 'nearest' });
    var r = el.getBoundingClientRect();
    window.scrollBy(0, at.frac > 0 ? r.height * at.frac : -(bar.offsetHeight + 24));
  }
  function remember(name) {
    try { localStorage.setItem(key, name); } catch (e) {}
    try {
      var u = new URL(location.href);
      u.searchParams.set(data.param, name);
      history.replaceState(history.state, '', u.href);
    } catch (e) {}
  }
  function show(name, keepPlace) {
    var target = byName(name);
    if (!target || name === current) return;
    var nodes = nodesOf(name);
    if (!nodes) return;
    var at = keepPlace ? placeIn(current, name, where()) : null;
    document.dispatchEvent(new CustomEvent('postext:versionleave', { detail: { version: current } }));
    if (current === data.initial) sharedAssets();
    var old = [];
    while (main.firstChild) old.push(main.removeChild(main.firstChild));
    kept[current] = old;
    for (var i = 0; i < nodes.length; i++) main.appendChild(nodes[i]);
    delete kept[name];
    current = name;
    select.value = name;
    document.documentElement.setAttribute('data-pt-version', name);
    document.dispatchEvent(new CustomEvent('postext:version', { detail: { version: name } }));
    if (at) go(at);
    if (status) status.textContent = data.words.showing.replace('{version}', target.label);
  }

  var asked = null;
  try { asked = new URL(location.href).searchParams.get(data.param); } catch (e) {}
  if (!asked || !byName(asked)) {
    try { asked = localStorage.getItem(key); } catch (e) { asked = null; }
  }
  document.documentElement.setAttribute('data-pt-version', current);
  if (asked && byName(asked) && asked !== current) {
    show(asked, false);
    if (location.hash) {
      var anchor = document.getElementById(decodeURIComponent(location.hash.slice(1)));
      if (anchor) anchor.scrollIntoView();
    }
  }
  select.value = current;
  select.addEventListener('change', function () {
    show(select.value, true);
    remember(select.value);
  });
  document.body.classList.add('pt-has-versions');
  bar.hidden = false;
})();
`;

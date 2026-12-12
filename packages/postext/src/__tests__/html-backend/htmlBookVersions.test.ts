import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { renderHtmlBook } from '../../html-backend/book.js';
import { EXERCISE_VERSIONS_SCRIPT, htmlVersionLabel, htmlVersionPageSources, renderHtmlBookVersions } from '../../html-backend/bookVariants.js';
import { VERSION_SWITCH_SCRIPT, versionPlace, versionSharedAssets, versionSwitchWords } from '../../html-backend/versionSwitch.js';
import type { ConditionsConfig, PostextConfig, Resource, VDTDocument } from '../../index.js';

// Every version of a book on one HTML page, with a switcher (#1986).

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const conditions: ConditionsConfig = {
  axes: { audience: { values: ['student', 'teacher'], labels: { student: "Student's book", teacher: "Teacher's edition" } } },
  variants: { student: { audience: 'student' }, teacher: { audience: 'teacher' } },
};
const base: PostextConfig = {
  page: { width: pt(300), height: pt(300), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) }, dpi: 96 },
  conditions,
} as PostextConfig;

const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#c00"/></svg>';
const chartUri = `data:image/svg+xml;base64,${btoa(svg)}`;
const keyUri = `data:image/svg+xml;base64,${btoa(svg.replace("#c00", "#00c"))}`;
const resources: Resource[] = [
  { id: 'chart', kind: 'svg', typeId: 'figure', title: 'Chart', createdAt: 0, updatedAt: 0, svg: { fileId: 'chart.svg', width: 10, height: 10 } } as Resource,
  { id: 'key', kind: 'svg', typeId: 'figure', title: 'Key', createdAt: 0, updatedAt: 0, svg: { fileId: 'key.svg', width: 10, height: 10 } } as Resource,
];
const urls = new Map([['chart.svg', chartUri], ['key.svg', keyUri]]);

const para = (n: number, word: string) => Array.from({ length: n }, (_, i) => `${word} ${i + 1} ${'and the text goes on for a while '.repeat(6)}`).join('\n\n');
const chapters = [
  `# Forces\n\n:::when{audience=teacher}\n${para(8, 'Tip')}\n\n::resource{id="key"}\n:::\n\n${para(10, 'Para')}\n\n::resource{id="chart"}\n\nAfter the chart, the marker sentence.\n`,
  `# Energy\n\n${para(4, 'Second')}\n`,
];
const docsOf = (variant: string): VDTDocument[] =>
  chapters.map((markdown) => buildDocument({ markdown, resources }, { ...base, conditions: { ...conditions, active: variant, output: 'html' } }));
const student = docsOf('student');
const teacher = docsOf('teacher');
const versions = [
  { name: 'student', label: htmlVersionLabel(conditions, 'student'), docs: student },
  { name: 'teacher', label: htmlVersionLabel(conditions, 'teacher'), docs: teacher },
];
const face = { family: 'Body', weight: 400, style: 'normal', url: 'data:font/ttf;base64,AAAAAAAA' };
const render = (extra: Partial<Parameters<typeof renderHtmlBookVersions>[1]> = {}) =>
  renderHtmlBookVersions(versions, { title: 'Physics', lang: 'en', mode: 'single', faces: [face], pictureUrl: (id) => urls.get(id), ...extra });

const count = (hay: string, needle: string) => hay.split(needle).length - 1;

describe('renderHtmlBookVersions (#1986)', () => {
  it('lays out each version on its own: the pages differ', () => {
    const s = htmlVersionPageSources(student);
    const t = htmlVersionPageSources(teacher);
    expect(t.length).toBeGreaterThan(s.length);
    // Offsets are the Markdown's as written: the student's first text
    // starts past the teacher's tip.
    expect(s[0]![1]).toBe(0);
    expect(s.every(([c]) => c === 0 || c === 1)).toBe(true);
  });

  it('carries both page sets, the first in <main>, the other in a template', () => {
    const page = render();
    const main = page.slice(page.indexOf('<main'), page.indexOf('</main>'));
    expect(main).not.toContain('>Tip<');
    const tpl = page.slice(page.indexOf('<template data-pt-version="teacher">'));
    expect(tpl).toContain('>Tip<');
    expect(count(page, '<template data-pt-version=')).toBe(1);
    const data = JSON.parse(/<script type="application\/json" id="pt-versions-data">(.*?)<\/script>/s.exec(page)![1]!);
    expect(data.initial).toBe('student');
    expect(data.param).toBe('version');
    expect(data.versions.map((v: { name: string; label: string }) => `${v.name}:${v.label}`)).toEqual(["student:Student's book", "teacher:Teacher's edition"]);
    expect(data.versions[1].pages).toEqual(htmlVersionPageSources(teacher));
  });

  it('writes each font and each picture once', () => {
    const page = render();
    expect(count(page, '@font-face')).toBe(1);
    expect(count(page, face.url)).toBe(1);
    // The chart shows in both versions; the key only in the teacher's.
    expect(count(page, chartUri)).toBe(1);
    expect(count(page, keyUri)).toBe(1);
    const data = JSON.parse(/id="pt-versions-data">(.*?)<\/script>/s.exec(page)![1]!);
    expect(Object.values(data.assets)).toEqual([keyUri]);
    const tpl = page.slice(page.indexOf('<template'), page.indexOf('</template>'));
    expect(tpl).not.toContain('data:image');
    expect(tpl).toMatch(/pt-asset:\d+/);
    // A page of one version is as big as before, give or take the marks.
    const one = (docs: VDTDocument[]) => renderHtmlBook(docs, { title: 'Physics', lang: 'en', mode: 'single', faces: [face], pictureUrl: (id) => urls.get(id) }).length;
    expect(page.length).toBeLessThan(one(student) + one(teacher) - 2 * chartUri.length + 20_000);
  });

  it('leaves a file beside the page as it is, in every version', () => {
    const page = render({ pictureUrl: (id) => `assets/${id}` });
    expect(count(page, 'assets/chart.svg')).toBeGreaterThanOrEqual(2);
    expect(page).not.toMatch(/pt-asset[:-]\d/);
  });

  it('opens with the version asked for', () => {
    const page = render({ initial: 'teacher' });
    const main = page.slice(page.indexOf('<main'), page.indexOf('</main>'));
    expect(main).toContain('>Tip<');
    expect(page).toContain('<template data-pt-version="student">');
    expect(page).toContain('<option value="teacher" selected>');
  });

  it('writes one version as renderHtmlBook does', () => {
    const one = renderHtmlBookVersions([versions[0]!], { title: 'Physics', lang: 'en', mode: 'single', faces: [face], pictureUrl: (id) => urls.get(id) });
    expect(one).not.toContain('pt-versions');
    expect(one.replace(/#pt-asset-\d+/g, '')).toBe(renderHtmlBook(student, { title: 'Physics', lang: 'en', mode: 'single', faces: [face], pictureUrl: (id) => urls.get(id) }));
  });

  it('gives the switcher a label, a list 44 px high, a live region and no place in print', () => {
    const page = render();
    expect(page).toContain('<div class="pt-versions" id="pt-versions" role="group" aria-labelledby="pt-version-label" hidden>');
    expect(page).toContain('<label id="pt-version-label" for="pt-version">Version</label>');
    expect(page).toContain('<select id="pt-version">');
    expect(page).toContain('role="status" aria-live="polite"');
    expect(page).toMatch(/\.pt-versions select\{min-height:44px;min-width:44px/);
    expect(page).toContain(':focus-visible{outline:3px');
    expect(page).toContain('@media print{.pt-versions{display:none}');
    expect(render({ lang: 'es' })).toContain('for="pt-version">Versión</label>');
  });

  it('labels a variant by its values, and in the book\'s language', () => {
    expect(htmlVersionLabel(conditions, 'teacher')).toBe("Teacher's edition");
    const two: ConditionsConfig = { axes: { region: { values: ['eu', 'us'] }, audience: { values: ['s', 't'], labels: { t: 'Teacher' } } }, variants: { 'teacher-eu': { audience: 't', region: 'eu' }, bare: {} } };
    expect(htmlVersionLabel(two, 'teacher-eu')).toBe('eu · Teacher');
    expect(htmlVersionLabel(two, 'bare')).toBe('bare');
    expect(htmlVersionLabel(two, 'none')).toBe('none');
    expect(versionSwitchWords('fr-CA').showing).toBe('Version affichée : {version}');
    expect(versionSwitchWords('zh-TW').version).toBe('版本');
    expect(versionSwitchWords('xx').version).toBe('Version');
  });

  it('keeps the exercises of the version shown answerable', () => {
    expect(EXERCISE_VERSIONS_SCRIPT).toContain("addEventListener('postext:version', go)");
    expect(EXERCISE_VERSIONS_SCRIPT).toContain("addEventListener('postext:versionleave'");
  });
});

describe('versionPlace (#1986)', () => {
  const s = [[0, 0, 50], [0, 40, 90], [0, -1, -1], [1, 0, 30], [1, 20, 60]];
  const t = [[0, 0, 20], [0, 10, 45], [0, 40, 70], [0, 60, 90], [1, 0, 30], [1, 25, 60]];
  it('lands on the page that starts at or before the text in view', () => {
    expect(versionPlace(s, t, 1, 0.5)).toEqual({ index: 2, frac: 0.5 });
    expect(versionPlace(s, t, 0, 0.2)).toEqual({ index: 0, frac: 0.2 });
    expect(versionPlace(s, t, 4, 0.3)).toEqual({ index: 4, frac: 0 });
  });
  it('counts a blank page from the page before it, and stays in its chapter', () => {
    expect(versionPlace(s, t, 2, 0.5)).toEqual({ index: 3, frac: 0 });
    expect(versionPlace(s, t, 3, 0)).toEqual({ index: 4, frac: 0 });
    expect(versionPlace([[2, 5, 9]], t, 0, 0)).toEqual({ index: 0, frac: 0 });
  });
  it('reads the marked data URIs of the first version', () => {
    expect(versionSharedAssets('<img src="data:image/png;base64,AAA=#pt-asset-3"><i style="background:url(data:a/b;base64,BB#pt-asset-0)">')).toEqual({
      3: 'data:image/png;base64,AAA=#pt-asset-3',
      0: 'data:a/b;base64,BB#pt-asset-0',
    });
  });
});

// The switcher run on a small stand-in of a browser: pages 1000 px high
// one under another, a window 800 px high.
interface FakeNode { kind: 'doc' | 'page' | 'other'; html: string; children: FakeNode[]; parent?: FakeNode; classes: string[] }
function nodesFrom(html: string): FakeNode[] {
  const out: FakeNode[] = [];
  const parts = html.split('<div class="pt-doc"');
  if (parts[0]!.trim()) out.push({ kind: 'other', html: parts[0]!, children: [], classes: [] });
  for (const part of parts.slice(1)) {
    const docHtml = `<div class="pt-doc"${part}`;
    const pages = docHtml.split('<div class="pt-page"').slice(1).map((p): FakeNode => ({ kind: 'page', html: `<div class="pt-page"${p}`, children: [], classes: ['pt-page'] }));
    const doc: FakeNode = { kind: 'doc', html: docHtml, children: pages, classes: ['pt-doc'] };
    for (const p of pages) p.parent = doc;
    out.push(doc);
  }
  return out;
}

function browser(page: string, href: string, stored: Record<string, string> = {}) {
  const H = 1000;
  let scrollY = 0;
  const replaced: string[] = [];
  const listeners: Record<string, Array<(e: unknown) => void>> = {};
  const mainNodes = nodesFrom(page.slice(page.indexOf('>', page.indexOf('<main')) + 1, page.indexOf('</main>')));
  const templates = [...page.matchAll(/<template data-pt-version="([^"]+)">([\s\S]*?)<\/template>/g)].map((m) => ({ name: m[1]!, html: m[2]! }));
  const pageNodes = () => mainNodes.filter((n) => n.kind === 'doc').flatMap((d) => d.children);
  const elementOf = (node: FakeNode): unknown => {
    const siblings = node.parent ? node.parent.children : mainNodes;
    const at = siblings.indexOf(node);
    return {
      classList: { contains: (c: string) => node.classes.includes(c) },
      get firstElementChild() { return node.children[0] ? elementOf(node.children[0]) : null; },
      get nextElementSibling() { return siblings[at + 1] ? elementOf(siblings[at + 1]!) : null; },
      getBoundingClientRect: () => {
        const i = pageNodes().indexOf(node);
        return { top: i * H - scrollY, bottom: (i + 1) * H - scrollY, left: 0, right: 800, height: H, width: 800 };
      },
      scrollIntoView: () => { scrollY = pageNodes().indexOf(node) * H; },
      node,
    };
  };
  const select = { value: '', listeners: [] as Array<() => void>, addEventListener: (_: string, f: () => void) => select.listeners.push(f) };
  const bar = { hidden: true, offsetHeight: 56 };
  const status = { textContent: '' };
  const main = {
    get firstElementChild() { return mainNodes[0] ? elementOf(mainNodes[0]) : null; },
    get firstChild() { return mainNodes[0] ? elementOf(mainNodes[0]) : null; },
    get innerHTML() { return mainNodes.map((n) => n.html).join(''); },
    removeChild: (el: { node: FakeNode }) => { mainNodes.splice(mainNodes.indexOf(el.node), 1); return el; },
    appendChild: (el: { node: FakeNode }) => { mainNodes.push(el.node); },
  };
  const attrs: Record<string, string> = {};
  const storage = { ...stored };
  const document = {
    getElementById: (id: string) => ({ 'pt-versions-data': { textContent: /id="pt-versions-data">(.*?)<\/script>/s.exec(page)![1]!.replace(/\\u003c/g, '<') }, 'pt-versions': bar, 'pt-version': select, 'pt-version-status': status })[id] ?? null,
    querySelector: () => main,
    querySelectorAll: () => templates.map((t) => ({ getAttribute: () => t.name, innerHTML: t.html })),
    createRange: () => ({ createContextualFragment: (html: string) => {
      const nodes = nodesFrom(html);
      const els = nodes.map(elementOf) as Array<{ node: FakeNode }>;
      return { get firstChild() { return els[0] ?? null; }, els, nodes };
    } }),
    dispatchEvent: (e: { type: string }) => { for (const f of listeners[e.type] ?? []) f(e); },
    addEventListener: (type: string, f: (e: unknown) => void) => { (listeners[type] ??= []).push(f); },
    documentElement: { setAttribute: (k: string, v: string) => { attrs[k] = v; } },
    body: { classList: { add: (c: string) => { attrs.bodyClass = c; } } },
  };
  // A fragment's nodes are walked with nextSibling.
  const origRange = document.createRange;
  document.createRange = () => ({ createContextualFragment: (html: string) => {
    const frag = origRange().createContextualFragment(html);
    frag.els.forEach((el, i) => Object.defineProperty(el, 'nextSibling', { get: () => frag.els[i + 1] ?? null }));
    return frag;
  } });
  const window = { innerWidth: 800, innerHeight: 800, scrollBy: (_x: number, y: number) => { scrollY = Math.max(0, scrollY + y); } };
  const location = { href, pathname: '/book.html', hash: '' };
  const history = { state: null, replaceState: (_s: unknown, _t: string, url: string) => { replaced.push(url); } };
  const localStorage = { getItem: (k: string) => storage[k] ?? null, setItem: (k: string, v: string) => { storage[k] = v; } };
  class CustomEvent { constructor(public type: string, public init?: unknown) {} }
  new Function('document', 'window', 'location', 'history', 'localStorage', 'CustomEvent', 'URL', VERSION_SWITCH_SCRIPT)(document, window, location, history, localStorage, CustomEvent, URL);
  return {
    select, bar, status, storage, replaced, attrs,
    shown: () => mainNodes.map((n) => n.html).join(''),
    pages: pageNodes,
    get scrollY() { return scrollY; },
    scrollTo: (y: number) => { scrollY = y; },
    change: (value: string) => { select.value = value; for (const f of select.listeners) f(); },
  };
}

describe('the version switcher (#1986)', () => {
  const page = render();
  const sources = { student: htmlVersionPageSources(student), teacher: htmlVersionPageSources(teacher) };

  it('shows itself, and switches the pages', () => {
    const b = browser(page, 'https://example.org/book.html');
    expect(b.bar.hidden).toBe(false);
    expect(b.attrs.bodyClass).toBe('pt-has-versions');
    expect(b.select.value).toBe('student');
    expect(b.shown()).not.toContain('>Tip<');
    b.change('teacher');
    expect(b.shown()).toContain('>Tip<');
    expect(b.pages().length).toBe(sources.teacher.length);
    expect(b.status.textContent).toBe("Now showing: Teacher's edition");
    expect(b.attrs['data-pt-version']).toBe('teacher');
    // The pictures named in the teacher's pages are the data URIs again.
    expect(b.shown()).not.toMatch(/pt-asset:\d/);
    expect(b.shown()).toContain(keyUri);
    expect(b.shown()).toContain(chartUri);
    b.change('student');
    expect(b.shown()).not.toContain('>Tip<');
    expect(b.pages().length).toBe(sources.student.length);
  });

  it('keeps the reader\'s place', () => {
    const b = browser(page, 'https://example.org/book.html');
    const at = sources.student.findIndex(([c, start]) => c === 0 && start > 0 && start > sources.student[1]![1]);
    b.scrollTo(at * 1000 + 250);
    b.change('teacher');
    // Its top, below the bar (or as far down as the page was).
    const landed = Math.floor((b.scrollY + 80) / 1000);
    const want = versionPlace(sources.student, sources.teacher, at, 0.25).index;
    expect(landed).toBe(want);
    // The page landed on starts at or before the text that was in view,
    // and the next one past it.
    const start = sources.student[at]![1];
    expect(sources.teacher[landed]![1]).toBeLessThanOrEqual(start);
    const next = sources.teacher[landed + 1];
    expect(next === undefined || next[0] !== 0 || next[1] > start).toBe(true);
    expect(sources.teacher[landed]![0]).toBe(0);
    expect(landed).toBeGreaterThan(at);
  });

  it('opens the version the address names, and keeps the choice in the address and the browser', () => {
    const b = browser(page, 'https://example.org/book.html?version=teacher#pt-p-0');
    expect(b.select.value).toBe('teacher');
    expect(b.shown()).toContain('>Tip<');
    b.change('student');
    expect(b.storage['postext.version:/book.html']).toBe('student');
    expect(b.replaced.at(-1)).toBe('https://example.org/book.html?version=student#pt-p-0');
    // The browser's choice, when the address names none (or one unknown).
    expect(browser(page, 'https://example.org/book.html', { 'postext.version:/book.html': 'teacher' }).select.value).toBe('teacher');
    expect(browser(page, 'https://example.org/book.html?version=nope', { 'postext.version:/book.html': 'teacher' }).select.value).toBe('teacher');
    expect(browser(page, 'https://example.org/book.html?version=nope').select.value).toBe('student');
  });
});

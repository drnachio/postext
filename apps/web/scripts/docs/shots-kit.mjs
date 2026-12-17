/**
 * What the Sandbox screenshot scripts of the docs share (#1068, #1730): the
 * river book's review page in three editions, the Review template, and the
 * helpers that open the Sandbox in its own origin per language, drive it
 * through its page tools (window.postextWebMcp) and its labels in that
 * language (messages/<locale>.json), and write each picture as WebP into
 * public/docs-shots/<locale>/.
 */
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const args = Object.fromEntries(process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith('--') ? [...acc, [a.slice(2), all[i + 1]]] : acc), []));
export const BASE = new URL(args.base ?? 'http://localhost:3112');
export const LOCALES = (args.locales ?? 'en,es,ca,fr,de,it,pt,zh,ja,ar,el,ru').split(',');
export const CHROME = process.env.COOKBOOK_CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
export const WEB = fileURLToPath(new URL('../../', import.meta.url));
export const OUT = join(WEB, 'public/docs-shots');
export const WORK = join(tmpdir(), 'postext-docs-shots');
mkdirSync(WORK, { recursive: true });

export const W = 1100, H = 707;
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const mm = (value) => ({ value, unit: 'mm' });
export const pt = (value) => ({ value, unit: 'pt' });

// ─── The book's words, per edition ───────────────────────────────────────────
export const TEXT = {
  en: {
    review: `::::page{template="review"}
# Check what you have learned

A river changes as it runs from the mountains to the sea. Read the boxes, then answer them in your own words.

:::frame{slot="remember" label="Remember"}
A spring gives a trickle, streams join into a river, and the river widens as it nears the sea.
:::

:::frame{slot="try" label="Try it"}
Draw a river from its spring to the sea. Write the names of the three courses on your drawing.
:::
::::`,
    tree: ['**A river** gives us', 'Water to drink and to water the fields', 'Power to turn a mill', 'A place to play and to paddle'],
    mapTitle: 'Along the river',
    mapText: 'The map shows the valley of the Aldara. Each note tells you about one place on it: follow its line to find the place.',
    spring: 'Spring', key: ['Town', 'River', 'Path'],
    notes: [['The dam', 'The dam holds the water back in a lake. In dry months it lets some out, so the river never runs empty.'],
      ['Molinar', 'Molinar grew round its bridge and its mill. The mill wheel turned with the water of the river.'],
      ['Aldamar', 'At Aldamar the river meets the sea. Fishing boats leave the harbour every morning.']],
    photosTitle: 'People and the river',
    photosText: 'People use the river in many ways. Look at the photos and say what each person is doing.',
    captions: ['Watering the fields', 'Grinding wheat', 'Paddling a canoe', 'Cleaning the banks'],
  },
  es: {
    review: `::::page{template="review"}
# Repasa lo aprendido

Un río cambia mientras baja de las montañas al mar. Lee los recuadros y respóndelos con tus propias palabras.

:::frame{slot="remember" label="Recuerda"}
Un manantial da un hilo de agua, los arroyos se unen en un río y el río se ensancha al acercarse al mar.
:::

:::frame{slot="try" label="Inténtalo"}
Dibuja un río desde su manantial hasta el mar. Escribe en tu dibujo el nombre de los tres cursos.
:::
::::`,
    tree: ['**Un río** nos da', 'Agua para beber y para regar los campos', 'Fuerza para mover un molino', 'Un sitio para jugar y remar'],
    mapTitle: 'A lo largo del río',
    mapText: 'El mapa muestra el valle del Aldara. Cada nota habla de un lugar del mapa: sigue su línea para encontrarlo.',
    spring: 'Nacimiento', key: ['Pueblo', 'Río', 'Camino'],
    notes: [['La presa', 'La presa retiene el agua en un lago. En los meses secos suelta un poco, y así el río nunca se queda vacío.'],
      ['Molinar', 'Molinar creció alrededor de su puente y de su molino. La rueda del molino giraba con el agua del río.'],
      ['Aldamar', 'En Aldamar el río llega al mar. Las barcas de pesca salen del puerto cada mañana.']],
    photosTitle: 'La gente y el río',
    photosText: 'La gente usa el río de muchas maneras. Mira las fotos y di qué hace cada persona.',
    captions: ['Regar los campos', 'Moler el trigo', 'Remar en piragua', 'Limpiar las orillas'],
  },
  ca: {
    review: `::::page{template="review"}
# Repassa el que has après

Un riu canvia mentre baixa de les muntanyes al mar. Llegeix els requadres i respon-los amb les teves paraules.

:::frame{slot="remember" label="Recorda"}
Una font dona un fil d'aigua, els rierols s'ajunten en un riu i el riu s'eixampla quan s'acosta al mar.
:::

:::frame{slot="try" label="Prova-ho"}
Dibuixa un riu des de la font fins al mar. Escriu al dibuix els noms dels tres cursos.
:::
::::`,
    tree: ['**Un riu** ens dona', 'Aigua per beure i per regar els camps', 'Força per moure un molí', 'Un lloc per jugar i remar'],
    mapTitle: 'Al llarg del riu',
    mapText: "El mapa mostra la vall de l'Aldara. Cada nota parla d'un lloc del mapa: segueix-ne la línia per trobar-lo.",
    spring: 'Font', key: ['Poble', 'Riu', 'Camí'],
    notes: [['La presa', "La presa reté l'aigua en un llac. Els mesos secs en deixa anar una mica, i així el riu no es queda mai buit."],
      ['Molinar', "Molinar va créixer al voltant del pont i del molí. La roda del molí girava amb l'aigua del riu."],
      ['Aldamar', 'A Aldamar el riu arriba al mar. Les barques de pesca surten del port cada matí.']],
    photosTitle: 'La gent i el riu',
    photosText: 'La gent fa servir el riu de moltes maneres. Mira les fotos i digues què fa cada persona.',
    captions: ['Regar els camps', 'Moldre el blat', 'Remar amb piragua', 'Netejar les ribes'],
  },
};
export const editionOf = (locale) => (locale === 'es' || locale === 'ca' ? locale : 'en');

export const REVIEW = { id: 'review', name: 'Review page',
  frames: [
    { name: 'title', style: 'portada', takes: 'h1' },
    { name: 'text', flow: true, width: 'fill', height: 'auto' },
    { name: 'remember', style: 'dato', width: 'fill', height: 'auto', minHeight: mm(30) },
    { name: 'try', style: 'actividad', width: 'fill', height: 'auto', minHeight: mm(30) },
  ],
  groups: [{ name: 'column', kind: 'stack', gap: mm(6), frames: ['title', 'text', 'remember', 'try'] }] };

// ─── In the page ──────────────────────────────────────────────────────────────
/** Helpers defined in the Sandbox page: its tools and a finder by label. */
function pageHelpers() {
  const T = (name, a = {}) => window.postextWebMcp.executeTool(name, a);
  const raw = async () => (await T('sandbox_read_text', {})).text.split('\n').map((l) => l.replace(/^\s*\d+\t/, '')).join('\n');
  const visible = (e) => e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden';
  /** The element whose aria-label, or own text, is `text`; `within` limits the search. */
  const find = (text, { within = document, tags = '*', last = false, panel = false } = {}) => {
    const all = [...within.querySelectorAll(tags)].filter((e) => visible(e) && (!panel || !e.closest('main')) && (e.getAttribute('aria-label') === text
      || (e.childElementCount === 0 && e.textContent.trim() === text)
      || (e.tagName === 'LABEL' && e.textContent.trim().startsWith(text) && e.textContent.trim().length < text.length + 16)
      || ([...e.childNodes].some((c) => c.nodeType === 3 && c.textContent.trim() === text))
      || (e.tagName === 'BUTTON' && e.textContent.trim() === text)));
    return last ? all[all.length - 1] : all[0];
  };
  const scrollTop = (el, pad = 8) => {
    let p = el.parentElement;
    while (p && !(p.scrollHeight > p.clientHeight + 4 && /(auto|scroll)/.test(getComputedStyle(p).overflowY))) p = p.parentElement;
    if (!p) { el.scrollIntoView({ block: 'start' }); return; }
    p.scrollTop += el.getBoundingClientRect().top - p.getBoundingClientRect().top - pad;
    p.dispatchEvent(new Event('scroll'));
  };
  window.__d4 = { T, raw, find, scrollTop };
}

export async function tool(page, name, a) {
  if (args.verbose) console.log(`    · ${name}`);
  const r = await page.evaluate((n, x) => window.__d4.T(n, x), name, a);
  if (r && r.ok === false) throw new Error(`${name}: ${r.error}`);
  return r;
}
export async function putTemplates(page, list) {
  const cur = (await tool(page, 'sandbox_get_config', { path: 'pageTemplates' })).set ?? [];
  const ids = new Set(list.map((t) => t.id));
  return tool(page, 'sandbox_set_config', { changes: [{ path: 'pageTemplates', value: [...cur.filter((t) => !ids.has(t.id)), ...list] }] });
}
export async function append(page, md) {
  const text = (await page.evaluate(() => window.__d4.raw())).replace(/\s+$/, '');
  return tool(page, 'sandbox_edit_text', { action: 'write', markdown: `${text}\n\n${md.trim()}\n` });
}
/** Clicks the element labelled `text`; scrolls it to the top of its panel first when `top`. */
export async function click(page, text, opts = {}) {
  const ok = await page.evaluate((t, o) => {
    const el = window.__d4.find(t, o);
    if (!el) return false;
    if (o.top) window.__d4.scrollTop(el); else el.scrollIntoView({ block: 'center' });
    el.click();
    return true;
  }, text, opts);
  if (!ok) throw new Error(`nothing labelled “${text}”`);
  await sleep(opts.wait ?? 700);
}
export async function scrollTo(page, text, opts = {}) {
  const ok = await page.evaluate((t, o) => {
    const el = window.__d4.find(t, o);
    if (!el) return false;
    window.__d4.scrollTop(el, o.pad ?? 8);
    return true;
  }, text, opts);
  if (!ok) throw new Error(`nothing labelled “${text}” to scroll to`);
  await page.mouse.move(200, 400);
  await page.mouse.wheel({ deltaY: 1 });
  await sleep(1200);
}
/** Clicks the middle of a frame on the canvas, found by its name in the Design marks. */
export async function pickFrame(page, name) {
  const box = await page.evaluate((n) => {
    const t = [...document.querySelectorAll('main text')].find((e) => e.textContent.trim() === n);
    if (!t) return null;
    const b = t.parentElement.getBoundingClientRect();
    return { x: b.x + b.width / 2, y: b.y + b.height / 2 + 6 };
  }, name);
  if (!box) throw new Error(`no frame ${name} on the page`);
  await page.mouse.click(box.x, box.y);
  await sleep(900);
}
export async function ready(page) {
  for (let i = 0; i < 120; i++) {
    const s = await page.evaluate(() => window.postextWebMcp && window.__d4 ? window.__d4.T('sandbox_get_state', {}) : null).catch(() => null);
    if (s?.ready) return s;
    await sleep(500);
  }
  throw new Error('the Sandbox did not get ready');
}
/** Writes the page (or the PNG `from`, when given) as public/docs-shots/<locale>/<name>.webp. */
export async function shoot(page, locale, name, { from } = {}) {
  let png = from;
  if (!png) {
    await page.mouse.move(W - 4, H - 4);
    await sleep(500);
    png = join(WORK, `${locale}-${name}.png`);
    await page.screenshot({ path: png });
  }
  const dir = join(OUT, locale);
  mkdirSync(dir, { recursive: true });
  const small = join(WORK, `${locale}-${name}-1x.png`);
  execFileSync('magick', [png, '-resize', `${W}x`, '-strip', small]);
  execFileSync('cwebp', ['-quiet', '-q', '82', small, '-o', join(dir, `${name}.webp`)]);
  console.log(`  ${locale}/${name}.webp`);
}

// ─── One language ─────────────────────────────────────────────────────────────
export function labelsOf(locale) {
  const m = JSON.parse(readFileSync(join(WEB, 'messages', `${locale}.json`), 'utf8'));
  return { ...m.Sandbox, rejectAll: m.CookieBanner?.rejectAll };
}

/** A fresh browser context on `<locale>-<tag>.localhost` (or the deployed site), its Sandbox open at `hash`. */
export async function openPage(browser, locale, hash, { tag = 'd4', viewport = { width: W, height: H, deviceScaleFactor: 2 } } = {}) {
  const context = await browser.createBrowserContext();
  const page = await context.newPage();
  await page.setViewport(viewport);
  // A deployed site (--base https://postext.dev) has one origin; the context is fresh either way.
  const origin = BASE.hostname === 'localhost' ? `${BASE.protocol}//${locale}-${tag}.localhost:${BASE.port}` : BASE.origin;
  await page.goto(`${origin}/${locale}/sandbox${hash}`, { waitUntil: 'domcontentloaded', timeout: 180000 });
  for (let i = 0; i < 240 && !(await page.evaluate(() => !!window.postextWebMcp)); i++) await sleep(500);
  // The dev server's own badge ("Compiling…") is no part of the Sandbox.
  await page.addStyleTag({ content: 'nextjs-portal { display: none !important; }' });
  await page.evaluate(pageHelpers);
  return { context, page };
}

export async function rejectCookies(page, L) {
  if (!L.rejectAll) return;
  await page.evaluate((t) => [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === t)?.click(), L.rejectAll);
  await sleep(300);
}

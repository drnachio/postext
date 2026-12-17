/**
 * Captures the Sandbox screenshots of the step-by-step guides that
 * capture-composed-shots.mjs does not take (#1730): Composed-page books
 * §3–7 (fill, anchor, map, translate, checks, select), Moving a book to
 * composed pages (move, move-before-after) and the Sandbox page
 * (sandbox-layout, sandbox-phone), one set per interface language, into
 * public/docs-shots/<locale>/.
 *
 *   node scripts/docs/capture-guide-shots.mjs --base http://localhost:3112 [--locales en,es] [--shots fill,map]
 *
 * Same needs as capture-composed-shots.mjs: a running `next dev` of this
 * app, a current Chrome, `magick` and `cwebp`. The book is the Cookbook's
 * children's textbook (recipe 156) in English, as the guides' links open it;
 * the translated edition is the Spanish one the guide shows.
 */
import { join } from 'node:path';
import { rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import puppeteer from 'puppeteer-core';
import {
  args, LOCALES, CHROME, WORK, W, H, sleep, TEXT, REVIEW, tool, putTemplates, append, click,
  ready, shoot, labelsOf, openPage, rejectCookies,
} from './shots-kit.mjs';

const SHOTS = new Set((args.shots ?? 'sandbox-layout,sandbox-phone,fill,anchor,map,translate,checks,select,move,move-before-after').split(','));
const RIVER = '#recipe=children-textbook-pages&lang=en';

/** Guide §6: more text than the remember box of the translated page holds. */
const LONG_ES = `Un río se forma con muchos arroyos pequeños. Cada uno nace en un manantial, un lugar del terreno por donde sale el agua y baja por la pendiente. Los arroyos se juntan y forman un arroyo mayor, y los arroyos mayores se juntan y forman un río. En las montañas el río es estrecho, frío y rápido. Arrastra piedras que ruedan por su cauce y se pulen unas a otras. Más abajo, donde la pendiente es más suave, el río avanza más despacio y las piedras se quedan en el fondo. El barro y la arena se amontonan en las curvas y forman tierra llana a los dos lados, donde los agricultores cultivan hortalizas y frutales. En la llanura el río es ancho y tranquilo. Dibuja grandes meandros que cambian un poco después de cada crecida. Cerca del mar el agua dulce se mezcla con la salada y el río termina en una desembocadura ancha por la que entran y salen los barcos. Cada río tiene un nombre, y cada pueblo de sus orillas tiene una historia que contar sobre él. El agua de un río trabaja mientras avanza. Desgasta la roca, arrastra arena y tierra y alimenta las plantas de sus orillas.

Las personas viven junto a los ríos desde hace miles de años. Bebían su agua, pescaban y navegaban de un pueblo a otro. Más tarde construyeron molinos, para que el agua al caer moviera una rueda y moliera el grano. Hoy los ríos también nos dan el agua que usamos en casa y la que llega a nuestros campos.

Un río limpio está lleno de vida. En él nadan peces, en las zonas poco profundas viven ranas e insectos y entre los carrizos de la orilla anidan las aves. Cuando se deja basura junto al agua, o se vierte agua sucia en ella, todo eso corre peligro. Por eso cuidamos nuestros ríos y mantenemos limpias sus orillas.

Hay ríos cortos y ríos muy largos. Los más largos cruzan países enteros, y algunos cruzan varios. En su camino se encuentran con otros ríos, que se llaman sus afluentes. Cada afluente aporta su propia agua, así que el río es cada vez más ancho y más hondo. El lugar donde el río llega a un lago o al mar se llama desembocadura. Algunas desembocaduras son estrechas, con corrientes fuertes, y otras se abren en marismas llenas de aves y juncos.

Un río también cambia con las estaciones. En primavera la nieve de las montañas se derrite y el agua baja con fuerza; en verano el cauce se queda casi seco y asoman las piedras. En otoño vuelven las lluvias y el río crece otra vez, de color marrón por la tierra que arrastra. En invierno, arriba en las montañas, el agua se queda quieta, convertida en hielo y en nieve, y espera a la primavera siguiente para bajar de nuevo hacia el mar.`;

/** Sandbox §The screen: the Text panel beside the map spread. */
async function layout(browser, locale) {
  if (!SHOTS.has('sandbox-layout')) return;
  const L = labelsOf(locale);
  const { context, page } = await openPage(browser, locale, RIVER, { tag: 'g1' });
  await ready(page);
  await rejectCookies(page, L);
  await tool(page, 'sandbox_set_view', { mode: 'content', panel: 'markdown', viewer: 'canvas', pages: 'spread', fit: 'width', sidebarWidth: 30 });
  await sleep(1500);
  await tool(page, 'sandbox_set_view', { goTo: { page: 6 } });
  await sleep(2500);
  await shoot(page, locale, 'sandbox-layout');
  await context.close();
}

/** Sandbox §On a phone: the canvas and the Text panel, side by side. */
async function phone(browser, locale) {
  if (!SHOTS.has('sandbox-phone')) return;
  const L = labelsOf(locale);
  const PW = 325;
  const { context, page } = await openPage(browser, locale, RIVER, {
    tag: 'g2', viewport: { width: PW, height: H, deviceScaleFactor: 2, isMobile: true, hasTouch: true } });
  await ready(page);
  await rejectCookies(page, L);
  await tool(page, 'sandbox_set_view', { mode: 'content', panel: 'none', viewer: 'canvas', pages: 'single', fit: 'width', goTo: { page: 6 } });
  await sleep(2500);
  const a = join(WORK, `${locale}-phone-a.png`), b = join(WORK, `${locale}-phone-b.png`);
  await page.screenshot({ path: a });
  await tool(page, 'sandbox_set_view', { panel: 'markdown' });
  await sleep(1500);
  await page.screenshot({ path: b });
  await context.close();
  const out = join(WORK, `${locale}-sandbox-phone.png`);
  execFileSync('magick', ['-size', `${W * 2}x${H * 2}`, 'xc:white', a, '-geometry', '+300+0', '-composite', b, '-geometry', '+1250+0', '-composite', out]);
  await shoot(page, locale, 'sandbox-phone', { from: out });
}

/** Composed-page books §3–7, one step after the other in the same book. */
async function river(browser, locale) {
  if (!['fill', 'anchor', 'map', 'translate', 'checks', 'select'].some((s) => SHOTS.has(s))) return;
  const L = labelsOf(locale);
  const { context, page } = await openPage(browser, locale, RIVER, { tag: 'g3' });
  await ready(page);
  await rejectCookies(page, L);
  const raw = () => page.evaluate(() => window.__d4.raw());
  /** Puts the review page's opening line in the editor, the whole page in view under it. */
  const fence = async () => {
    await tool(page, 'sandbox_edit_text', { action: 'select', text: '::::page{template="review"}' });
    await page.evaluate(() => {
      const line = [...document.querySelectorAll('.cm-activeLine, .cm-line')].find((e) => e.textContent.includes('::::page{template="review"}'));
      const sc = line?.closest('.cm-scroller');
      if (sc) sc.scrollTop += line.getBoundingClientRect().top - sc.getBoundingClientRect().top - sc.clientHeight * 0.45;
    });
    await sleep(600);
  };
  const single = async (panel, pageNo, extra = {}) => {
    await tool(page, 'sandbox_set_view', { mode: 'content', panel, viewer: 'canvas', pages: 'single', fit: 'height', ...extra });
    await sleep(1200);
    await tool(page, 'sandbox_set_view', { goTo: { page: pageNo } });
    await sleep(1800);
  };

  // §2–3: the review template and its page.
  await putTemplates(page, [REVIEW]);
  const reviewPage = (await append(page, TEXT.en.review)).book.pages;
  if (SHOTS.has('fill')) {
    await single('markdown', reviewPage, { sidebarWidth: 45 });
    await fence();
    await sleep(1200);
    await shoot(page, locale, 'fill');
  }

  // §4: the stone bridge, a label in the text and an anchor of the picture.
  let text = await raw();
  const bajo = text.indexOf('{at="bajo"}');
  const eol = text.indexOf('\n', bajo);
  await tool(page, 'sandbox_edit_text', { action: 'write', markdown: `${text.slice(0, eol)}\n::label[Stone bridge]{at="bridge"}${text.slice(eol)}` });
  const { resource } = await tool(page, 'sandbox_list_assets', { kind: 'resources', id: 'mapa' });
  const anchors = (resource.anchors ?? []).filter((a) => a.id !== 'bridge');
  if (anchors.length < 5) throw new Error(`mapa has ${anchors.length} anchors`);
  await tool(page, 'sandbox_save_resource', { id: 'mapa', marks: { anchors: [...anchors, { id: 'bridge', x: 0.468, y: 0.552, style: 'pueblo' }] } });
  if (SHOTS.has('anchor')) {
    await tool(page, 'sandbox_set_view', { mode: 'content', panel: 'resources', resource: 'mapa', sidebarWidth: 30 });
    await sleep(1000);
    await click(page, L.resourceLabelAnchorsEdit, { tags: 'button', wait: 1500 });
    await page.evaluate(() => {
      const dlg = document.querySelector('[role=dialog]') ?? document;
      [...dlg.querySelectorAll('*')].find((e) => e.childElementCount === 0 && e.textContent.trim() === 'bridge')?.click();
    });
    await sleep(900);
    // The bridge's card from its name down (its Label style in view), no focus ring or tooltip.
    await page.evaluate(() => {
      const dlg = document.querySelector('[role=dialog]') ?? document;
      const name = [...dlg.querySelectorAll('input')].find((i) => i.value === 'bridge');
      if (name) window.__d4.scrollTop(name, 16);
      document.activeElement?.blur();
    });
    await sleep(900);
    await shoot(page, locale, 'anchor');
    await page.keyboard.press('Escape');
    await sleep(600);
  }
  if (SHOTS.has('map')) {
    await tool(page, 'sandbox_set_view', { mode: 'content', panel: 'none', viewer: 'canvas', pages: 'spread', fit: 'width' });
    await sleep(1500);
    await tool(page, 'sandbox_set_view', { goTo: { page: 6 } });
    await sleep(2500);
    await shoot(page, locale, 'map');
  }

  // §5: the book's Spanish edition (the sample already has one, so the
  // guide's Add a language is not needed), its review page translated.
  if (!['translate', 'checks', 'select'].some((s) => SHOTS.has(s))) { await context.close(); return; }
  const { book } = await tool(page, 'sandbox_get_state', {});
  await tool(page, 'sandbox_manage_books', { action: 'open', kind: book.kind, id: book.id, language: 'es' });
  await ready(page);
  await putTemplates(page, [REVIEW]);
  const esPage = (await append(page, TEXT.es.review)).book.pages;
  if (SHOTS.has('translate')) {
    await single('markdown', esPage, { sidebarWidth: 45 });
    await fence();
    await sleep(1200);
    await shoot(page, locale, 'translate');
  }

  // §6: a remember box that does not fit, in the Checks panel.
  const short = 'Un manantial da un hilo de agua, los arroyos se unen en un río y el río se ensancha al acercarse al mar.';
  text = await raw();
  await tool(page, 'sandbox_edit_text', { action: 'write', markdown: text.replace(short, LONG_ES) });
  await tool(page, 'sandbox_set_view', { fitMarks: 'problems' });
  await single('warnings', esPage, { sidebarWidth: 36 });
  await sleep(1500);
  if (SHOTS.has('checks')) await shoot(page, locale, 'checks');

  // §7: the box continued on the next page, the try box selected.
  if (SHOTS.has('select')) {
    await click(page, L.warningsFitFixContinue, { tags: 'button', wait: 1200 });
    await click(page, L.proposalConfirmButton, { tags: 'button', wait: 2500 });
    await single('markdown', esPage, { sidebarWidth: 36 });
    await tool(page, 'sandbox_edit_text', { action: 'select', text: 'Dibuja un río desde su manantial hasta el mar.' });
    await sleep(1500);
    await shoot(page, locale, 'select');
  }
  await context.close();
}

/** Moving a book to composed pages: the dialog, at its top and at its foot. */
async function move(browser, locale) {
  if (!SHOTS.has('move') && !SHOTS.has('move-before-after')) return;
  const L = labelsOf(locale);
  const { context, page } = await openPage(browser, locale, '', { tag: 'g4' });
  await ready(page);
  await rejectCookies(page, L);
  const origin = new URL(page.url()).origin;
  await tool(page, 'sandbox_import', { format: 'postext', file: { url: `${origin}/docs-examples/our-world-before.postext` } });
  await ready(page);
  await tool(page, 'sandbox_set_view', { mode: 'content', panel: 'warnings', viewer: 'canvas', pages: 'single', fit: 'height', sidebarWidth: 30 });
  await sleep(2000);
  await click(page, L.textMigrationOffer, { tags: 'button', wait: 4000 });
  if (SHOTS.has('move')) await shoot(page, locale, 'move');
  await page.evaluate(() => {
    const dlg = document.querySelector('[role=dialog]');
    for (const e of dlg.querySelectorAll('*')) if (e.scrollHeight > e.clientHeight + 4 && /(auto|scroll)/.test(getComputedStyle(e).overflowY)) e.scrollTop = e.scrollHeight;
  });
  await sleep(1500);
  if (SHOTS.has('move-before-after')) await shoot(page, locale, 'move-before-after');
  await context.close();
}

const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--no-first-run', '--hide-scrollbars'], protocolTimeout: 600000 });
try {
  for (const locale of LOCALES) {
    console.log(locale);
    await layout(browser, locale);
    await phone(browser, locale);
    await river(browser, locale);
    await move(browser, locale);
  }
} finally {
  await browser.close();
  if (!args.keep) rmSync(WORK, { recursive: true, force: true });
}

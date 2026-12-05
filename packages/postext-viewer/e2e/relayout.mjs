// A new layout in the viewer (#1789): a chapter of about thirty pages is
// edited and laid out again on the layout worker, and the viewer is given
// each new state in one call. What is checked: only the changed pages are
// painted, no page box is replaced, the scroll stays, no frame shows a
// blank page, and what the call costs.
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const median = (list) => [...list].sort((a, b) => a - b)[Math.floor(list.length / 2)];

export async function relayoutChecks({ open, step, frames: framesDir }) {
  const page = await open('chapter.html');
  /** Run `fn` in the page with `window.e2e` and the scroller. */
  const inPage = (fn, ...args) => page.evaluate(`(${fn})(window.e2e, document.querySelector('.pv-scroll'), ...${JSON.stringify(args)})`);
  /** Scroll to a point `share` of the way down a page and let it paint. */
  const goTo = async (pageIndex, share = 0.4) => {
    await inPage((e, sc, i, sh) => {
      const el = e.viewer.pageElement(i);
      sc.scrollTop = el.offsetTop + el.offsetHeight * sh;
    }, pageIndex, share);
    await sleep(250);
  };
  /** Forget what was logged, and remember the page boxes there are. */
  const mark = () => inPage((e) => {
    e.log.length = e.mounted.length = e.layerPaints.length = 0;
    window.boxes = [...document.querySelectorAll('.pv-page')];
  });
  /** What happened since `mark`. */
  const since = () => inPage((e, sc) => {
    const boxes = [...document.querySelectorAll('.pv-page')];
    const of = (type) => e.log.filter((l) => l.type === type).map((l) => l.event);
    return {
      top: sc.scrollTop,
      sameBoxes: window.boxes.every((b, i) => b === boxes[i]) && boxes.slice(0, window.boxes.length).every((b, i) => b === window.boxes[i]),
      open: boxes.map((b, i) => (b.querySelector('canvas') ? i : -1)).filter((i) => i >= 0),
      change: of('documentchange').at(-1),
      changes: of('documentchange').length,
      renders: of('render').map((r) => r.pageIndex).sort((a, b) => a - b),
      selections: of('selectionchange').length,
      mounted: [...e.mounted].sort((a, b) => a - b),
      layerPaints: [...new Set(e.layerPaints)].sort((a, b) => a - b),
      pages: e.pages,
    };
  });
  const pages = await inPage((e) => e.pages);

  await step(`lays out a chapter of ${pages} pages on the worker`, async () => {
    assert.ok(pages >= 24 && pages <= 36, `pages ${pages}`);
  });

  await step('a one-letter edit paints the changed pages only, keeps every box and the scroll', async () => {
    await goTo(13);
    await mark();
    const top = await inPage((e, sc) => sc.scrollTop);
    await inPage(async (e) => {
      const o = e.offsetOn(13, 0.7);
      await e.edit({ start: o, end: o }, 'x');
    });
    await sleep(250);
    const now = await since();
    assert.equal(now.changes, 1);
    assert.ok(now.change.repainted.includes(13), `repainted ${now.change.repainted}`);
    assert.ok(now.change.repainted.length <= 3, `repainted ${now.change.repainted}`);
    assert.equal(now.change.kept.length + now.change.repainted.length, pages);
    assert.deepEqual(now.change.added, []);
    assert.deepEqual(now.change.removed, []);
    // Painted: the changed pages that are near the view, and no other.
    assert.deepEqual(now.renders, now.change.repainted.filter((i) => now.open.includes(i)));
    assert.equal(now.top, top, 'the scroll moved');
    assert.ok(now.sameBoxes, 'a page box was replaced');
    // The host's own DOM is mounted again on the changed pages only.
    assert.deepEqual(now.mounted, now.renders);
  });

  await step('no frame across ten relayouts shows a blank page', async () => {
    await goTo(13);
    const client = await page.createCDPSession();
    const shots = [];
    client.on('Page.screencastFrame', (f) => {
      shots.push(f.data);
      client.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {});
    });
    // In the page, on every animation frame: the paintings of the pages in view.
    await inPage((e, sc) => {
      const probe = document.createElement('canvas');
      probe.width = probe.height = 48;
      const ctx = probe.getContext('2d', { willReadFrequently: true });
      window.inkLog = [];
      window.inkWatch = true;
      const tick = () => {
        if (!window.inkWatch) return;
        const view = sc.getBoundingClientRect();
        for (const box of document.querySelectorAll('.pv-page')) {
          const r = box.getBoundingClientRect();
          if (r.bottom < view.top + 40 || r.top > view.bottom - 40) continue;
          const canvas = box.querySelector('canvas');
          let ink = 0;
          if (canvas && canvas.width > 0) {
            ctx.fillStyle = '#fff';
            ctx.fillRect(0, 0, 48, 48);
            ctx.drawImage(canvas, 0, 0, 48, 48);
            const data = ctx.getImageData(0, 0, 48, 48).data;
            for (let i = 0; i < data.length; i += 4) if (data[i] + data[i + 1] + data[i + 2] < 720) ink++;
          }
          window.inkLog.push({ page: Number(box.dataset.page), ink });
        }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
    await client.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
    await sleep(120);
    for (let k = 0; k < 10; k++) {
      await inPage(async (e) => {
        const o = e.offsetOn(13, 0.6);
        await e.edit({ start: o, end: o }, 'n');
      });
      await sleep(30);
    }
    await sleep(250);
    await client.send('Page.stopScreencast');
    await client.detach();
    const inks = await inPage(() => {
      window.inkWatch = false;
      return window.inkLog;
    });
    assert.ok(inks.length > 20, `frames watched ${inks.length}`);
    const least = Math.min(...inks.map((s) => s.ink));
    assert.ok(least > 40, `a page in view had no painting on a frame (ink ${least} of 2304 samples)`);
    // The frames Chrome showed: the share of dark pixels on the sheet.
    assert.ok(shots.length >= 3, `frames shown ${shots.length}`);
    const dark = await page.evaluate(async (list) => {
      const out = [];
      for (const b64 of list) {
        const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
        const c = new OffscreenCanvas(bitmap.width, bitmap.height);
        const ctx = c.getContext('2d');
        ctx.drawImage(bitmap, 0, 0);
        // The middle of the window: the text of the pages in view.
        const w = Math.floor(bitmap.width * 0.5);
        const data = ctx.getImageData(Math.floor(bitmap.width * 0.25), 0, w, bitmap.height).data;
        let n = 0;
        for (let i = 0; i < data.length; i += 4) if (data[i] + data[i + 1] + data[i + 2] < 384) n++;
        out.push(n / (data.length / 4));
      }
      return out;
    }, shots);
    const usual = median(dark);
    assert.ok(Math.min(...dark) > usual * 0.8, `a frame was shown with less text than the others: ${dark.map((d) => d.toFixed(4)).join(' ')}`);
    if (framesDir) {
      mkdirSync(framesDir, { recursive: true });
      shots.forEach((b64, i) => writeFileSync(path.join(framesDir, `frame-${String(i).padStart(3, '0')}.png`), Buffer.from(b64, 'base64')));
      console.log(`     ${shots.length} frames in ${framesDir}`);
    }
    console.log(`     ${shots.length} frames shown, ${inks.length} paintings watched, least ink ${least}/2304`);
  });

  await step('setDocument with one changed page takes under 2 ms without the painting', async () => {
    await goTo(13);
    const runs = [];
    for (let k = 0; k < 9; k++) {
      runs.push(await inPage(async (e) => {
        const o = e.offsetOn(13, 0.5);
        const r = await e.edit({ start: o, end: o }, 'e');
        return { ...r, repainted: e.log.filter((l) => l.type === 'documentchange').at(-1).event.repainted.length };
      }));
      await sleep(60);
    }
    const one = runs.filter((r) => r.repainted === 1);
    assert.ok(one.length >= 5, `edits that changed one page: ${one.length} of ${runs.length}`);
    const ms = median(one.map((r) => r.withoutPaintMs));
    console.log(`     setDocument, 1 changed page of ${pages}: ${ms.toFixed(2)} ms without the painting (median of ${one.length}; the painting ${median(one.map((r) => r.paintMs)).toFixed(2)} ms, the layout on the worker ${median(one.map((r) => r.layoutMs)).toFixed(1)} ms)`);
    assert.ok(ms < 2, `${ms.toFixed(2)} ms`);
  });

  await step('whole new documents keep the pages that are equal', async () => {
    await goTo(13);
    // A first document without tapes, so that the next one shares no object with it.
    await inPage((e) => e.show(e.md, { tapes: false }));
    await sleep(200);
    await mark();
    const top = await inPage((e, sc) => sc.scrollTop);
    const run = await inPage(async (e) => {
      const o = e.offsetOn(13, 0.7);
      const before = e.viewer.document.pages[0];
      const r = await e.edit({ start: o, end: o }, 'w', { tapes: false });
      return { ...r, fresh: e.viewer.document.pages[0] !== before };
    });
    await sleep(250);
    const now = await since();
    assert.ok(run.fresh, 'the document shares pages with the one before');
    assert.ok(now.change.repainted.includes(13) && now.change.repainted.length <= 3, `repainted ${now.change.repainted}`);
    assert.equal(now.change.kept.length + now.change.repainted.length, pages);
    assert.deepEqual(now.renders, now.change.repainted.filter((i) => now.open.includes(i)));
    assert.equal(now.top, top);
    assert.ok(now.sameBoxes);
    assert.deepEqual(now.mounted, now.renders);
    console.log(`     setDocument comparing ${pages} whole pages: ${run.withoutPaintMs.toFixed(2)} ms without the painting`);
    // Back to tapes for the checks that follow.
    await inPage((e) => e.show(e.md));
  });

  await step('one call sets the document, the selection and the marks, and paints once', async () => {
    await goTo(13);
    await inPage((e) => {
      const o = e.offsetOn(12, 0.5);
      e.marks([{ id: 'far', kind: 'highlight', range: { start: o, end: o + 12 } }]);
    });
    await sleep(100);
    await mark();
    const out = await inPage(async (e) => {
      const o = e.offsetOn(13, 0.7);
      const far = e.viewer.annotations[0];
      const near = { id: 'near', kind: 'underline', range: { start: o + 1, end: o + 9 } };
      await e.edit({ start: o, end: o }, 'q', { selection: { start: o + 1, end: o + 1 + 5 }, annotations: [far, near] });
      return { selection: e.viewer.selection, wanted: { start: o + 1, end: o + 6 }, marks: e.viewer.annotations.map((a) => a.id) };
    });
    await sleep(250);
    const now = await since();
    assert.deepEqual(out.selection, out.wanted);
    assert.deepEqual(out.marks, ['far', 'near']);
    assert.equal(now.selections, 1);
    assert.equal(now.changes, 1);
    // The layer painted on the changed pages; page 12, kept with its mark where it was, was left alone.
    assert.deepEqual(now.layerPaints, now.renders);
    assert.ok(!now.layerPaints.includes(12));
    assert.deepEqual(now.mounted, now.renders);
    const stops = await page.$$eval('.pv-mark', (els) => els.map((el) => el.dataset.annotation).sort());
    assert.deepEqual(stops, ['far', 'near']);
    await inPage((e) => e.viewer.setDocument(e.viewer.document, { selection: null, annotations: [] }));
  });

  await step('text added and removed before the view leaves it on what was being read', async () => {
    await goTo(20, 0.3);
    const before = await inPage((e, sc) => {
      const view = sc.getBoundingClientRect();
      const o = e.offsetOn(20, 0.36);
      const r = e.viewer.rangeRects({ start: o, end: o + 1 })[0];
      window.readAt = o;
      return { y: e.viewer.pageToClient(r.pageIndex, r.rect.x, r.rect.y).y - view.top, page: r.pageIndex, pages: e.pages };
    });
    assert.ok(before.y > 0 && before.y < 400, `the line watched is at ${before.y}`);
    await mark();
    // A page and a half of paragraphs, after a paragraph of page 2.
    const added = await inPage(async (e) => {
      const from = e.md.indexOf('\n\n', e.offsetOn(2, 0.5));
      const paragraph = e.md.slice(e.md.indexOf('Lin Tai-yü'), e.md.indexOf('\n\n', e.md.indexOf('Lin Tai-yü')));
      const text = `\n\n${paragraph}`.repeat(4);
      window.addedAt = { start: from, end: from + text.length };
      await e.edit({ start: from, end: from }, text);
      return text.length;
    });
    await sleep(300);
    const where = (shift) => inPage((e, sc, by) => {
      const view = sc.getBoundingClientRect();
      const r = e.viewer.rangeRects({ start: window.readAt + by, end: window.readAt + by + 1 })[0];
      return { y: e.viewer.pageToClient(r.pageIndex, r.rect.x, r.rect.y).y - view.top, page: r.pageIndex, pages: e.pages, shown: e.viewer.pageIndex };
    }, shift);
    const grown = await where(added);
    const now = await since();
    assert.ok(grown.pages > before.pages, `pages ${before.pages} → ${grown.pages}`);
    assert.equal(now.change.added.length, grown.pages - before.pages);
    assert.ok(grown.page > before.page, `the line stayed on page ${grown.page}`);
    assert.ok(Math.abs(grown.y - before.y) <= 1, `the line read moved from ${before.y} to ${grown.y}`);
    assert.ok(now.sameBoxes, 'a page box was replaced');
    await mark();
    await inPage((e) => e.edit(window.addedAt, ''));
    await sleep(300);
    const shrunk = await where(0);
    const then = await since();
    assert.equal(shrunk.pages, before.pages);
    assert.equal(then.change.removed.length, grown.pages - before.pages);
    assert.equal(shrunk.page, before.page);
    assert.ok(Math.abs(shrunk.y - before.y) <= 1, `the line read moved from ${before.y} to ${shrunk.y}`);
    console.log(`     ${grown.pages - before.pages} pages added and removed before the view; the line read moved ${Math.abs(grown.y - before.y).toFixed(2)} and ${Math.abs(shrunk.y - before.y).toFixed(2)} px`);
  });

  await step('a page added at the end leaves the view where it is', async () => {
    await goTo(pages - 1, 0.1);
    await mark();
    const top = await inPage((e, sc) => sc.scrollTop);
    const grew = await inPage(async (e) => {
      const paragraph = e.md.slice(e.md.indexOf('Lin Tai-yü'), e.md.indexOf('\n\n', e.md.indexOf('Lin Tai-yü')));
      const text = `\n\n${paragraph}`.repeat(4);
      const end = e.md.trimEnd().length;
      window.addedAt = { start: end, end: end + text.length };
      await e.edit({ start: end, end }, text);
      return e.pages;
    });
    await sleep(250);
    const now = await since();
    assert.ok(grew > pages, `pages ${grew}`);
    assert.equal(now.top, top);
    await inPage((e) => e.edit(window.addedAt, ''));
    await sleep(250);
    assert.equal((await since()).top, top);
  });

  await step('reveal: "page" scrolls to the top of the page in view, as 0.2 did', async () => {
    await goTo(9, 0.5);
    const top = await inPage(async (e, sc) => {
      const o = e.offsetOn(9, 0.7);
      await e.edit({ start: o, end: o }, 'r', { reveal: 'page' });
      return { top: sc.scrollTop, page: e.viewer.pageElement(9).offsetTop };
    });
    assert.ok(Math.abs(top.top - (top.page - 16)) <= 1, `scroll ${top.top}, page at ${top.page}`);
  });

  await step('the call of 0.2 with the document shown paints every page near the view again', async () => {
    await goTo(13);
    await mark();
    const top = await inPage((e, sc) => {
      e.viewer.setDocument(e.viewer.document, e.md);
      return sc.scrollTop;
    });
    await sleep(300);
    const now = await since();
    assert.deepEqual(now.renders, now.open);
    assert.equal(now.change.kept.length, 0);
    assert.equal(now.top, top);
    assert.ok(now.sameBoxes);
  });

  await page.close();
}

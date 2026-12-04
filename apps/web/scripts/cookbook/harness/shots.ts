// Pictures of a developer recipe's running pen (`capture.shots`, #1781):
// the pen as it opens, then each state its `kitShots` hands over, run in
// order, each photographed at the viewport and DPR 2 the page opened with.
import type { Page } from "puppeteer-core";
import type { RecipeMeta } from "../../../src/lib/cookbook/types.ts";

/** One picture: the full image (at most `SHOT_WIDTH` px wide) and its
 *  thumbnail for the strip under it. */
export interface RenderedShot {
  w: number;
  h: number;
  full: Buffer;
  thumb: Buffer;
  png: Buffer | null;
}

/** The widest picture the recipe page shows (it lays it out at ≤ 72 rem,
 *  so this is sharp on a 2× screen). */
export const SHOT_WIDTH = 1600;
export const SHOT_THUMB_WIDTH = 360;
/** After a state: the viewer's scroll, a popover's fade. */
const SETTLE_MS = 450;

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Every picture of `capture.shots`, or the message of the first that failed. */
export async function takeShots(
  page: Page,
  meta: RecipeMeta,
  opts: { png: boolean; frames: () => Promise<unknown> },
): Promise<{ shots: RenderedShot[]; error: string | null }> {
  const shots: RenderedShot[] = [];
  for (const [i, shot] of (meta.capture.shots ?? []).entries()) {
    const at = `capture.shots[${i}]`;
    if (shot.state) {
      // The state goes in as an argument, never spliced into the code.
      const failed = (await page.evaluate(async (state: string) => {
        const states = (window as unknown as { __cbShots?: Record<string, () => unknown> }).__cbShots;
        if (!states) return "the pen hands kitShots no states";
        if (typeof states[state] !== "function") return `kitShots has no state "${state}"`;
        try {
          await states[state]();
          return null;
        } catch (error) {
          return String((error as Error)?.message ?? error);
        }
      }, shot.state)) as string | null;
      if (failed) return { shots, error: `${at}: ${failed}` };
    }
    await opts.frames();
    await sleep(SETTLE_MS);
    const selector = shot.selector ?? meta.capture.selector ?? "#pages";
    const png = await elementPng(page, selector);
    if (!png) return { shots, error: `${at}: the selector matches nothing visible: ${selector}` };
    const encoded = (await page.evaluate(encodeInPage, png, SHOT_WIDTH, SHOT_THUMB_WIDTH)) as
      { full: string; thumb: string; w: number; h: number } | { error: string };
    if ("error" in encoded) return { shots, error: `${at}: ${encoded.error}` };
    shots.push({
      w: encoded.w,
      h: encoded.h,
      full: dataUrlBytes(encoded.full),
      thumb: dataUrlBytes(encoded.thumb),
      png: opts.png ? dataUrlBytes(png) : null,
    });
  }
  return { shots, error: null };
}

function dataUrlBytes(url: string): Buffer {
  return Buffer.from(url.slice(url.indexOf(",") + 1), "base64");
}

/** The part of the element inside the viewport, as a PNG data URL. */
async function elementPng(page: Page, selector: string): Promise<string | null> {
  await page.evaluate("window.scrollTo(0, 0)");
  const box = (await page.evaluate((sel: string) => {
    const el = document.querySelector(sel);
    if (!el) return null;
    const r = el.getBoundingClientRect();
    const x = Math.max(0, r.left);
    const y = Math.max(0, r.top);
    return {
      x,
      y,
      width: Math.min(r.right, window.innerWidth) - x,
      height: Math.min(r.bottom, window.innerHeight) - y,
    };
  }, selector)) as { x: number; y: number; width: number; height: number } | null;
  if (!box || box.width < 1 || box.height < 1) return null;
  // captureBeyondViewport would resize the page, and a viewer fitted to its width
  // would lay out again and lose the scroll the state set.
  const base64 = await page.screenshot({ clip: box, encoding: "base64", type: "png", captureBeyondViewport: false });
  return `data:image/png;base64,${base64}`;
}

/** Runs in the page: the PNG scaled to `width` (never up) and `thumbWidth`,
 *  as WebP. */
async function encodeInPage(png: string, width: number, thumbWidth: number) {
  try {
    const bitmap = await createImageBitmap(await (await fetch(png)).blob());
    const scaled = async (w: number, quality: number) => {
      const scale = Math.min(1, w / bitmap.width);
      const canvas = new OffscreenCanvas(Math.round(bitmap.width * scale), Math.round(bitmap.height * scale));
      const ctx = canvas.getContext("2d")!;
      ctx.imageSmoothingQuality = "high";
      ctx.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
      const blob = await canvas.convertToBlob({ type: "image/webp", quality });
      const url = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result as string);
        reader.onerror = () => reject(reader.error);
        reader.readAsDataURL(blob);
      });
      return { url, w: canvas.width, h: canvas.height };
    };
    const full = await scaled(width, 0.84);
    const thumb = await scaled(thumbWidth, 0.8);
    return { full: full.url, thumb: thumb.url, w: full.w, h: full.h };
  } catch (error) {
    return { error: String((error as Error)?.message ?? error) };
  }
}

// An editing forecast uses a Rust session on the page. A worker owns
// the authoritative layout. Never make a forecast from another view.
import { loadLayoutEngine, readyLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { contentHasScore, initMusicEngine, isMusicReady } from '../music/index.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import { compose, createLayoutTapes, localEdit } from '../pipeline/nativeDesk.js';
import { measuredFaceRevision } from '../shaping/measuredFiles.js';
import type { VDTDocument } from '../vdt.js';
import { BUDGET, estimateOf, KEPT, pagesToPaint } from './paint.js';
import type { LayoutAhead, LayoutAheadOptions, LayoutAheadRefusal, LayoutAheadResult, SourceEdit } from './types.js';

const refuse = (refused: LayoutAheadRefusal): LayoutAheadResult => ({ document: null, refused });

class Forecast implements LayoutAhead {
  private readonly tapes = createLayoutTapes();
  private readonly times: number[] = [];
  private readonly budget: number;
  private generation = -1;
  private agrees = false;
  private checked: VDTDocument | undefined;
  private checkedAt = -Infinity;

  constructor(private readonly options: LayoutAheadOptions) {
    this.budget = options.budget ?? BUDGET;
  }

  declines(doc: VDTDocument, markdown: string, edit: SourceEdit): LayoutAheadRefusal | undefined {
    const { start, end, text } = edit;
    if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || start > end
      || end > markdown.length || text.includes('\r')) return 'edit';
    if (markdown.startsWith('---') && start < extractFrontmatter(markdown).contentOffset) return 'edit';
    if (!!doc.editing !== !!this.options.content?.editing || this.options.content?.chapters?.length) return 'alone';
    if (start === end && text === '') return;
    if (measuredFaceRevision() !== this.generation || !this.agrees) return 'budget';
    if (!this.fits(doc) && (text.includes('\n') || markdown.slice(start, end).includes('\n'))) return 'budget';
    return;
  }

  private fits(doc: VDTDocument): boolean {
    const estimate = estimateOf(this.times, doc.pages.length);
    return this.budget > 0 && estimate !== undefined && estimate <= this.budget;
  }

  private build(markdown: string) {
    const start = performance.now();
    const result = compose({ ...this.options.content, markdown }, this.options.config, this.tapes);
    this.times.push((performance.now() - start) / Math.max(1, result.doc.pages.length));
    if (this.times.length > KEPT) this.times.shift();
    return result;
  }

  private ready(doc: VDTDocument, markdown: string): void {
    // Don't measure a cold, very long chapter on the UI thread.
    if (doc.pages.length * 0.5 > Math.max(1, this.budget)) return;
    if (!readyLayoutEngine()) {
      void loadLayoutEngine().catch(() => undefined);
      return;
    }
    const generation = measuredFaceRevision();
    if (generation !== this.generation) {
      this.times.length = 0;
      this.generation = generation;
      this.checked = undefined;
    }
    if (this.checked === doc && performance.now() - this.checkedAt < 2000) return;
    this.agrees = false;
    const { doc: built } = this.build(markdown);
    this.agrees = pagesToPaint(doc, built).length === 0;
    this.checked = doc;
    this.checkedAt = performance.now();
  }

  edit(doc: VDTDocument, markdown: string, edit: SourceEdit): LayoutAheadResult {
    const reason = this.declines(doc, markdown, edit);
    if (reason) return refuse(reason);
    const { start, end, text } = edit;
    const idle = start === end && text === '';
    const after = idle ? markdown : markdown.slice(0, start) + text + markdown.slice(end);
    if (!isMusicReady() && contentHasScore({ ...this.options.content, markdown: after })) {
      void initMusicEngine().catch(() => undefined);
      return refuse('budget');
    }
    try {
      if (idle) {
        this.ready(doc, markdown);
        return { document: doc, markdown, paint: [] };
      }
      if (!this.fits(doc) && !localEdit(this.tapes, markdown, edit)) return refuse('budget');
      const { doc: next, reflow } = this.build(after);
      const paint = pagesToPaint(doc, next, edit);
      const whole = reflow === undefined || reflow === 'publication' || (reflow === 'region' && doc.pages.length > 1);
      return { document: next, markdown: after, paint, ...(whole ? { whole: true } : {}) };
    } catch {
      // A speculative build can fail before the worker has loaded fonts,
      // resources or a module. Only the authoritative build reports errors.
      this.checked = undefined;
      this.agrees = false;
      return refuse('alone');
    }
  }
}

/** Lay out keystrokes with the packaged Rust document session. */
export function createLayoutAhead(options: LayoutAheadOptions = {}): LayoutAhead {
  return new Forecast(options);
}

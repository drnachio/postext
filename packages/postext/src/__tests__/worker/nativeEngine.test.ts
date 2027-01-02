import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { PostextConfig } from '../../types.js';
import { answers, recorder } from '../vdt/session.test-helper.js';

// The native engine of the layout worker (#2805): its two documents, what it
// remembers of the ones it did not take, and a module that stops.

type Kept = { face: { family: string; weight: string; style: 'normal' }; bytes: Uint8Array };
const world = vi.hoisted(() => ({ faces: [] as unknown[] }));
vi.mock('../../worker/fontFiles.js', () => ({ keptFaces: () => world.faces }));

let reply: (op: string) => unknown;
/** The modules that were instantiated, and what each was asked. */
let instances: ReturnType<typeof recorder>[] = [];
vi.mock('../../session/index.js', async (load) => {
  const own = await load<typeof import('../../session/index.js')>();
  own.SessionLibrary.fromModule = async () => {
    const next = recorder((op) => reply(op));
    instances.push(next);
    return next.library;
  };
  return own;
});

const { nativeBuild, refusalEnded, setNativeEngine } = await import('../../worker/nativeEngine.js');

const MODULE = await WebAssembly.compile(new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]));
const CONFIG: PostextConfig = { page: { dpi: 150 } };
const face = (family: string, byte = 1): Kept => ({ face: { family, weight: '400', style: 'normal' }, bytes: new Uint8Array([byte]) });
const ops = () => instances.flatMap((i) => i.ops());
const forget = () => { for (const i of instances) i.calls.length = 0; };
const edit = (markdown: string, seq: number, have: number | undefined, config = CONFIG) => nativeBuild('chapter', { markdown }, config, { seq, have });
const other = (markdown: string) => nativeBuild(markdown, { markdown }, CONFIG);

beforeEach(async () => {
  reply = (op) => (op === 'capabilities' ? { ...ALL } : answers(op));
  world.faces = [];
  instances = [];
  await setNativeEngine(MODULE);
  forget();
});
const ALL = { treeChanges: true, closeDocument: true, fontMatching: true, fontRanges: true, bookContext: true, placeInBook: true };

describe('the two documents of the worker', () => {
  it('refuses raw bytes and URLs without replacing the active module', async () => {
    const fetch = vi.spyOn(globalThis, 'fetch');
    const compile = vi.spyOn(WebAssembly, 'compile');
    try {
      for (const raw of [new ArrayBuffer(16), '/session.wasm']) {
        await expect(setNativeEngine(raw as unknown as WebAssembly.Module)).rejects.toThrow('expected a compiled layout module');
      }
      expect(fetch).not.toHaveBeenCalled();
      expect(compile).not.toHaveBeenCalled();
      expect(instances).toHaveLength(1);
    } finally {
      fetch.mockRestore();
      compile.mockRestore();
    }
  });

  it('leaves the next edit an edit after a build in the background', async () => {
    await edit('One line of text.', 1, undefined);
    await other('Another chapter of the book.');
    forget();
    expect(await edit('One line of the text.', 2, 1)).toMatchObject({ reflow: 'paragraph', partial: true });
    expect(ops()).not.toContain('open');
  });

  it('sends a whole document to a page that does not hold the last one', async () => {
    await edit('One line of text.', 1, undefined);
    expect(await edit('One line of the text.', 2, undefined)).not.toHaveProperty('partial');
    expect(await edit('One line of the texts.', 3, 2)).toHaveProperty('partial');
    // Sent, but its bytes were never read: the page still holds the third.
    expect(await edit('One line of the text.', 4, 1)).not.toHaveProperty('partial');
  });

  it('gives the faces that came since, and all of them only when one left', async () => {
    const given = () => ops().filter((op) => op === 'registerFont' || op === 'font').length;
    world.faces = [face('Lora')];
    await edit('One line of text.', 1, undefined);
    const one = given();
    expect(one).toBeGreaterThan(0);
    world.faces = [...world.faces, face('Inter')];
    forget();
    await edit('One line of text.', 2, 1);
    expect(given()).toBe(one);
    world.faces = [face('Lora', 2), face('Inter')];
    forget();
    await edit('One line of text.', 3, 2);
    expect(given()).toBe(2 * one);
  });
});

describe('what the engine does not take', () => {
  const lacks = (family: string) => (op: string) =>
    op === 'capabilities' ? ALL : op === 'diagnostics' ? [{ code: 'font-substitution', details: { family } }] : answers(op);

  it('is remembered with its reason while the fonts and the settings stay', async () => {
    reply = lacks('Lora');
    const reason = 'fonts without a file: Lora';
    expect(await edit('One line of text.', 1, undefined)).toEqual({ reason });
    forget();
    expect(await edit('One line of the text.', 2, undefined)).toEqual({ reason });
    expect(ops()).toEqual([]);
    // Other settings, or another face, and it is tried again.
    expect(await edit('One line of the text.', 3, undefined, { page: { dpi: 96 } })).toEqual({ reason });
    expect(ops()).toContain('open');
    forget();
    world.faces = [face('Lora')];
    reply = (op) => (op === 'capabilities' ? ALL : answers(op));
    expect(await edit('One line of the text.', 4, undefined, { page: { dpi: 96 } })).toHaveProperty('tree');
  });

  it('ends when the text no longer asks for the families', async () => {
    reply = lacks('Lora@onum');
    await edit('One line of text.', 1, undefined);
    expect(refusalEnded('chapter', ['Inter', 'Lora'])).toBe(false);
    expect(refusalEnded('chapter', ['Inter'])).toBe(true);
    expect(refusalEnded('chapter', ['Inter'])).toBe(false);
  });

  it('is said of a module of older sources, and the engine before stays', async () => {
    reply = (op) => (op === 'capabilities' ? { ...ALL, placeInBook: false } : answers(op));
    await expect(setNativeEngine(MODULE)).rejects.toThrow('older than this package (placeInBook)');
  });
});

describe('a module that stops', () => {
  const trap = () => { throw new WebAssembly.RuntimeError('unreachable'); };
  const quiet = () => vi.spyOn(console, 'error').mockImplementation(() => undefined);

  it('starts again, and lays the document out when the one before was at fault', async () => {
    const log = quiet();
    await edit('One line of text.', 1, undefined);
    let traps = 1;
    reply = (op) => (op === 'edit' && traps-- > 0 ? trap() : op === 'capabilities' ? ALL : answers(op));
    expect(await edit('One line of the text.', 2, 1)).toHaveProperty('tree');
    expect(instances).toHaveLength(2);
    log.mockRestore();
  });

  it('leaves a text that stops it to the other engine, and takes the rest', async () => {
    const log = quiet();
    reply = (op) => (op === 'compose' ? trap() : op === 'capabilities' ? ALL : answers(op));
    const refused = await edit('One line of text.', 1, undefined);
    expect(refused).toEqual({ reason: 'the native engine stopped: unreachable' });
    expect(instances).toHaveLength(2);
    // The same text does not stop it again; another one is tried.
    reply = (op) => (op === 'capabilities' ? ALL : answers(op));
    expect(await edit('One line of text.', 2, undefined)).toEqual(refused);
    expect(await edit('One line of the text.', 3, undefined)).toHaveProperty('tree');
    log.mockRestore();
  });
});

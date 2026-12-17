import { describe, expect, it } from 'bun:test';
import { GlobalFonts, createCanvas } from '@napi-rs/canvas';
import { EMBEDDED_FACES, readEmbedded } from '../assets';
import { fileStyleFlags, fontsourceFiles, matchedFace, matchedVariants, measuredWeight, parseVariableSubsetUrl, readFontMeta, resolveFonts, restyleFace, skiaFontShorthand, wantedVariants, type FamilyMeta } from '../fonts';
import type { Book } from '../input';
import type { Reporter } from '../log';

const regular = () => readEmbedded(EMBEDDED_FACES.find((f) => f.family === 'Open Sans' && f.weight === 400 && f.style === 'normal')!.path);

describe('matchedVariants', () => {
  const oneWeight: FamilyMeta = { available: true, weights: [400], styles: ['normal'], checkedAt: 0 };
  it('answers the regular, the bold and their italics of a one-weight family with one file', () => {
    const asked = [{ weight: 400, style: 'normal' }, { weight: 700, style: 'normal' }, { weight: 400, style: 'italic' }, { weight: 700, style: 'italic' }] as const;
    expect(matchedVariants(asked, oneWeight)).toEqual([{ weight: 400, style: 'normal' }]);
  });
  it('keeps the weight of each style a family ships that answers for the one asked', () => {
    const meta: FamilyMeta = { available: true, weights: [300, 400, 700], styles: ['normal', 'italic'], checkedAt: 0 };
    expect(matchedVariants([{ weight: 800, style: 'italic' }, { weight: 700, style: 'italic' }, { weight: 500, style: 'normal' }], meta))
      .toEqual([{ weight: 700, style: 'italic' }, { weight: 400, style: 'normal' }]);
  });
  // #757: the nearest weight was fetched and embedded, where the canvas, a
  // browser, the Sandbox and the PDF writer set the one CSS font matching
  // settles on.
  it('fetches the weight CSS font matching settles on, not the nearest', () => {
    const meta: FamilyMeta = { available: true, weights: [400, 700], styles: ['normal', 'italic'], checkedAt: 0 };
    const answer = (weight: number) => matchedVariants([{ weight, style: 'normal' }], meta)[0]!.weight;
    // Above 500 the heavier cuts first: a 550 is as near the 400, a 510 nearer.
    expect([510, 550, 600, 650].map(answer)).toEqual([700, 700, 700, 700]);
    // From 400 to 500 the cuts up to 500, then the lighter ones.
    expect([450, 500].map(answer)).toEqual([400, 400]);
    // Below 400 the lighter ones first, then the heavier.
    expect([100, 300].map(answer)).toEqual([400, 400]);
    const five: FamilyMeta = { available: true, weights: [300, 400, 500, 900], styles: ['normal'], checkedAt: 0 };
    const of = (weight: number) => matchedVariants([{ weight, style: 'normal' }], five)[0]!.weight;
    expect([350, 420, 450, 600, 950].map(of)).toEqual([300, 500, 500, 900, 900]);
  });
  // #2155: a family such as Libre Caslon Text ships 400 normal, 400 italic and
  // 700 normal, but no 700 italic. Once recorded in meta.absent, 700 italic
  // resolves to 400 italic instead of re-requesting a nonexistent Google Fonts face.
  it('skips variants recorded in meta.absent and falls back to available weights or upright (#2155)', () => {
    const partialItalic: FamilyMeta = {
      available: true, weights: [400, 700], styles: ['normal', 'italic'], absent: ['700-italic'], checkedAt: 0,
    };
    const asked = [
      { weight: 400, style: 'normal' }, { weight: 700, style: 'normal' },
      { weight: 400, style: 'italic' }, { weight: 700, style: 'italic' },
    ] as const;
    expect(matchedVariants(asked, partialItalic)).toEqual([
      { weight: 400, style: 'normal' },
      { weight: 700, style: 'normal' },
      { weight: 400, style: 'italic' },
    ]);
    const noItalicAtAll: FamilyMeta = {
      available: true, weights: [400], styles: ['normal', 'italic'], absent: ['400-italic'], checkedAt: 0,
    };
    expect(matchedVariants([{ weight: 400, style: 'italic' }], noItalicAtAll)).toEqual([
      { weight: 400, style: 'normal' },
    ]);
  });
});

describe('matchedFace (#757)', () => {
  const face = (weight: number, style: 'normal' | 'italic' = 'normal') => ({ weight, style });
  it('embeds the face the lines were measured with: the weight CSS font matching settles on, in the style asked', () => {
    const faces = [face(400), face(700), face(400, 'italic'), face(700, 'italic')];
    expect(matchedFace(faces, 550, 'normal')).toEqual(face(700));
    expect(matchedFace(faces, 600, 'italic')).toEqual(face(700, 'italic'));
    expect(matchedFace(faces, 300, 'normal')).toEqual(face(400));
    expect(matchedFace(faces, 700, 'normal')).toEqual(face(700));
  });
  it('takes the upright of a family with no italic, and nothing of a family with no face', () => {
    expect(matchedFace([face(400), face(700)], 550, 'italic')).toEqual(face(700));
    expect(matchedFace([], 400, 'normal')).toBeUndefined();
  });
});

describe('the weight Skia is asked for (#757)', () => {
  // Open Sans, compiled into the executable in 400 and 700, as a book's own
  // family with a 400 and an 800 (the bold's bytes): two cuts no weight
  // between them is nearer to than CSS font matching says.
  const regular400 = readEmbedded(EMBEDDED_FACES.find((f) => f.family === 'Open Sans' && f.weight === 400 && f.style === 'normal')!.path);
  const bold = readEmbedded(EMBEDDED_FACES.find((f) => f.family === 'Open Sans' && f.weight === 700 && f.style === 'normal')!.path);
  const family = 'Probe Sans';
  const book = {
    kind: 'folder', name: 'probe', id: 'probe', locale: 'en', resources: [], files: new Map(), watchPaths: [],
    config: { bodyText: { fontFamily: family } },
    chapters: [{ title: 'One', markdown: 'Text.' }],
    fonts: [
      { family, weight: 400, style: 'normal', file: 'probe-400.ttf', bytes: regular400 },
      { family, weight: 800, style: 'normal', file: 'probe-800.ttf', bytes: restyleFace(bold, 800, 'normal')! },
    ],
  } as unknown as Book;
  const silent = { info: () => {}, warn: () => {}, time: async <T>(_name: string, run: () => T | Promise<T>) => run() } as unknown as Reporter;
  const width = (weight: number) => {
    const ctx = createCanvas(10, 10).getContext('2d');
    ctx.font = `${weight} 40px "${family}"`;
    return ctx.measureText('Hamburgefonstiv 0123').width;
  };

  it('measures a weight between two cuts with the face CSS font matching settles on, the one the PDF embeds', async () => {
    const fonts = await resolveFonts(book, { fontDirs: [], offline: true }, silent);
    const light = width(400);
    const heavy = width(800);
    expect(heavy).toBeGreaterThan(light);
    // The canvas took 550 for the size and measured the text 550 px tall.
    for (const weight of [510, 550, 650]) {
      expect(width(weight)).toBe(heavy);
      expect(fonts.pick(family, weight, 'normal')!.weight).toBe(800);
    }
    // From 400 to 500 the cuts up to 500 first, then the lighter ones: the 400.
    for (const weight of [420, 450]) {
      expect(width(weight)).toBe(light);
      expect(fonts.pick(family, weight, 'normal')!.weight).toBe(400);
    }
    // 600 is as near the 400 as the 800: heavier first above 500, in the canvas and in the PDF.
    expect(width(600)).toBe(heavy);
    expect(fonts.pick(family, 600, 'normal')!.weight).toBe(800);
    expect(width(350)).toBe(light);
  });

  it('writes the hundred that brings Skia to that face, and leaves a whole hundred as it is', async () => {
    await resolveFonts(book, { fontDirs: [], offline: true }, silent);
    expect(skiaFontShorthand(`550 40px "${family}"`)).toBe(`600 40px "${family}"`);
    expect(skiaFontShorthand(`italic 450 12.5px "${family}"`)).toBe(`italic 400 12.5px "${family}"`);
    expect(skiaFontShorthand(`600 40px "${family}"`)).toBe(`600 40px "${family}"`);
    expect(skiaFontShorthand(`40px "${family}"`)).toBe(`40px "${family}"`);
    // A family Skia has no face of: the hundred next to the weight, so the size stays the size.
    expect(skiaFontShorthand('550 40px Nowhere Sans')).toBe('500 40px Nowhere Sans');
  });
});

// #940: a bundle manifest lists an italic first whose file does not set the
// italic bit (a family such as Frutiger Serif LT Pro): Skia, which reads the
// weight and the slant from the file, took it for the upright and set the
// body in italic. The manifest's weight and style win.
describe('the manifest decides the weight and the slant (#940)', () => {
  const face = (weight: number, style: 'normal' | 'italic') => readEmbedded(EMBEDDED_FACES.find((f) => f.family === 'Open Sans' && f.weight === weight && f.style === style)!.path);
  // Italic outlines in a file that says it is a 400 upright.
  const flatItalic = restyleFace(face(400, 'italic'), 400, 'normal')!;
  const flatBoldItalic = restyleFace(face(700, 'italic'), 700, 'normal')!;
  const silent = { info: () => {}, warn: () => {}, time: async <T>(_name: string, run: () => T | Promise<T>) => run() } as unknown as Reporter;
  const bookOf = (family: string, order: 'italic first' | 'upright first') => {
    const italics = [
      { family, weight: 400, style: 'italic', file: 'It.otf', bytes: flatItalic },
      { family, weight: 700, style: 'italic', file: 'BoldIt.otf', bytes: flatBoldItalic },
    ];
    const uprights = [
      { family, weight: 400, style: 'normal', file: 'Regular.otf', bytes: face(400, 'normal') },
      { family, weight: 700, style: 'normal', file: 'Bold.otf', bytes: face(700, 'normal') },
    ];
    return {
      kind: 'folder', name: 'probe', id: 'probe', locale: 'en', resources: [], files: new Map(), watchPaths: [],
      config: { bodyText: { fontFamily: family } },
      chapters: [{ title: 'One', markdown: 'Text.' }],
      fonts: order === 'italic first' ? [...italics, ...uprights] : [...uprights, ...italics],
    } as unknown as Book;
  };
  const width = (family: string, spec: string) => {
    const ctx = createCanvas(10, 10).getContext('2d');
    ctx.font = `${spec} 40px "${family}"`;
    return ctx.measureText('Hamburgefonstiv 0123').width;
  };

  it('reads the flags a file sets, as the ones Skia reads', () => {
    expect(fileStyleFlags(face(400, 'normal'))).toEqual({ weight: 400, italic: false });
    expect(fileStyleFlags(face(700, 'italic'))).toEqual({ weight: 700, italic: true });
    expect(fileStyleFlags(flatItalic)).toEqual({ weight: 400, italic: false });
    expect(fileStyleFlags(new Uint8Array(8))).toBeUndefined();
  });

  it('sets the upright upright and the italic italic whichever the manifest lists first', async () => {
    const widths = new Map<string, number[]>();
    for (const order of ['italic first', 'upright first'] as const) {
      const family = `Flat Italic ${order === 'italic first' ? 'A' : 'B'}`;
      await resolveFonts(bookOf(family, order), { fontDirs: [], offline: true }, silent);
      widths.set(order, [width(family, '400'), width(family, 'italic 400'), width(family, '700'), width(family, 'italic 700')]);
    }
    const [first, second] = [widths.get('italic first')!, widths.get('upright first')!];
    expect(first).toEqual(second);
    const ref = (weight: number, style: 'normal' | 'italic') => {
      const name = `Ref ${weight} ${style}`;
      GlobalFonts.register(Buffer.from(face(weight, style)), name);
      return width(name, '');
    };
    expect(first[0]).toBe(ref(400, 'normal'));
    expect(first[1]).toBe(ref(400, 'italic'));
    expect(first[2]).toBe(ref(700, 'normal'));
    expect(first[3]).toBe(ref(700, 'italic'));
    // Upright and italic really are different faces.
    expect(first[0]).not.toBe(first[1]);
  });
});

describe('wantedVariants (#741)', () => {
  const chapters = [{ title: 'One', markdown: '# One\n\nSome **bold** text.' }];
  it('wants the bold weight the book names, upright and italic, beside the standard four', () => {
    const wanted = wantedVariants({ config: { bodyText: { fontFamily: 'Red Hat Text', boldFontWeight: 600 } }, chapters });
    const body = wanted.get('Red Hat Text')!;
    expect(body).toContainEqual({ weight: 600, style: 'normal' });
    expect(body).toContainEqual({ weight: 600, style: 'italic' });
    for (const weight of [400, 700]) for (const style of ['normal', 'italic'] as const) expect(body).toContainEqual({ weight, style });
    // The family ships it, so the nearest file is the file itself.
    const meta: FamilyMeta = { available: true, weights: [300, 400, 500, 600, 700], styles: ['normal', 'italic'], checkedAt: 0 };
    expect(matchedVariants(body, meta)).toContainEqual({ weight: 600, style: 'normal' });
  });
  it('wants nothing more when the bold is 700', () => {
    const wanted = wantedVariants({ config: { bodyText: { fontFamily: 'Red Hat Text' } }, chapters });
    expect(wanted.get('Red Hat Text')!.map((v) => v.weight).every((w) => w === 400 || w === 700)).toBe(true);
  });
});

describe('fontsourceFiles (#689)', () => {
  it('lists the TrueType file of each weight and style of a family Google Fonts does not have', () => {
    const file = (w: number, s: string) => ({ latin: { url: { ttf: `https://cdn.jsdelivr.net/fontsource/fonts/commit-mono@latest/latin-${w}-${s}.ttf` } } });
    expect(fontsourceFiles({ type: 'other', defSubset: 'latin', variants: { 400: { normal: file(400, 'normal'), italic: file(400, 'italic') }, 700: { normal: file(700, 'normal') } } })).toEqual({
      '400-normal': 'https://cdn.jsdelivr.net/fontsource/fonts/commit-mono@latest/latin-400-normal.ttf',
      '400-italic': 'https://cdn.jsdelivr.net/fontsource/fonts/commit-mono@latest/latin-400-italic.ttf',
      '700-normal': 'https://cdn.jsdelivr.net/fontsource/fonts/commit-mono@latest/latin-700-normal.ttf',
    });
    expect(fontsourceFiles({})).toEqual({});
  });
});

describe('restyleFace (#688)', () => {
  it('gives a copy the weight and the slant asked, and leaves the file as it was', async () => {
    const bytes = regular();
    const before = bytes.slice();
    const copy = restyleFace(bytes, 700, 'italic')!;
    expect(await readFontMeta(copy)).toMatchObject({ weight: 700, style: 'italic' });
    expect(await readFontMeta(restyleFace(bytes, 800, 'normal')!)).toMatchObject({ weight: 800, style: 'normal' });
    expect(bytes).toEqual(before);
    expect(copy.byteLength).toBe(bytes.byteLength);
  });

  it('answers nothing for bytes that are not a font', () => {
    expect(restyleFace(new Uint8Array(4), 700, 'normal')).toBeUndefined();
    expect(restyleFace(new Uint8Array(64), 700, 'normal')).toBeUndefined();
  });

  it('makes the canvas paint a bold and an italic the family lacks with its own letters', () => {
    const bytes = regular();
    const ink = (font: string): number => {
      const canvas = createCanvas(700, 140);
      const c = canvas.getContext('2d');
      c.fillStyle = '#fff';
      c.fillRect(0, 0, 700, 140);
      c.fillStyle = '#000';
      c.font = font;
      c.fillText('Hamburg', 10, 100);
      const data = c.getImageData(0, 0, 700, 140).data;
      let sum = 0;
      for (let i = 0; i < data.length; i += 4) sum += 255 - data[i]!;
      return sum;
    };
    // A family with a regular alone: its bold is drawn heavier, its italic slanted.
    GlobalFonts.register(Buffer.from(bytes), 'One Weight Probe');
    const own = ink('400 80px "One Weight Probe"');
    expect(ink('700 80px "One Weight Probe"')).toBeGreaterThan(own * 1.05);
    expect(ink('italic 400 80px "One Weight Probe"')).not.toBe(own);
    for (const [weight, style] of [[700, 'normal'], [400, 'italic'], [700, 'italic']] as const) {
      GlobalFonts.register(Buffer.from(restyleFace(bytes, weight, style)!), 'One Weight Probe');
    }
    expect(ink('700 80px "One Weight Probe"')).toBe(own);
    expect(ink('italic 400 80px "One Weight Probe"')).toBe(own);
    expect(ink('italic 700 80px "One Weight Probe"')).toBe(own);
  });
});

// #978: a bundle that leaves a licensed family's files out names an open
// family of about the same width for it.
describe('the fallback a book names for a family it has no file of (#978)', () => {
  const open = (weight: number, style: 'normal' | 'italic') => readEmbedded(EMBEDDED_FACES.find((f) => f.family === 'Open Sans' && f.weight === weight && f.style === style)!.path);
  const messages: string[] = [];
  const warnings: string[] = [];
  const reporter = {
    info: (m: string) => messages.push(m),
    warn: (w: { kind: string }) => warnings.push(w.kind),
    time: async <T>(_name: string, run: () => T | Promise<T>) => run(),
  } as unknown as Reporter;
  const bookOf = (family: string, fallback: string | undefined, fonts: Book['fonts'] = []) => ({
    kind: 'folder', name: 'probe', id: 'probe', locale: 'en', resources: [], files: new Map(), watchPaths: [],
    config: { bodyText: { fontFamily: family }, customFonts: [{ name: family, variants: [], redistributable: false, ...(fallback ? { fallback } : {}) }] },
    chapters: [{ title: 'One', markdown: 'Text and *italic* and **bold**.' }],
    fonts,
  } as unknown as Book);

  it('sets every face of a family with no file in the fallback, under the family name', async () => {
    messages.length = 0;
    warnings.length = 0;
    const fonts = await resolveFonts(bookOf('Licensed Serif One', 'Open Sans'), { fontDirs: [], offline: true }, reporter);
    expect(warnings).toEqual([]);
    expect(messages.some((m) => m.includes('set in Open Sans'))).toBe(true);
    for (const [weight, style] of [[400, 'normal'], [700, 'normal'], [400, 'italic'], [700, 'italic']] as const) {
      const face = fonts.pick('Licensed Serif One', weight, style)!;
      expect(face.standsInFor).toBe('Open Sans');
      expect(face.weight).toBe(weight);
      expect(face.style).toBe(style);
    }
    // The canvas measures the family as the fallback.
    const ctx = createCanvas(10, 10).getContext('2d');
    ctx.font = '40px "Licensed Serif One"';
    const stood = ctx.measureText('Hamburgefonstiv').width;
    GlobalFonts.register(Buffer.from(open(400, 'normal')), 'Ref Open 978');
    ctx.font = '40px "Ref Open 978"';
    expect(stood).toBe(ctx.measureText('Hamburgefonstiv').width);
  });

  it('reports a missing font and uses the generic fallback when the book names none', async () => {
    warnings.length = 0;
    const fonts = await resolveFonts(bookOf('Licensed Serif Two', undefined), { fontDirs: [], offline: true }, reporter);
    expect(warnings).toEqual(['missingFont']);
    expect(fonts.pick('Licensed Serif Two', 400, 'normal')!.standsInFor).toBe('EB Garamond');
  });

  it('keeps the files the book carries and sets only the slant it has none of in the fallback', async () => {
    const family = 'Licensed Serif Three';
    const carried = [
      { family, weight: 400, style: 'normal', file: 'R.otf', bytes: open(400, 'normal') },
      { family, weight: 700, style: 'normal', file: 'B.otf', bytes: open(700, 'normal') },
    ] as unknown as Book['fonts'];
    const fonts = await resolveFonts(bookOf(family, 'Open Sans', carried), { fontDirs: [], offline: true }, reporter);
    expect(fonts.pick(family, 400, 'normal')!.standsInFor).toBeUndefined();
    expect(fonts.pick(family, 700, 'normal')!.standsInFor).toBeUndefined();
    expect(fonts.pick(family, 400, 'italic')!.standsInFor).toBe('Open Sans');
    expect(fonts.pick(family, 400, 'italic')!.style).toBe('italic');
  });
});

// #993: a file that leaves the book (an EPUB, an HTML export) carries the
// fallback's faces under the name of a family the book may not hand on.
describe('the faces an export sets a family it may not hand on in (#993)', () => {
  const open = (weight: number, style: 'normal' | 'italic') => readEmbedded(EMBEDDED_FACES.find((f) => f.family === 'Open Sans' && f.weight === weight && f.style === style)!.path);
  const reporter = {
    info: () => {},
    warn: () => {},
    time: async <T>(_name: string, run: () => T | Promise<T>) => run(),
  } as unknown as Reporter;
  const bookOf = (family: string, fallback: string | undefined, fonts: Book['fonts'] = []) => ({
    kind: 'folder', name: 'probe', id: 'probe', locale: 'en', resources: [], files: new Map(), watchPaths: [],
    config: { bodyText: { fontFamily: family }, customFonts: [{ name: family, variants: [], redistributable: false, ...(fallback ? { fallback } : {}) }] },
    chapters: [{ title: 'One', markdown: 'Text and *italic* and **bold**.' }],
    fonts,
  } as unknown as Book);

  it('are the fallback\'s every weight and slant asked, named for the family', async () => {
    const fonts = await resolveFonts(bookOf('Export Serif One', 'Open Sans'), { fontDirs: [], offline: true }, reporter);
    const stand = await fonts.exportStandIn('Export Serif One');
    expect(stand.map((f) => `${f.weight}${f.style}`)).toEqual(expect.arrayContaining(['400italic', '400normal', '700italic', '700normal']));
    expect(stand.every((f) => f.family === 'Export Serif One' && f.standsInFor === 'Open Sans')).toBe(true);
    expect(Buffer.from(stand.find((f) => f.weight === 700 && f.style === 'normal')!.bytes).equals(Buffer.from(open(700, 'normal')))).toBe(true);
  });

  it('are all of them even for a family whose own files the book carries, which stay out', async () => {
    const family = 'Export Serif Two';
    const carried = [{ family, weight: 400, style: 'normal', file: 'R.otf', bytes: open(400, 'italic') }] as unknown as Book['fonts'];
    const fonts = await resolveFonts(bookOf(family, 'Open Sans', carried), { fontDirs: [], offline: true }, reporter);
    const stand = await fonts.exportStandIn(family);
    expect(stand.map((f) => `${f.weight}${f.style}`)).toEqual(expect.arrayContaining(['400italic', '400normal', '700italic', '700normal']));
    // The regular is the fallback's, not the file the book carries.
    const regular = stand.find((f) => f.weight === 400 && f.style === 'normal')!;
    expect(Buffer.from(regular.bytes).equals(Buffer.from(open(400, 'normal')))).toBe(true);
  });

  it('are none for a family without a fallback, or one the book may hand on', async () => {
    const bare = await resolveFonts(bookOf('Export Serif Three', undefined), { fontDirs: [], offline: true }, reporter);
    expect(await bare.exportStandIn('Export Serif Three')).toEqual([]);
    const free = { ...bookOf('Export Serif Four', 'Open Sans'), config: { bodyText: { fontFamily: 'Export Serif Four' }, customFonts: [{ name: 'Export Serif Four', variants: [], fallback: 'Open Sans' }] } } as unknown as Book;
    const fonts = await resolveFonts(free, { fontDirs: [], offline: true }, reporter);
    expect(await fonts.exportStandIn('Export Serif Four')).toEqual([]);
  });
});

// #2393: variable font stylesheet parsing and weight range descriptors.
describe('variable fonts in CLI (#2393)', () => {
  it('picks the requested subset URL from a @fontsource-variable stylesheet', () => {
    const css = [
      `@font-face { font-family: 'Roboto Flex Variable'; src: url(./files/roboto-flex-cyrillic-full-normal.woff2) format('woff2-variations'); }`,
      `@font-face { font-family: 'Roboto Flex Variable'; src: url(./files/roboto-flex-latin-ext-full-normal.woff2) format('woff2-variations'); }`,
      `@font-face { font-family: 'Roboto Flex Variable'; src: url(./files/roboto-flex-latin-full-normal.woff2) format('woff2-variations'); }`,
    ].join('\n');
    const base = 'https://cdn.jsdelivr.net/npm/@fontsource-variable/roboto-flex@5/full.css';
    expect(parseVariableSubsetUrl(css, base, 'latin')).toBe('https://cdn.jsdelivr.net/npm/@fontsource-variable/roboto-flex@5/files/roboto-flex-latin-full-normal.woff2');
    expect(parseVariableSubsetUrl(css, base, 'cyrillic')).toBe('https://cdn.jsdelivr.net/npm/@fontsource-variable/roboto-flex@5/files/roboto-flex-cyrillic-full-normal.woff2');
    // Unknown subset falls back to the last @font-face (the default subset).
    expect(parseVariableSubsetUrl(css, base, 'hebrew')).toBe('https://cdn.jsdelivr.net/npm/@fontsource-variable/roboto-flex@5/files/roboto-flex-latin-full-normal.woff2');
    expect(parseVariableSubsetUrl('/* empty */', base, 'latin')).toBeUndefined();
  });

  it('keeps static faces at their numeric weight in measuredWeight', () => {
    const bytes = regular();
    expect(measuredWeight({ family: 'Open Sans', weight: 400, style: 'normal', bytes, format: 'ttf', source: 'embedded' })).toBe(400);
  });
});


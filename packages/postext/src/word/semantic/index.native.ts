// Word review keys belong to the editor. Keep them independent of project
// file names and use exactly the same writer when rebuilding a lost map.
import { CONFIG_VERSION } from '../../bundle/configVersion/rules.js';
import { SessionLibrary } from '../../session/index.js';
import { initMusicEngine } from '../../music/engine.js';
import { markdownHasScore } from '../../music/types.js';
import { engraved, type WantedScore } from '../../session/engraving.js';
import { manuscript } from '../../session/manuscript.js';
import { exportTrace } from '../anchors/trace.js';
import { unpackExportMap, type StoredMap } from '../anchors/exportMap.js';
import type { SemanticDocxOptions, SemanticExportMap } from './types.js';
export type { SemanticDocxOptions, SemanticExportMap, SemanticDesign, WordChapterInput, SemanticWarning } from './types.js';

export { STYLE as SEMANTIC_STYLE } from './design/names.js';
export { preferredWordVariant } from './media/choice.js';
export const SEMANTIC_ENGINE: string = `postext-native-word-semantic/1 config/${CONFIG_VERSION}`;

interface Rebuilt {
  map: StoredMap;
  parts: SemanticExportMap['parts'];
  media: number;
  firstFragments: number[];
}

function origin({ design, start }: SemanticDocxOptions) {
  return design === 'plain' ? (start?.headings ? { headings: start.headings } : undefined) : start;
}

function pictures(options: SemanticDocxOptions) {
  const handles = new Set<string>();
  for (const resource of options.resources ?? []) {
    const id = resource.svg?.fileId ?? resource.bitmap?.fileId ?? resource.video?.poster?.fileId;
    if (id !== undefined) handles.add(id);
  }
  return [...handles];
}

function bindings(fonts: NonNullable<SemanticDocxOptions['fonts']>) {
  return Array.from(fonts.map, ([key, target]) => {
    const parts = key.split('|');
    const italic = parts.pop() === 'italic';
    const weight = Number(parts.pop());
    return {
      family: parts.join('|'), weight, italic,
      wordFamily: target.family, wordBold: target.bold, wordItalic: target.italic,
    };
  });
}

async function write<T>(options: SemanticDocxOptions, map: boolean): Promise<T> {
  const { chapters, config, title, author, exportId } = options;
  const createdAt = options.date ?? new Date().toISOString();
  const plain = options.design === 'plain';
  const start = origin(options);
  const fonts = plain ? undefined : options.fonts;
  const files = pictures(options);
  // Encode an unpaired UTF-16 unit as an equally wide forbidden XML
  // control. The Word writer drops it and preserves later source offsets.
  const text = chapters.map(c => /[\ud800-\udfff]/u.test(c.markdown)
    ? { ...c, markdown: c.markdown.replace(/[\ud800-\udfff]/gu, '\u000b') }
    : c);
  const source = await manuscript({ ...options, chapters: text, start }, title?.trim() || 'document');
  const session = (await SessionLibrary.fromPackage()).session();
  try {
    await session.loadWriters();
    session.bundledFonts();
    session.openProject((function* () {
      yield* source.files();
      for (const [i, id] of files.entries()) {
        const bytes = options.resourceBytes?.(id);
        if (bytes) yield [`word-art/${i}`, bytes] as const;
      }
      for (const [i, face] of fonts?.faces.entries() ?? []) yield [`word-fonts/${i}.ttf`, face.bytes] as const;
    })());
    if (options.rasterizeSvg && chapters.some(c => markdownHasScore(c.markdown))) {
      const pending = session.request<WantedScore[]>('wordScores');
      if (pending.length) {
        try {
          await initMusicEngine();
        } catch (error) {
          options.onWarning?.({ code: 'musicUnavailable', message: String(error) });
        }
        const scores = pending.flatMap(score => engraved(session, score));
        if (scores.length) session.request('engrave', { scores });
      }
    }
    const request = {
      format: plain ? 'docx-semantic' : 'docx',
      word: {
        exportId, files, chapters: chapters.map(({ id, title }) => ({ id, title })), createdAt,
        fonts: fonts && {
          bindings: bindings(fonts),
          // A WordFontPlan contains copies prepared specifically for embedding.
          // The native writer checks the permission bits again.
          faces: fonts.faces.map(({ family, slot }) => ({ family, slot, redistributable: true })),
        },
      },
      metadata: { title, creators: author ? [author] : [], language: config.locale, modified: createdAt.replace(/\.\d+Z$/, 'Z') },
      suppliedCitations: source.suppliedCitations, embedFonts: !!fonts?.faces.length,
    };
    let result: T;
    if (!map && options.rasterizeSvg) {
      const previews = session.request<[number, number][]>('wordPrepare', request);
      const decoder = new TextDecoder();
      for (const [index, [width, height]] of previews.entries()) {
        const png = await options.rasterizeSvg(decoder.decode(session.companion(index)), width, height);
        if (png) session.request('wordPreview', { index }, png);
      }
      result = session.request<T>('wordFinish');
    } else {
      result = session.request<T>(map ? 'wordMap' : 'wordDocument', request);
    }
    if (options.onWarning) {
      for (const { code, message, source } of session.exportDiagnostics()) {
        const chapter = source && chapters[source.chapter]?.id;
        options.onWarning({ code, message, ...(chapter ? { chapter } : {}) });
      }
    }
    return result;
  } finally {
    session.close();
  }
}

export function semanticDocx(options: SemanticDocxOptions): Promise<Uint8Array> {
  return write(options, false);
}

export async function semanticExportMap(options: SemanticDocxOptions): Promise<SemanticExportMap> {
  const { map: stored, parts, firstFragments, media } = await write<Rebuilt>(options, true);
  const map = unpackExportMap(stored);
  const start = origin(options);
  const trace = exportTrace(map, { config: options.config, start, resources: map.snapshot?.resources ?? {}, media, firstFragments });
  return { map, parts, trace };
}

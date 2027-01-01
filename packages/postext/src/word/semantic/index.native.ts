import { CONFIG_VERSION } from '../../bundle/configVersion/rules.js';
import { origin, writeWord } from '../session.js';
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

export function semanticDocx(options: SemanticDocxOptions): Promise<Uint8Array> {
  return writeWord(options, 'wordDocument');
}

export async function semanticExportMap(options: SemanticDocxOptions): Promise<SemanticExportMap> {
  const { map: stored, parts, firstFragments, media } = await writeWord<Rebuilt>(options, 'wordMap');
  const map = unpackExportMap(stored);
  const start = origin(options);
  const trace = exportTrace(map, { config: options.config, start, resources: map.snapshot?.resources ?? {}, media, firstFragments });
  return { map, parts, trace };
}

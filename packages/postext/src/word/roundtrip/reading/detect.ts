import { unzipSync } from '../../../util/compress.js';
import { readCustomProp, readExportMap, xmlPartText, PROP_EXPORT_ID } from '../../anchors/exportMap.js';
import { BOOKMARK_PREFIX } from '../../anchors/types.js';

/** Whether `bytes` is a .docx written by a postext Word exporter: it holds
 *  the export map. The custom property that names the export is not asked
 *  for (an editor may drop the document properties and keep the map); when
 *  it is there, the map must be the one it names. Never throws. */
export function isExportedDocx(bytes: Uint8Array): boolean {
  try {
    return readExportMap(unzipSync(bytes)) !== undefined;
  } catch {
    return false;
  }
}

/** Whether `bytes` is a postext export an editor saved without its export
 *  map (Google Docs drops it): the property naming the export or the
 *  fragments' bookmarks are still there, the map is not. Its edits are
 *  placed by a map written again from the book (`rebuildExportMap`).
 *  Never throws. */
export function exportMapLost(bytes: Uint8Array): boolean {
  try {
    const files = unzipSync(bytes);
    if (readExportMap(files) !== undefined) return false;
    if (readCustomProp(files, PROP_EXPORT_ID) !== undefined) return true;
    const doc = files['word/document.xml'];
    return !!doc && xmlPartText(doc).includes(`w:name="${BOOKMARK_PREFIX}`);
  } catch {
    return false;
  }
}

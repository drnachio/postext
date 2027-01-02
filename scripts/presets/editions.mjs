import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// Pagination and publication must agree on every edition, even on the first
// release of a new language, when its layouts file does not exist in Git.
export function editions(root, only = []) {
  const index = JSON.parse(readFileSync(join(root, 'index.json'), 'utf8'));
  const out = [];
  for (const entry of index.presets) {
    if (!/^[\w-]+$/.test(entry.dir)) throw new Error(`Invalid preset directory: ${entry.dir}`);
    const dir = join(root, entry.dir);
    const manifest = JSON.parse(readFileSync(join(dir, 'preset.json'), 'utf8'));
    const byLang = Array.isArray(manifest.chapters)
      ? { [manifest.locale ?? entry.locale]: manifest.chapters }
      : manifest.chapters;
    for (const [lang, chapters] of Object.entries(byLang)) {
      if (!/^[\w-]+$/.test(lang)) throw new Error(`Invalid edition: ${lang}`);
      if (only.length && !only.includes(entry.id) && !only.includes(`${entry.id}:${lang}`)) continue;
      out.push({ id: manifest.id, dir, lang, files: chapters.map((c) => c.file) });
    }
  }
  return out;
}

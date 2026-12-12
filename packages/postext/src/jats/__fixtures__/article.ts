// The research article the JATS tests write (#1964): its Markdown and
// resources (`resources/resources.json`, as `postext --resources` reads
// that folder), and a numbered citation engine that needs no CSL
// processor.

// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import type { CitationEngine } from '../../citations/types.js';
import type { PostextConfig, Resource } from '../../types.js';

const read = readFile as (path: URL, encoding?: 'utf8') => string & Uint8Array;
const here = (file: string) => new URL(`./${file}`, import.meta.url);

export const ARTICLE_MD: string = read(here('article.md'), 'utf8');

/** File ids as the CLI gives a loose resources folder's files. */
const fileId = (file: string) => `resources/${file}`;

type Spec = Omit<Resource, 'createdAt' | 'updatedAt'> & { file?: string };

export const ARTICLE_RESOURCES: Resource[] = (JSON.parse(read(here('resources/resources.json'), 'utf8')) as Spec[]).map(({ file, ...r }) => ({
  ...r,
  ...(file && r.kind === 'svg' ? { svg: { fileId: fileId(file), width: 200, height: 100 } } : {}),
  createdAt: 0,
  updatedAt: 0,
}));

export const ARTICLE_FILES = new Map<string, Uint8Array>([[fileId('sensors.svg'), new Uint8Array(read(here('resources/sensors.svg')))]]);

export const ARTICLE_CONFIG: PostextConfig = { locale: 'en' } as PostextConfig;

/** A numbered style: works numbered in the order they are first cited. */
export const NUMBERED_ENGINE: CitationEngine = {
  styles: () => [],
  createProcessor: ({ items }) => {
    const order: string[] = [];
    return {
      kind: 'in-text',
      numeric: true,
      cite: (clusters) => clusters.map((c) => {
        const known = c.items.filter((it) => items.some((x) => x.id === it.id));
        for (const it of known) if (!order.includes(it.id)) order.push(it.id);
        return `[${known.map((it) => order.indexOf(it.id) + 1).join(',')}]`;
      }),
      bibliography: () => ({
        entries: order.map((id, i) => {
          const it = items.find((x) => x.id === id)!;
          return { id, label: `[${i + 1}]`, html: `${it.author?.map((a) => a.family).join(', ')}. <i>${String(it.title)}</i>. ${it.issued?.['date-parts']?.[0]?.[0] ?? ''}.` };
        }),
        hangingIndent: false, labelColumn: true, entrySpacing: 0,
      }),
      citationNumbers: () => new Map(order.map((id, i) => [id, i + 1])),
    };
  },
};

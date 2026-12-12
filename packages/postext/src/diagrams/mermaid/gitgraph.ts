// Mermaid git graphs (#1969): `commit`, `branch`, `checkout` / `switch`,
// `merge` and `cherry-pick` with their `id:`, `tag:`, `type:`, `order:`
// and `parent:` options, read into the git graph model. Commits without an
// id get one of their own, which is not printed.
import type { GitCommit, GitCommitType, GitGraphModel } from '../model.js';
import { unquote, type SourceLine } from './common.js';

type Skipped = Array<{ line: number; text: string }>;

/** `key: "value"` options after a command. */
function options(rest: string): Record<string, string> {
  const out: Record<string, string> = {};
  const re = /([\w-]+)\s*:\s*("[^"]*"|\S+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(rest))) out[m[1]!] = unquote(m[2]!);
  return out;
}

const TYPES: Record<string, GitCommitType> = { NORMAL: 'normal', REVERSE: 'reverse', HIGHLIGHT: 'highlight' };

export function parseGitGraph(lines: SourceLine[], headerRest: string): { model: GitGraphModel; skipped: Skipped } {
  const dir = /^(LR|TB|BT)\s*:?/.exec(headerRest)?.[1] as GitGraphModel['direction'] | undefined;
  const model: GitGraphModel = { kind: 'gitgraph', direction: dir ?? 'LR', branches: [{ name: 'main' }], commits: [] };
  const skipped: Skipped = [];
  const heads = new Map<string, string | undefined>([['main', undefined]]);
  const ids = new Set<string>();
  let current = 'main';
  let auto = 0;
  const newId = (given: string | undefined): { id: string; named: boolean } => {
    if (given && !ids.has(given)) return { id: given, named: true };
    let id: string;
    do id = `${auto++}`; while (ids.has(id));
    return { id, named: false };
  };
  const add = (c: Omit<GitCommit, 'tags'> & { tags?: string[] }) => {
    const commit: GitCommit = { ...c, tags: c.tags ?? [] };
    ids.add(commit.id);
    model.commits.push(commit);
    heads.set(commit.branch, commit.id);
    return commit;
  };
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^commit\b\s*(.*)$/.exec(text))) {
      const o = options(m[1]!);
      const head = heads.get(current);
      const { id, named } = newId(o.id);
      add({ id, named, branch: current, parents: head ? [head] : [], type: TYPES[o.type ?? ''] ?? 'normal', ...(o.tag ? { tags: [o.tag] } : {}) });
      continue;
    }
    if ((m = /^branch\s+("[^"]+"|\S+)\s*(.*)$/.exec(text))) {
      const name = unquote(m[1]!);
      if (heads.has(name)) { skipped.push({ line, text }); continue; }
      const o = options(m[2]!);
      model.branches.push({ name, ...(o.order !== undefined && Number.isFinite(Number(o.order)) ? { order: Number(o.order) } : {}) });
      heads.set(name, heads.get(current));
      current = name;
      continue;
    }
    if ((m = /^(?:checkout|switch)\s+("[^"]+"|\S+)$/.exec(text))) {
      const name = unquote(m[1]!);
      if (!heads.has(name)) { skipped.push({ line, text }); continue; }
      current = name;
      continue;
    }
    if ((m = /^merge\s+("[^"]+"|\S+)\s*(.*)$/.exec(text))) {
      const from = unquote(m[1]!);
      const o = options(m[2]!);
      const theirs = heads.get(from);
      const ours = heads.get(current);
      if (!heads.has(from) || from === current || !theirs) { skipped.push({ line, text }); continue; }
      const { id, named } = newId(o.id);
      add({ id, named, branch: current, parents: [ours, theirs].filter((p): p is string => !!p), type: 'merge', ...(o.tag ? { tags: [o.tag] } : {}) });
      continue;
    }
    if ((m = /^cherry-pick\b\s*(.*)$/.exec(text))) {
      const o = options(m[1]!);
      const src = o.id ? model.commits.find((c) => c.id === o.id) : undefined;
      if (!src || src.branch === current) { skipped.push({ line, text }); continue; }
      const head = heads.get(current);
      const { id } = newId(undefined);
      add({ id, named: false, branch: current, parents: head ? [head] : [], type: 'cherryPick', source: src.id, ...(o.tag ? { tags: [o.tag] } : {}) });
      continue;
    }
    skipped.push({ line, text });
  }
  return { model, skipped };
}

// What the CI generators share (#1963, #2000): YAML scalars, the wording of
// the header comments, and the shell that installs a pinned postext where
// the job's image does not carry it. Pure.

import type { CiOutput } from './ciWorkflow.js';

// --- YAML ------------------------------------------------------------------

const YAML_SPECIAL = /^(?:true|false|yes|no|on|off|y|n|null|~|[-+]?(?:\.?\d[\w.+-]*|\.inf|\.nan))$/i;

/** A scalar as YAML reads it back unchanged: plain when it is safe, single
 *  quoted otherwise. `flow`: inside `[ … ]`, where `,[]{}` end it. */
export function yamlScalar(value: string, flow = false): string {
  const plain = value !== ''
    && value === value.trim()
    && !YAML_SPECIAL.test(value)
    && !/^[?:,[\]{}#&*!|>'"%@`]/.test(value)
    && !/^- /.test(value) && value !== '-'
    && !/: |:$| #|[\n\t]/.test(value)
    && !(flow && /[,[\]{}]/.test(value));
  return plain ? value : `'${value.replace(/'/g, "''")}'`;
}

export const flowList = (values: readonly string[]): string => `[${values.map((v) => yamlScalar(v, true)).join(', ')}]`;

/** `key: value` lines at `indent`, scalars quoted as needed; `undefined`
 *  values are left out. */
export function mapping(indent: string, entries: readonly (readonly [string, string | undefined])[]): string[] {
  return entries.filter((e): e is readonly [string, string] => e[1] !== undefined).map(([k, v]) => `${indent}${k}: ${yamlScalar(v)}`);
}

// --- shared ----------------------------------------------------------------

export function outputName(o: CiOutput): string {
  return { pdf: 'the PDF', epub: 'the EPUB', html: 'the HTML edition', images: 'page images' }[o];
}

/** `a`, `a and b`, `a, b and c`. */
export function listText(items: readonly string[]): string {
  return items.length < 2 ? items.join('') : `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

/** A language tag as a shell word: tags are letters, digits and hyphens;
 *  anything else is dropped. */
export function shellSafe(tag: string): string {
  return tag.replace(/[^A-Za-z0-9-]/g, '');
}

// --- postext in an image without it ---------------------------------------

/** POSIX shell that downloads postext `version` for the machine's
 *  architecture into `$BIN` (set by the caller), checks it against the
 *  release's SHA256SUMS and keeps it there: a cached `$BIN` skips the
 *  download. The lines of one `sh` block. */
export function installLines(version: string): string[] {
  return [
    'case "$(uname -m)" in',
    '  x86_64|amd64) F=postext-linux-x64 ;;',
    '  aarch64|arm64) F=postext-linux-arm64 ;;',
    '  *) echo "No postext executable for $(uname -m)"; exit 1 ;;',
    'esac',
    'mkdir -p "$BIN"',
    'if [ ! -x "$BIN/postext" ]; then',
    `  URL=https://github.com/drnachio/postext/releases/download/v${version}`,
    '  curl -fsSL --retry 3 -o "$BIN/$F" "$URL/$F"',
    '  curl -fsSL --retry 3 -o "$BIN/SHA256SUMS" "$URL/SHA256SUMS"',
    '  (cd "$BIN" && grep " $F\$" SHA256SUMS | sha256sum -c -)',
    '  mv "$BIN/$F" "$BIN/postext" && chmod +x "$BIN/postext"',
    'fi',
  ];
}

/** The page comparison against `base` (a commit-ish fetched from origin):
 *  checked out beside the clone, compared with the book, the images in
 *  `postext-diff/pages`, the summary posted on the request by `host`.
 *  Each entry one shell line. */
export function pageChangeLines(o: { book: string; locale?: string; fetch: string; host: string; imageUrl?: string; artifactsUrl?: string }): string[] {
  const locale = o.locale ? ` --locale ${shellSafe(o.locale)}` : '';
  return [
    `git fetch --no-tags --depth=1 origin ${o.fetch}`,
    'BASE="${TMPDIR:-/tmp}/postext-base"',
    'rm -rf "$BASE" && git worktree prune && git worktree add --detach "$BASE" FETCH_HEAD',
    'mkdir -p postext-diff',
    `if [ ! -e "$BASE/${o.book}" ]; then echo "The base has no ${o.book}: nothing to compare."; exit 0; fi`,
    `postext diff "$BASE/${o.book}" ${o.book}${locale} --images postext-diff/pages --summary postext-diff/changes.md${o.imageUrl ? ` --image-url "${o.imageUrl}"` : ''}${o.artifactsUrl ? ` --artifacts-url "${o.artifactsUrl}"` : ''} --comment ${o.host} --json > postext-diff/diff.json`,
  ];
}

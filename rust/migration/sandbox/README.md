# The Sandbox with the native engine

`run.mjs` asks what the Sandbox asks for a book, build by build, and compares the native engine with 1.x (#2805). It
runs the layout worker, its client and the layout service of the Sandbox in Node, from the sources of the working tree.

```sh
pnpm install && pnpm build                                  # once: dist/ has files that src/ does not
node rust/scripts/session-wasm.mjs FILE.wasm                # the module, several minutes

# from the root
pnpm sandbox:engine --wasm FILE.wasm                        # every edition
pnpm sandbox:engine kokoro.ja 'made-*' --out mine           # some of them
pnpm sandbox:engine --mode start --out new --before old     # fails only for what became worse than in the report `old`
pnpm sandbox:engine 'made-*' --check                        # alters recorded documents: each change has to be found
```

The comment at the head of `run.mjs` has the other options. A run exits with 1 when a build falls back, stops or
differs. The books are 30 editions of the public presets, the 12 of the guide that the Sandbox opens first, and the
made ones of `made/books.mjs`, which are for what no public book has.

## What is recorded

1.x is recorded at run time in `rust/target/sandbox-engine` (`POSTEXT_SANDBOX_WORK` names another folder) and nothing of
it is committed. It is recorded again when a source of `postext`, of `postext-sandbox` or of the recorder changes. The
fonts of the guide and of the scores come from the network the first time and stay in `net/`. A preset has to give the
pages of the records that it ships, and a made book the same documents twice, or the recording fails.

A build is named `EDITION/CHAPTER/MODE`, with the chapter from 0 or `book` for one document of the whole book, and with
`~2` for a second build of the same name. What two modes ask alike is one build, with the name of the first:

| Mode | What it is |
| --- | --- |
| `paginate` | The pages in the background, chapter by chapter |
| `book` | The whole book of the Canvas and Folio |
| `unpaginated` | A chapter opened before the ones that come before it have pages |
| `pdf`, `epub` | The book under the condition of that output |
| `pdf-chapter` | One chapter as the PDF tab asks it |
| `html-paged`, `html-scroll` | The HTML viewer in a window of 1280 by 900: each chapter, and the whole book as one document |
| `cover-VERSION-SHEET` | The cover, jacket and endpapers of each printed version |

Not here: a browser, the exported files, edits, and text measured by the canvas (`?measure=canvas`).

## What is compared

The pages, with the rules of `../tree/compare.py` and `../random/run.py`, and then what those rules leave out: the
settings of the document, `blocks`, the three lists of warnings, what the paginator would keep, and the members that
`diff.py` names. Each build of a report (`out/NAME/EDITION.json`) has a verdict, the aspects that differ (`bad`) and each
field with its first case.

- `equal`, or `listed` when all its differences are in `known.json`.
- `fallback`: 1.x laid it out, for a reason of `known.json`.
- `refused`, `stopped`, `different`: they fail.

`known.json` only takes widths, heights and places of boxes and `iterationCount`, with their cause, in builds with the
same pages and the same lines. It takes no page, line, setting, warning or record. An entry that nothing needs fails
the run, so the list only gets shorter.

`--mode start` is for the work on the engine before the worker gives it everything. It passes the continuation as the
`start` of a manifest and refuses only a whole book in one document. The outline, citations and pages of later chapters
are not passed, so those builds differ.

## Where it stands

The first run, on 30 December 2026 with the module of 17d8a0e727 (the default features): 3,765 builds of 67 editions,
391 of them in the 25 made books. `lines` are the same words in the same places, `record`
is what the paginator keeps.

| Mode of the command | Builds | Taken | Same pages | Same lines | Same look | Same record | Good |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `worker` | 3,765 | 289 | 288 | 275 | 264 | 288 | 204 |
| `start` | 3,765 | 3,628 | 3,467 | 2,868 | 2,504 | 3,484 | 1,812 |

In the worker, 3,317 builds are refused for `continuation`, 128 for `chapters`, 13 for `outline`, 12 for `citations`, 3
for `laterPageIds` and 3 for a family without a file. Of the 881 of `paginate` and `book` in the public books it takes 42.

A recording of everything takes about six minutes and 900 MB, and a comparison about four with `worker` and nine with
`start`, two books at a time on a busy computer. `alf-layla.ar` needs 8 GB of memory.

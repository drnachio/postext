# Reviewing a returned Word book

## What the editor reads

A returned DOCX can be much larger than the manuscript. A positioned
facsimile may contain a separate run for each short piece of text. On
1 January three formatted books in the Word integration suite failed
before the first edit in the installed package ([#2855](https://github.com/drnachio/postext/issues/2855)).
Alf Layla exceeded the ordinary member size and the other two exhausted
the ordinary XML node budget.

| Book | Chapters | DOCX bytes | Main XML bytes | Independent edits |
| --- | ---: | ---: | ---: | ---: |
| Alf Layla, Arabic | 68 | 16,957,273 | 366,689,544 | 45 |
| Hongloumeng, English | 63 | 9,379,119 | 250,243,160 | 57 |
| Paradise Lost | 17 | 2,873,014 | 69,680,161 | 12 |

With the `publication` feature, `postext::engine::publication::word::BookReview`
reads the returned file and prepares a revision against the original
document. `BookReview::status` identifies an embedded map, a surviving
trace or neither. `open` reads the stories and checks their integrity.
`apply` and `apply_named` propose edits against a document. Inspect the
result, including conflicts, before saving. For conversion of arbitrary
files, `WordDocument` retains the visible blocks for import.

The [session](../crates/session/README.md) calls `wordReviewStatus`,
`wordRebuild` and `wordReview` and the two-input command
`postext import-docx returned.docx book/` use this review reader.
The generic one-input conversion keeps its ordinary limits.
The installed [editor entry](sandbox/README.md#editable-word-files-from-installed-packages)
uses the Rust reader even for a facsimile written from supplied pages
by the TypeScript adapter.

## Limits

Only the UTF-8 main story selected by the package relationships may
stream up to **512 MiB** and **24 million XML nodes**. The pull reader
aims for 512 KiB per batch. A complete paragraph or table with its
wrapper must fit the 32 MiB batch limit. Visible conversion blocks
can be released after each batch, while bookmarks, comments and
recovery data survive. Total memory still depends on the review data,
images, chapters and compressed input.

The ordinary 256 MiB member and two million XML node limits still
apply to side parts. The outer archive, total expansion and private
map retain their respective 512 MiB, 1 GiB and 64 MiB budgets. A second
oversized member, even unused, is refused. A relationship that names
an oversized story as another kind of part cannot force a whole-file
read. The [small-budget tests](../crates/engine/src/publication/word/read/opc/tests.rs)
also cover a renamed main part, oversized UTF-16 input, a single huge
element and errors late in the stream. Explicit limits on
`WordDocument::open_with` continue to apply.

## Replay and cost

The [native replay](../crates/engine/examples/word_corpus.rs) checked
664 books in each design. The 1,328 originals, 922 edits in semantic
copies and 914 in formatted copies gave the expected chapter text,
chapter count, file names, titles and edit reports in **3,164 of 3,164**
returns. The [public package probe](word-editor-books.mjs) checked the
three large originals and all 114 edits against the 1.x recordings.
All 7,003 chapter comparisons passed, including unchanged chapters and
the input supplied by the editor. These counts describe the tests
and are separate from the [desktop Word checks](desktop/README.md#microsoft-word-for-windows).

For each large book the native command also checked the original and
the last change in dry-run mode, and wrote the first change in a
temporary project. Reading all chapter files back verified that the
dry runs left them untouched and only the intended word changed on
disk. In a separate one-input conversion the ordinary reader refused
the same three originals and created no output.

On an Apple M4 with 10 cores, 32 GiB and macOS 27.3.1, run the same
Rust 1.99 release example in five pairs of fresh processes per
original, alternating the first reader. The full reader here has
explicitly increased budgets (`--large`) so both readers can finish.
The default general reader refused these books. The table shows
medians of process peak resident memory and of the read phase alone.
It excludes edit application from the read time.

| Book | Full MiB | Review MiB | Full ms | Review ms |
| --- | ---: | ---: | ---: | ---: |
| Alf Layla | 380.55 | 304.88 | 2,964.89 | 2,985.34 |
| Hongloumeng | 229.22 | 181.25 | 1,958.62 | 1,925.12 |
| Paradise Lost | 113.00 | 95.30 | 536.93 | 534.59 |

The native change saves memory. Read times are close. In a separate
single Node 24.22.1 process the unpacked web package applied the 117
returns using WASM. The process peaked at 466.81 MiB. The following
nearest-rank percentiles measure an entire `applyDocxEdits` call with
the bytes already in memory. Other work was running on the Mac.
The small samples describe these books only. They are unsuitable as
a latency target for interactive edits.

| Book | Calls | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: |
| Alf Layla | 46 | 7,732 | 8,373 | 8,876 |
| Hongloumeng | 58 | 5,359 | 8,119 | 8,198 |
| Paradise Lost | 13 | 1,784 | 2,057 | 2,057 |

## Repeat from the repository root

Use an empty absolute working directory `d`. Keep it private. The
recordings contain complete manuscripts and their private maps.
Use the source test configuration for the 1.x oracle and the
[installed build](STATUS.md) for the second pass. Run the two variants
together for the original recording. Record numbers depend on order.

~~~sh
set -eu
mkdir "$d/record"
(
  cd packages/postext
  unset WORD_CORPUS_VARIANT WORD_CORPUS_ONLY
  CI=1 POSTEXT_ENGINE=wasm POSTEXT_THREADS=1 WORD_CORPUS=1 \
    WORD_CORPUS_RECORD="$d/record" pnpm exec vitest run --maxWorkers=1 \
    --silent=false --reporter=verbose src/word/integration/corpus.test.ts
)
(
  cd rust
  CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
    cargo build --locked --release --target-dir "$d/target" \
    -p postext-engine --example word_corpus
)
reader="$d/target/release/examples/word_corpus"
env PATH="" "$reader" "$d/record" "" --review > "$d/native.jsonl"
(
  cd packages/postext
  unset WORD_CORPUS_ONLY WORD_CORPUS_RECORD
  for design in semantic formatted
  do
    CI=1 POSTEXT_THREADS=1 WORD_CORPUS=1 WORD_CORPUS_VARIANT="$design" \
      pnpm exec vitest run --config vitest.packaged.config.ts \
      --maxWorkers=1 --silent=false --reporter=verbose \
      src/word/integration/corpus.test.ts
  done
)
mkdir "$d/unpacked"
(cd packages/postext && pnpm pack --pack-destination "$d")
tar -xzf "$d"/postext-*.tgz --strip-components=1 -C "$d/unpacked"
ln -s "$PWD/packages/postext/node_modules" "$d/unpacked/node_modules"
node rust/migration/word-editor-books.mjs "$d/unpacked" "$d/record" --all
~~~

The final probe without `--all` runs the original and the first and last
edit of each book. Add `--cli "$binary"` to repeat the dry runs and
the applied copy. For the native
measurement choose the `formatted-NNNNNN` file stem by the `name`
in its recording manifest and run both commands on each original.

~~~sh
/usr/bin/time -lp env PATH="" "$reader" "$d/record" "$stem" --large --unchanged
/usr/bin/time -lp env PATH="" "$reader" "$d/record" "$stem" --review --unchanged
~~~

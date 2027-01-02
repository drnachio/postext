# Native engine decisions

Recorded before changing the implementation, 2026-12-19, [#2441](https://github.com/drnachio/postext/issues/2441).
Status describes the design selected for implementation. Evidence for shipping a capability belongs
in [the programme](README.md) and its individual issues.

## 001 — Own the publication in the Cargo workspace

**Accepted.** Add a host-independent engine above the existing parsing, shaping, measurement,
pagination and compression crates. Keep the existing WASM and N-API dispatchers as boundary
adapters. Neither is an engine dependency. Make a separate opt-in entry point available from
the public SDK while its historical commands keep their documented behaviour. Name the native
executable separately during coexistence to avoid shadowing the installed CLI.

The operation graph is input bytes → validated document → resolved runs → measured paragraphs
→ placed pages → immutable snapshot. The source and semantic model also feed reflowable
publishers. A page writer walks the snapshot. An exporter cannot silently request a different
composition path. A native error never triggers a process, system font lookup, network request
or invented glyph width. Missing coverage, unsupported configuration and approximation are
observable. Keep a strict path for production. The legacy package remains the reference for
unverified inputs.

The package manifests currently include private, unpublished path dependencies. Test a separate
Cargo consumer and the actual packaged source in isolation before changing publication. Never
register new public crate names, publish unversioned path dependencies, fetch source in a
build script or require JS to compile the native library. Prefer a single distributable SDK
with the same versioned source as the workspace over publishing internal buffer ABIs.
Maintain the previous client and its minimum compiler contract separately from the native path.

## 002 — Separate host policy from document state

**Accepted.** An engine owns reusable face handles and caches. A document owns source,
ordered chapters, an editable semantic representation, explicit configuration and resource
identities. A provider resolves safe relative names to bytes with limits. No ambient working
directory, browser globals, clock or implicit font download participates in layout. A folder
adapter belongs at the edge. Version and migrate configuration independently of the ZIP
manifest version. Preserve unconsumed metadata and original text on round trips.

A session retains resolved settings, measured paragraphs and page continuation state. A result
is an immutable snapshot, safe to retain across later edits. Cancellation only drops tentative
work. Progress reports describe completed stages and pages and belong to the operation.
Share immutable inputs across workers. The existing ShaperRegistry is local to one worker.
Do not declare it Send or Sync by fiat. Speculate only on independent work. Join in source
order and validate continuation before publishing. Any cache influencing output needs all
its semantic inputs in the key, including font identity, axes, language, direction, break
policy, width, reference state and resource dimensions.

[Typst's World interface](https://docs.rs/typst/latest/typst/trait.World.html) provides a useful
boundary for source and font ownership. [Rustybuzz's shaping example](https://github.com/harfbuzz/rustybuzz/blob/main/examples/shape.rs)
illustrates why direction, language and features travel with text. Keep Postext's existing
shaper, measurement arithmetic, word boundaries and line-breaking decisions as references.

## 003 — Make positions and snapshots explicit

**Accepted.** Own the typed tree in Rust. Borrow pages, frames, columns, blocks, lines,
visual runs and glyph clusters directly. Keep separate logical order, paint order, bidi
affinity and generated content. Map original, unnormalized UTF-8 bytes and UTF-16 code
units by chapter. Use half-open ranges. Reject a cursor in the middle of a scalar or
surrogate pair. A shaped cluster may cover several characters. Repeated hyphens, numbering,
leader dots and kashidas need source anchors, never fabricated offsets. Annotation geometry
uses the same sheet transform as hit testing.

Distances are f64 physical pixels at the document DPI, top-left origin, x right and y down.
Convert to PDF points or device pixels at the boundary. Clip and transform in paint order.
Keep the PVDT v1 header, payload meanings, checksum and little-endian arrays stable.
A Rust struct has no implicit wire or C layout. Use an explicitly versioned protocol for
new capabilities. Never label an incomplete payload PVDT v1. Keep old decoding available
and test both directions against the released JS codec.

## 004 — Recompose from verified boundaries

**Accepted.** Measure a changed paragraph independently when markup and entering state
permit. Share the untouched pages and offset tables. Keep relative ranges in reusable
data and translate them at the owning boundary. A candidate rejoin must match the next
source identity, geometry, pending spacing, counters, floats, notes, cross-references,
templates and incoming state. Otherwise continue through the affected suffix. A changed
dependency may move the earliest dirty point before the edit. Conservatively fall back
to a clean build for effects whose boundaries are unknown. Diff after a full rebuild
is not evidence of incremental composition. Report work performed and compare with a
fresh build. Preview is provisional and may refuse changes with global effects.

[Zed's persistent sequences](https://zed.dev/blog/zed-decoded-rope-sumtree) informed
the use of shared subtrees, prefix measures and cheap snapshots. Measure the cost of
retained history as well as time to update. Prioritize a current visible edit before
background pagination. Let the host schedule or cancel work without requiring an executor.

## 005 — Treat rendering and publication as consumers

**Accepted.** Resolve paint into page-local operations for positioned glyphs, paths,
images, transforms, clips, opacity and compositing. A visitor can select a page and
region and borrow geometry. Keep semantic reading order available independently.
Invalidate affected bounds, including decoration and ink overhang. Cache glyph images
by face, axes, glyph, transform and scale in the renderer. Zoom does not reflow.
Virtualization needs a page index and stable damage information. A page cache should
have a byte budget and be disposable without affecting output.

[Darkline](https://github.com/anomalyco/darkline/blob/dev/README.md) exposes both a
native reader and command-line operations with a CPU tile path.
[Rune](https://github.com/anomalyco/rune/blob/dev/ARCHITECTURE.md) separates paint,
presentation and GPU ownership. [Vello's headless example](https://github.com/linebender/vello/blob/main/examples/headless/src/main.rs)
and [wgpu](https://github.com/gfx-rs/wgpu) are possible adapter designs. No device,
windowing library, GPU dependency or event loop belongs in the layout crates.

Use separate publication features where dependencies justify it. Visual export needs the
original glyphs and fonts, logical text, tags and profiles. Reflowable export needs semantic
source, reading order, resources, links and language. Derive both from the same document.
A valid container or successful machine validator alone does not establish accessibility.
Keep external validators as optional tests. Never declare a PDF conformance target until
its full rules, font and color handling and tagged output have been checked.

## 006 — Require evidence before switching a host

**Accepted.** Ship the integration additively. Compare old host, new native and new WASM
on identical source, resolved inputs and font bytes. Verify the actual backend. Compare
lines, pages, cluster positions, source ranges, geometry, reading order, reference targets,
warnings and preflight with first-difference reporting. Include invalid input, editing,
multilingual, table, resource and long-book cases. Track unexplained differences as
failures. Only remove the superseded host rule after its tests run against the shared
implementation. No approval of a missing capability is implied by these decisions.

## 007 — Extend the original scanner without changing its host contract

**Accepted.** Preserve the compact arena ABI and the legacy caller's explicit
fallback decision. Give in-process callers a separate entry that can consume
special blocks on the same line index. Reuse the scanner for ordinary blocks
and its attribute, plain-text and ruby paths. Decode into a typed, persistent
model. Store block-relative offsets to share the suffix after an edit.
Front matter, glossary and annotation passes retain original source anchors.
Use the pure Rust yaml-rust2 event reader without encoding conversion to parse
UTF-8 in memory. Bound nesting and event count before building a metadata
tree. Disallow file includes, executable front matter, explicit tags and alias
expansion. This is a read path, independent of document layout and publication.
Historical API compatibility still requires differential checks for edge syntax.

## 008 — Resolve fonts per publication and share immutable bytes

**Accepted.** A font face has a family, weight, style, collection index,
variation coordinates and explicit distribution policy. Registration supplies
the bytes. A project can provide its own faces through its read-only provider.
Never scan the host operating system implicitly. A missing face is an error
or a diagnosed substitution through an explicit fallback. Preserve document
order when ranking equally suitable faces. Use identifiers local to a font
set so one book cannot silently see another book's private fonts.

Share decoded font bytes between the face, shaping handles and retained
snapshots with Rust's reference-counted immutable slices. Keep shape plans,
word caches and scratch buffers local to one worker. Never mutate the axes of
an instance already referenced by a result. Create a separate font instance
for each variation tuple. Use the existing WOFF2 decoder and the existing
[ttf-parser face access](https://docs.rs/ttf-parser/0.25.1/ttf_parser/struct.Face.html)
through the shaping crate. Record outline and embedding restrictions for
publication. A successful shape conveys no redistribution rights.

Expose the typographic primitives without a display dependency. Use the
existing Rustybuzz, measurement, bidi, line-breaking and column-split kernels
through Rust calls. Preserve the integer OpenType cluster and positioning
results until conversion into page-local coordinates. Never require the
legacy TypeScript recovery path for an oversized word or unsupported script.
Any provisional line-breaking path has to identify its use and remain subject
to the differential tests. Compare the supplied font, features, run direction,
script and language before attributing a geometry difference to rounding.

## 009 — Store the existing language data once per build target

**Accepted.** Embed the same compressed dictionaries and original notices
as the existing host. Strip the base64 envelope when preparing the Rust
source package. Include a compact character bitmap for the historical
case-insensitive BMP splitter. Compile on first use and share immutable
tries across workers. Keep passage rules and exceptions in the document.
Never switch a process-wide active language during composition.

Use the existing Liang and word segmentation kernels. The selected
Unicode properties and scripts already participate in shaping.
Use Unicode normalization for matching exceptions without changing the
source. Use [Unicode line breaking](https://docs.rs/unicode-linebreak/0.1.5/unicode_linebreak/fn.linebreaks.html)
for additional break opportunities, constrained by extended graphemes,
dictionary boundaries and the established specialized composition rules.
Unicode data versions are pinned by the workspace lockfile. Treat an
upgrade as a conformance change. Generating data requires Python only
when maintaining the source assets. The library reads embedded bytes.

## 010 — Share paragraph decisions, keep geometry in the native object graph

**Accepted.** Keep one solver for both entry points. The existing WASM
entry continues to pack typed arrays. A native entry borrows the line and
segment records directly. It accepts document-level break opportunities
after language and author overrides. Never round measurements to pixel
integers internally. Only the differential probe quantizes interchange
geometry and records the units used.

Resolve publication settings into typed Rust styles before measuring.
Keep the public engine's versioned defaults in a checked data file during
coexistence. The maintenance check compares the exact resolved defaults
from the baseline host, and fails on drift. JSON settings remain accessible
for extensions. No intermediate paragraph, glyph, page or book layout
requires JSON. A rendering consumer sees a tree of immutable pages with
ordered fragments, shared line content and local source positions. Page
coordinates are physical document pixels at the specified DPI. A line
retains both its natural advance and its final justified extent. Glyph
origins include shaping offsets and are independent of device scale.

A missing configured family can only fall back to a face explicitly
registered by the application or project. Report substitutions and missing
glyphs. A request without usable fonts fails before publication. Keep the
earlier snapshot valid when layout, resource access or cancellation fails.

The direct read API has an explicit revision boundary. A block ordinal,
font ID or geometry result belongs to one snapshot. Share text and
geometry under persistent indexes, with local offsets resolved on demand.
A partial update must preserve the same output as an independent full
composition. Reject stale edits and widen invalidation when the retained
flow, style, references or parser context cannot be proven equivalent.

## 011 — Keep the pagination boundary internal

The existing pagination kernel takes contiguous numeric slices. Reuse its
widow, orphan and keep decisions in process. A worker retains those buffers
only for the duration of a run. Convert the result directly into immutable
page fragments. Each fragment addresses an original block. The index in
the opposite direction supports split paragraphs. Numbered references
read labels from the preceding pass and terminate at equality or a
diagnostic limit. A completed result is published atomically. Cancelling
a pass leaves the prior revision available.

A layout unit is one document pixel at the configured DPI. Absolute
positions use the top-left origin of the physical page. A line box and its
aligned glyph origin are distinct. Line text remains logical and runs are
placed in physical order. The logical block index and the page index are
persistent sequences. Sharing an immutable page across source revisions
is safe because the page only retains block-relative text positions.

The Rust API currently exposes immutable views and documented fields.
Indexes, font handles and byte offsets belong to their snapshot. Consumers
must retain that snapshot when caching them. No stability promise extends
to memory layout, field addresses, internal tree shape or a serialized
form of these structs. The existing JSON and PVDT contracts remain in force
in the compatibility packages. A native codec requires its own parity gate.

## 012 — Prove reuse using inputs and flow dependencies

Each revision owns persistent chapter and page indexes. Retain the fully
resolved text, explicit source length, style, measure and natural paragraph
before any balancing attempt. These values are the cache key for text
composition inside a session with frozen fonts and language resources.
Compare them directly. A short hash alone cannot establish equivalence.
The normal pagination pass records participation in balancing, including
unsuccessful attempts, because a different word may make the same
alternative fit.

An edit specifies its base revision and exact UTF-8 endpoints. Validate
both before parsing. A local replacement is eligible for the small update
path only if the affected unit remains a self-contained paragraph without
nonlocal markup. Reuse its resolved style and prove that the flow inputs
are unchanged before replacing the affected fragments. Book-level work is
required if those proofs fail. Keep the last published revision intact
until the final cancellation checkpoint. A preview never commits. Report
geometry invalidations independently from the source edit, since unchanged
pages can move in the source coordinate system.

## 013 — Distinguish source, caret edges and painted ink

Use Unicode grapheme boundaries for navigation. An insertion has an
affinity and two physical endpoints. RTL reverses the association of the
endpoints with logical character edges. Vertical progression swaps the
inline and block axes. A transform is applied only after this mapping.

Preserve each font's glyph substitutions and outlines across discretionary
break opportunities inside a word. Keep the letter edges used by the
interchange geometry as a separate sparse array, including the spacing
budget at internal break opportunities. The compatibility calculation is
bounded to Latin segments of at most 32 graphemes inside words of at most
256 bytes. For longer segments the shaper positions remain authoritative.
A ligature without explicit internal measurements shares its advance among
complete graphemes. An authored soft hyphen can take a logical cursor step
even when it has zero ink. Generated hyphens cannot introduce a new source
offset. The hit test inside a block and optional snapping to the nearest
text have separate entry points.

## 014 — Keep the VDT, drawing and rasterization separate

`Snapshot::paint` visits a single page in paint order. The caller decides
the device transform, whether to materialize the command list and which
resources to decode. A command borrows a positioned run or media reference
for the lifetime of the snapshot. Groups carry semantic owners, affine
transforms, clip, opacity and blending. An early error aborts traversal,
so a backend should discard its partial frame on failure.

A glyph maps from design units through variation, scale, rotation, pen
position, line origin and enclosing groups. Reuse an outline across zoom
levels. A cache owns the font collection it indexes and bounds its retained
outline payload by bytes. A texture atlas or a decoded image cache belongs
to the device, with its own lifetime and scale policy. Ink bounds, including
overhangs, participate in dirty rectangles and culling. Text hit testing
continues to use logical caret edges. No window toolkit, OS font service,
GPU adapter or drawing surface is required.

## 015 — Keep physical and semantic publication paths distinct

Expose publication as an optional Rust module. Page outputs take the
positions in the display list. Flowing outputs traverse logical blocks
and annotations once, without reassembling paragraphs from line endings.
They share metadata, resource resolution, escape rules and the existing
Rust ZIP and deflate implementations. A snapshot is immutable during
export. Inputs stay in memory and resources come from the document's
provider. Do not select an external program when a capability is absent.

Keep CPU rasterization behind a separate Cargo feature. Use the same
design-space paths across output resolutions. Select a pure Rust vector
backend and limited image codecs only in this feature. Reject impossible
extents before allocating pixel storage and never resolve an SVG's external
path on the host. A publication that cannot honor a requested profile
must surface a typed error. Validation programs are test dependencies
and never run inside the engine.

## 016 — Reserve page space in the existing flow solver

Measured blocks, logical source identities and physical slices have
different lifetimes. Keep one measurement of each object. An anchor
pass computes a sparse sorted list of available depths by page and
column. Feed that list to the existing widow, orphan and keep rules.
A fully reserved frame may be skipped. An outsize indivisible block
falls back to the existing forced-placement policy only in an ordinary
frame. The old flat-buffer API passes an empty list.

Re-evaluate anchor positions with a bounded pass count. Measure the
anchor relative to the preceding reservation, so a top float does not
displace itself to the bottom on the next pass. Preserve logical block
identity and distinguish the maximum frame from the area available to
text in the public VDT. When an illustration is the only content between
breaks, leave a physical anchor in flow. Report non-convergence.

Versioned shaping also affects geometry. Preserve legacy independent
syllable widths for plain text when the migrated settings select the
host model. Rich and OpenType runs retain their own shaping policy.
The engine must never consult a browser to interpret that setting.

## 017 — Scope caches to immutable inputs

Keep resolved settings and successfully decoded project faces on the
immutable edition. Revisions share them. Application fonts join the
session after this step and never enter the edition cache. Neither a
failure nor a permissive partial result may satisfy a later strict read.
Resource callbacks, font decoding and cancellation callbacks run outside
cache locks.

A language collection and its clones share a bounded set of built-in
compiled dictionaries. Each worker checks its own registrations first.
Compile on a miss outside the shared lock and retain the instance that
won the first insertion. There is no process-global list of custom
dictionaries, private fonts or document settings. Sessions keep
measurement buffers and shaped word caches exclusive to one job.

## 018 — Share the print transform between checks and output

An output profile belongs to a job. Resolve it from explicit ICC bytes
or an optional catalog of the existing CC0 press profiles. Never consult
an operating system profile, display device or external converter. Keep
the profile bytes for PDF output intents. Validate each tag's extent
before constructing a view into any curve or lookup table. Cache no
profile solely by its short interchange checksum.

Use the same rendering intent, neutral ramp, paper white and black point
when checking ink coverage, separating vector colors and building image
lookups. Use the existing colorlut kernel for image interpolation.
Keep RGB to Lab conversions available without an installed catalog.
A requested CMYK job with no usable transform must report the problem.
An embedded profile alone does not establish a PDF/X or accessibility
conformance claim.

## 019 — Inspect retained geometry with a shared press policy

Resolve the edition's colorants once per retained style sheet. Preserve
authored CMYK and named spot channels before considering an ICC transform.
For jobs with a limited set of plates, search the same single and paired
plate combinations in the same order as the published implementation.
Reject a projection above 64 colorants to bound the quadratic search.
The selected and fallback mixes are available to output backends.

Keep placement resolution separate from the file's pixel dimensions.
A single image can appear with multiple destinations or crops. Read
headers once per file per check, keep source identity per placement and
allow a consumer's decoder to provide metadata instead. An unreadable
file produces a diagnostic even if its declared dimensions are available.

Retain the origin of page furniture and the paragraph color before
emphasis for interoperability. The public 1.x checker uses segment base
colors and skips inherited column rules. Explicit painted-color and
additional-rule checks can expose production problems it misses. Report
such findings separately when comparing the existing public contract.

## 020 — Expose logical reading order and deterministic publication metadata

A reading item borrows resolved paragraphs before line breaking. Keep
one logical item per paragraph across physical pages, plus the figures
triggered by that paragraph. Preserve original cell text and attributed
captions beside their placed lines. A semantic writer must never insert
an automatic line-end hyphen into an author's original word.

Use the existing ZIP writer with fixed timestamps and stable entry
ordering. Produce an uncompressed EPUB mimetype first. Carry explicit
metadata ahead of edition defaults. Use the same URL-namespace UUID v5
algorithm as the public EPUB package for missing identifiers. The
optional publication feature uses the pure Rust uuid crate with only
v5 enabled. No clock, randomness, host process or web APIs are needed.
Use a caller-supplied UTC modification stamp for a release build. A
missing timestamp has a documented reproducible fallback.

Use native SVG geometry for fixed pages. Supply structured, linked
reading content in the page document and exclude duplicate visual
outlines from its accessibility tree. Keep the flowing writer independent
of a reader's viewport or installed fonts.

## 021 — Emit bounded archives one member at a time

A long fixed EPUB can have more than ten thousand members. Holding
every raw SVG and XHTML buffer until the final DEFLATE pass makes peak
memory grow with both encoded and uncompressed book size. Give the
existing pure Rust compression crate an incremental ZIP32 writer. Use
the same headers, CRC implementation and compression routine as the
batch API. Retain the output, name index and central directory only.
Validate the final encoded budget including directory records on every
push. A rejected entry leaves the writer usable. Check cancellation
between members and keep incomplete archives private.

First compare identical inputs, compression levels, timestamps, order,
member names and final bytes. Any later change to compression policy
must independently verify the decoded members. Keep the existing
WASM batch interface and its byte contract.

## 022 — Separate assessment records, placement and playback

Resolve assessment fences from the same native parsed chapters as the
book. Keep semantic questions, slot identity, answers, grading, source
anchors, labels and shuffling independent of both page layout and the
browser. Use the same seeded permutation as the released evaluator.
A page adapter can locate a slot by block and span. Selection of course
units uses chapter-local UTF-16 offsets including front matter. A
reflowable unit owns only its selected blocks. A fixed unit includes
the whole touched pages. Only the unit containing the exercise fence
owns the score, even on a shared page.

The Rust publisher writes content, packaging, navigation, sequencing,
localized words and choice of answer policy. An LMS requires a browser
adapter in the exported course. Package the existing player, stylesheet,
exercise interaction script and ADL schema data as immutable content.
Use `course-assets.mjs` during maintenance to compare these bytes with
a course produced by the released package. They are never evaluated
by Cargo, the compiler, the CLI or the native engine. JavaScript runs
only in the learner's reader. A build without course publishing should
not ship playback assets.

Never infer consent to distribute hidden answers from the presence
of keys in an author's file. A keyless course must strip worked solutions
and per-slot accepted answers. Report unavailable local grading and keep
the public submission structure. Do not expose the solution as the
visible text of an unanswered blank.

## 023 — Distribute a direct SDK through the existing Cargo package

Keep `postext-engine` as the canonical workspace library. Re-export it as
`postext::engine` and make the main native types available at the crate
root. Preserve the command builders, `Postext`, command errors and reports
for existing clients. The native API cannot discover or download a
command. Disable the optional `download` feature for a build without
the HTTP client. Keep deployment choices explicit for fonts, press
profiles and extra output formats.

The existing registry identity and trusted publisher belong to the
single `postext` package. Cargo cannot publish a graph of private local
dependencies as one path dependency. Publishing the intermediate kernels
would reserve a dozen new public package names and force separate releases.
Use the normal path dependency while developing. For a registry release,
stage a standalone source package in a fresh directory using the
release-only `postext-package-sdk` tool. It collects the engine's reachable
workspace crates using Cargo metadata and turns the internal crate roots
into private modules. Only identifier paths in the source token stream
may change. Comments, strings, licence files, module layout, external
dependencies, feature gates and bundled resources must be preserved.
No generated copy goes into source control. The release step builds the
actual staged package, tests its API and inspects its contents before
trusted publishing. Applications need only Cargo and Rust.

Keep the regular package's published features usable independently of
the repository. Test the developer checkout, standalone archive outside
the checkout, the lowest supported Rust toolchain, native targets and
an empty PATH at runtime. Reject mismatched paths, unknown dependency
types and accidentally omitted assets in release tooling. The workspace
uses a local `core_maths` patch for reproducible embedded WASM builds.
A downstream crate must resolve the ordinary transitive registry crate.
Compare actual shaping, geometry, edits and exported bytes in both builds.
The current release stays on its existing public API until the checks
pass. No new crate registration or publishing credentials are needed.

## 024 — Ship an explicit native executable over the same SDK

The existing command clients invoke a separately downloaded program. Changing
that executable under them would make an unsupported option look like a
successful publication. Keep the existing distribution and introduce
`postext-native` under a Cargo feature. This binary must call the public
in-process API, work with an empty PATH, and have no download or child
process fallback. Reuse the version, command, status, outputs, pages,
warnings and timings fields of the current JSON protocol. A request outside
its implemented command and option set fails with a usage error. Do not
substitute a different export, content policy, proof or accessibility claim.

Paths, stdin, argument decoding, filesystem output and formatting the
response belong to the executable. Parsing, edition resolution, selection,
geometry, checks and encoders belong to the engine. A build may temporarily
override the *resolved* configuration and chapter selection. These choices
must neither rewrite the source manifest nor drop edits from an unselected
chapter on save. Retain the immutable provider, validated file index,
source buffers and font bytes. Each generated archive must have deterministic
ordering and dates. Only explicit packing of loose inputs creates a new
manifest. No implicit system font lookup and no network font service.

Exercise both the source checkout and the packaged registry layout with
the old command clients. Keep this entry point opt-in until the full CLI
surface, validator outcomes and user-visible diagnostics have parity.

## 025 — Keep editorial checks attached to the measured revision

The public review API operates on a retained snapshot. A combined
review shares one ICC transform between preflight and contrast. Pairs
retain full precision until a protocol asks for a display value.
Requested weight and slant remain properties of the glyph run even
when a different physical font is selected. Unknown image backgrounds
are counted separately. Content notices and readings use source
positions, never display-string indices. The CLI only formats these
records, resolves file names and applies exit policy.

## 026 — Keep physical frames and logical child addresses

Represent each placed callout as a frame with its own style and
paintable furniture. Keep the inner fragments in the same page index
as body text. The frame records a child range and the children retain
their source block addresses. This lets caret geometry, accessible
reading, invalidation and rendering all consult the placed result.
Store the actual painted frame bounds separately from space reserved
to return subsequent text to the baseline grid. A split frame retains
one source identity across placements. Float reservation is settled
before closing-page compaction so that lifting the last illustration
cannot silently change an earlier line or the chapter's page count.
## 027 — Retain whole sessions behind an optional, versioned byte interface

**Accepted.** Keep Rust callers on the typed SDK. Provide a separate
`postext-session` build for C and Python and for WebAssembly, plus an
opt-in adapter in the existing N-API module. All three expose protocol 1
over the same Rust request handler and the existing composition session.
An instance owns its engine, registered faces, document and latest VDT.
Consumers open another instance to retain an independent book. Use
per-thread handles, never pointer casts as handles. Closing an instance
releases its retained state. Never reuse an expired identifier. Data
pointers refer only to staging and response buffers. A caller must not
retain such a pointer beyond the next mutating call. Only one operation
may run on a handle at once.

Use a small UTF-8 JSON command for names, options and scalar arguments.
Pass projects, Markdown, resources, fonts and exports as separate raw
bytes. Expose bounded queries, including individual pages, lines, hits,
carets, selections and per-edit invalidation. Do not copy the VDT out
during a compose or an edit. Revisions and source units belong to the
protocol. Reject stale writes. Structured errors are values and do not
initiate an implicit download or a fallback to a different engine.

Keep the new TypeScript entry separate from the existing 1.x exports.
Accept a supplied WebAssembly instance or its bytes, or a supplied
addon, so hosts choose loading, caching and scheduling. Use the same
entry in a worker. For the standard Python library, bind the C symbols
through [ctypes](https://docs.python.org/3/library/ctypes.html) with
explicit argument and return types. Keep process-based clients intact.
Do not grow the embedded breaker's payload, introduce a native Node
dependency for browsers or route Python through JavaScript. External
validation covers the real shared library, Node addon and WebAssembly
module. Simple compilation to a target is insufficient evidence.

## 028 — Give logical publication its own entry point

A book encoded for an embosser has its own pages and line widths. An
article, an accessible reading edition and an editable manuscript can
also require the source structure before a single font is supplied.
Provide a borrowed logical manuscript over the existing parsed chapters,
source map and publication outline. Build it directly from the document or
reuse the chapters of a retained snapshot. Never infer paragraph order,
markers, words, notes or table headers by extracting text from painted
glyphs. Keep layout-dependent outputs on the snapshot.

Start with BRF and [PEF 1.0](https://braillespecs.github.io/pef/pef-specification.html).
Resolve code and grade once and lay out six-dot cells once, then encode
either format. Keep dates explicit for deterministic archives. Preserve the
1.x text tables, warning categories and supported subset of contractions.
Use the [ICEB rules](https://iceb.org/publications/ueb/) and the
[BANA Nemeth code](https://www.brailleauthority.org/sites/default/files/2025-01/Nemeth_2022-2.pdf)
as references when testing. Matching 1.x is distinct from certification
or review by a qualified transcriber. An unsupported mathematical construct
must trigger a diagnostic and preserve the whole formula as TeX. Never
silently drop a term, send a formula to a service or start a speech runtime.
Keep the math parser independent of the output encoding for reuse in
semantic and accessible publications. Limit formula depth and overall work.

## 029 — Preserve scholarly metadata, article structure and delivery assets

Resolve JATS articles and BITS books from the same parsed manuscript,
counter plan, resource provider, equation tree and reference inventory.
Use one XML identifier registry per publication. Preserve explicit IDs,
deduplicate generated ones deterministically and resolve forward targets
before writing inline references. Read the article's YAML and the book's
front and back matter from the source. Never manufacture a journal, ISSN,
DOI, author, alt text or legal statement to satisfy a grammar. Carry
missing-field and reference findings alongside the result. Consumers
must be able to reject a deficient manuscript before submission.

Support the established [Publishing](https://jats.nlm.nih.gov/publishing/1.4/),
[Archiving](https://jats.nlm.nih.gov/archiving/1.3/) and
[Authoring](https://jats.nlm.nih.gov/articleauthoring/1.4/) branches of JATS,
and the [BITS book extension](https://jats.nlm.nih.gov/extensions/bits/2.2/).
Version, profile, formula and citation choices are request options.
Serialize text separately from markup, preserve significant whitespace,
and emit namespace-prefixed MathML from native nodes. Avoid parsing TeX
through a browser. Keep native schema-independent checks separate from
offline validation with the NLM DTDs. No external entities are resolved
by the library.

Return XML and companion files in memory. Package only completed,
bounded, unambiguously named members using the shared ZIP writer.
Use the same fixed UTC date on every platform, including systems that
would convert a Date to a different DOS local time. Any supplied PDF is
opaque. A [Crossref deposit](https://www.crossref.org/documentation/schema-library/markup-guide-metadata-segments/)
is an XML artifact only. The caller supplies the registrant, resource
URL, contact details and timestamp. The engine never registers a DOI
or transmits a document.

Keep the reference citation processor's scope explicit. The repository's
numbered fixture demonstrates first-citation order. Formatting arbitrary
CSL styles is a separate capability that requires its own parity tests.

## 030 — Interpret the existing CSL data in Rust

Keep the style and locale sources under `packages/postext-citeproc/csl`.
Preserve the attribution, licenses, and local extensions described in
[the original notices](../../packages/postext-citeproc/THIRD_PARTY_LICENSES.md).
Implement the [CSL vocabulary](https://docs.citationstyles.org/en/stable/specification.html)
as bounded rules for structured text, retaining formatting, links and
labels until encoding. Do not copy citeproc-js into the library. It remains
the independent reference in the established JS package. Separate style
parsing and immutable locale data from document-specific disambiguation,
numbering, note context and bibliography sorting. Distinguish citation
identifiers, visible text, rich output and source ranges.

An isolated evaluation of [Hayagriva](https://github.com/typst/hayagriva)
0.10.1 with defaults off and `csl-json` on parsed the APA article and many
other cases. Citationberg 0.7.0 rejected the three shipped 2015 GB/T styles
with multiple language layouts, affecting 69 of 508 control cases.
The candidate dependency graph contained 51 new package names including
the experiment binary. The direct driver also requires adaptation for
Postext locators, rich affixes, narrative modes and HTML conventions.
This is a compatibility finding about these inputs, not a general
assessment of Hayagriva's CSL conformance. The archived
[citeproc-rs](https://github.com/zotero/citeproc-rs) is another potential
reference. Keep both out of the mandatory dependency graph. Reuse the
workspace's XML reader, compressed data and CSL-JSON records.

Offer the processor explicitly to Rust callers. Retain the numbered
reference policy for callers that request it. Resolve configured styles
in the native CLI. If a style cannot be honored, surface the limitation.
No system font discovery, file resolution, network or host locale calls
are allowed in the processor. Treat terms, rich input and attribute values
as data, enforce size and recursion ceilings and reject external entities.
Use the full differential matrix before retiring any existing adapter.

### Data and execution boundary

Keep the 22 independent styles and 21 locales byte-for-byte identical to
the [existing package](../../packages/postext-citeproc/csl). Package them
with their original notices in a deterministic ZIP. Only the directory is
read on the first query. Cache individual immutable trees on first use and
keep user-supplied styles local to their processors. Reject DTDs, cycles,
unresolved macros, overly deep trees and excessive expansion. Each edition
owns the ordering, name collisions, previous notes and number assignments.
Use attributed runs for native consumers. The compatibility encoder escapes
text and emits links only for explicit HTTP(S) addresses.

Use primary weights derived from [Unicode CLDR 48 Chinese collation data](https://github.com/unicode-org/cldr/blob/release-48/common/collation/zh.xml).
[The verifier](han.py) checks a pinned input digest and reconstructs two
little-endian tables covering 26,711 pinyin weights and 27,584 stroke
weights in the BMP unified ideographs and Extension A interval. Unlisted
characters fall back to code point order. The tables total 110,592 bytes
and support direct indexing without an allocator or an ICU dependency.
The [upstream license](../crates/engine/data/CLDR_LICENSE.txt) travels
with the data. This is a bounded primary ordering for citations. Secondary
and tertiary collation across all scripts remain open conformance work.

## 031 — Preserve the original block addresses through CSL expansion

The authored paragraph remains in the parsed chapter. Replacing a
citation by formatted names, a number, a localized locator or a note
must preserve the authored UTF-16 interval as well as neighboring text,
including astral scalar values. Perform substitution on the attributed
runs passed to the existing paragraph composer. Use the same edition
for XML and for print, with explicit policy where those contracts differ.
Retain unknown keys in the output and expose diagnostics.

A single block may introduce several paragraphs or an automatic note
and an entire list. Each generated paragraph has a separate ordinal
within the revision, a purpose, a logical text and a source interval.
All physical continuations share that data. Keep the owner available
as `Fragment::block`. Treat the ordinal like a page or fragment index.
It can change between revisions. Avoid renumbering authored blocks,
making synthetic source edits or copying text back from drawing commands.
Preserve the authored order, the generated position of the list and the
placement of anchored notes as separate concerns.

The [unexpanded baseline](citation-pages.mjs) exercises 20 documents
through `layout-host.mjs --citation-pages`. The two hosts agreed on
24 pages and 138 lines. The direct Rust build before this integration
returned 24 pages and 58 lines, with differences in every document.
An earlier test input incorrectly used `two-columns`. The host accepted
it and Rust rejected it. The comparison uses the documented `double`
selector for both and keeps invalid layout settings an explicit error
in the native API.

## 032 — Separate PDF writing, document semantics and validation

The input for PDF is the immutable snapshot. Borrow the reading order
and source spans for tagging and destinations. Visit each page's paint
commands for geometry. Retain the exact selected face, glyph, cluster and
placement. Never pass an entire book through a JSON or SVG intermediary.
Tags for logical content can span pages. Running furniture and non-content
marks are artifacts. Preserve author-supplied language, reading order,
accessible names, annotation targets, archive policy and print intent.

Put the writer behind the optional `pdf` feature. Use the existing deflater,
ICC catalog, color transforms and native decoders. Use
[subsetter](https://docs.rs/subsetter/0.2.6/subsetter/) for the specialized
task of rebuilding OpenType tables with compact glyph indices. Honor
the embedding flags before calling it. Avoid adding a second layout
engine or requiring a graphics device. Keep a bounded, single-pass PDF
object sink with preallocated references, a cross-reference table, and
per-page command buffers. This permits late emission of shared fonts,
image streams and structure data without a second full copy of the file.
The [pdf-writer](https://docs.rs/pdf-writer/) low-level API is an
alternative if it removes enough of the sink to justify another buffer.
[Krilla](https://github.com/LaurenzV/krilla) is useful for studying
standards compliance. Its document, font and color abstractions overlap
the existing engine and do not cover the whole print contract.

Generate deterministic metadata from the supplied edition and UTC
timestamp. Keep object identities private. Compare extracted text, geometry,
links, metadata, attachments, tagging and raster appearance independently.
Binary identity is expected between identical invocations of each writer.
It is not a requirement between two PDF writers.

Validate every declared A and UA flavour independently with
[veraPDF](https://docs.verapdf.org/cli/validation/). Scope evidence to
the validated files. For structure, follow the PDF Association guidance
on [combined A and UA](https://pdfa.org/resource/conforming-to-both-pdf-a-and-pdf-ua-best-practice-guide/),
[tag syntax](https://pdfa.org/wp-content/uploads/2019/06/TaggedPDFBestPracticeGuideSyntax.pdf)
and [well-tagged PDF 2.0](https://pdfa.org/wp-content/uploads/2024/02/Well-Tagged-PDF-WTPDF-1.0.pdf).
Machine checks do not determine the quality of alternative text, reading
experience or press behavior. Keep the [RTL assistive technology review](https://github.com/drnachio/postext/issues/2417)
open. Treat unsupported requests as typed failures or explicit findings.
Keep validators and observation tools outside the runtime dependency tree.

## 033 — Measure chips and form fields before line breaking

The archival trial exposed a composition defect. The three entries in
the Total line used three missing glyphs. Native layout returned 157.57
document pixels for a line that occupies 854.67 with the original host.
Widening the widgets during PDF generation would leave cursor positions,
line breaks, selection and other renderers wrong.

Resolve the authored style and measure the label in the paragraph engine.
Supply an atomic advance to the same line breaker. Preserve the one-unit
placeholder and its full authored range. Store the box, nested glyphs
and field metadata in the native run. Emit the border and label through
the shared painter. PDF adds a widget at that same location. No binding
should measure a form or interpret its dimensions.

## 034 — Parse form expressions in the engine

A native editor, a print proof and a fillable PDF need the same field
values and dependency lists. Read only the existing five-operation
expression grammar, with explicit depth and size bounds. Expose a typed
tree and an in-process numeric evaluator for Rust clients. Field names
are data. Do not evaluate a script from the source. When interactive
PDF permits viewer actions, serialize only these recognized operations
and escape each literal. Archival profiles omit all actions or reject
the request when strict. Keep editable full-font resources distinct from
page subsets and honor the font embedding bits. Use the same positioned
glyphs and widths for the visible appearance when the value is replaced.

## 035 · Keep trim, bleed and registration geometry on the composed sheet

Treat physical sheet coordinates as canonical for editing, page previews,
links and production PDF. The authored size is the trim size. Cut lines
expand the sheet around it without reducing the text measure. Expose both
rectangles and the bleed box. Clip editorial painting to the bleed, then
paint crop and fold marks in their own group. A screen backend can use
the configured stroke. Press PDF uses the All separation. This retains
one definition of the segments across backends and prevents a page
exporter from shifting glyphs independently of the VDT. Screen gray and
process output are distinct policies. A rendering override cannot alter
the persisted project. Negative proofs invert artwork before marks. See
[print controls](BENCHMARKS.md#physical-sheets-and-colour-controls).

## 036 · Preserve vector artwork at the PDF boundary

A figure belongs to the logical document at each occurrence. Its drawing
payload can be shared. Resolve local bytes and fonts through the same
snapshot as the CPU renderer. Normalize the drawing through the existing
SVG parser. Keep supported paths, clipping, transparent groups and gradient
paints in a PDF Form XObject with its own resources and a bounded view
box. Put the placement transform and the figure's alternative on the page.
This lets two placements reuse a drawing across sizes without losing
separate semantic owners. Do not fetch a URL or discover system fonts.

Approve the entire normalized subtree before emitting any PDF resources.
A partially supported tree must never leave a partially rendered figure.
When an effect needs sampling, use the CPU renderer under the existing
pixel and cancellation limits and report the fallback. Opaque-only
profiles cannot contain a soft mask. Preserve the existing strict error
policy for those targets. Compare both the original host and the previous
native raster route. A missing-image placeholder, omitted clip, or
non-isolated overlap on a host is a finding, not an instruction to erase
an illustration. Retain the discrepancy for review.

Use [the artwork controls](pdf-vector.mjs) and compare at least one plate
repeated across pages with the same plate printed only once. Count
distinct objects and compare the painted region. Looking only for a PDF
Form resource misses empty forms, incorrect transforms and inverted masks.

## 037 · Treat Word as an editable exchange format

Retain the public names and the two underlying writers described by the
[CLI](../../packages/postext-cli/src/outputs/docx.ts). `semantic` selects
a neutral flow document and `formatted` selects the book design in a
flow document. Both consume a manuscript, can resolve the start of a
continued book and do not require page layout. `facsimile` needs placed
pages. The corresponding historical values inside the version 1 map
are `semantic` + `plain`, `semantic` + `book` and `formatted` with no
design. The public format and the internal writer identifier must not
be interchanged.

Share one checked OPC container, relationship registry, styles, text
escaping, font rights checks, field support and export map. Encode text
addresses in UTF-16 for the existing importer. Use the native editor's
source correspondence to keep Markdown syntax out of a replacement.
Recognize generated text, book furniture, atoms, independent stories and
fields. A reconstruction that guesses an ambiguous edit is unsafe.
When matching fails, preserve the current manuscript and return an
explicit finding. Validate the map, chapter and fragment identities,
individual ranges and compressed input bounds before using an offset.

A file that opens but cannot carry a change back to its source fails
the exchange contract. Test both a no-op import and real edits, including
an externally modified source, split runs and offsets after non-BMP text.
Compare against the public TS reader and round-trip API, inspect XML and
relationships independently, and open the results in an external office
suite when available. External readers are test tools only. They are
never invoked by the engine. A facsimile is not proof of semantic parity.

## 038 · Separate reading a Word file from accepting its revisions

Status accepted for staged implementation under [#2448](https://github.com/drnachio/postext/issues/2448).

A generic Word document is an input to a conversion. A review is an
untrusted proposal to change an existing edition. Expose both operations
on a parsed package. Neither mutates the caller's document, follows
external relationships, executes Word fields nor opens files by itself.
The initial reader targets the ECMA-376 transitional package used by
Postext. Honor namespaces rather than the spelling of XML prefixes.
Use the workspace ZIP index with independent limits for the archive,
individual parts and the expanded private map. Reject duplicates,
unbounded declarations and invalid UTF-16 boundaries. Reuse Office Math
fingerprints after ignoring formatting-only changes.

Make the ordinary import usable without a private map. Preserve document
structure, formatting, line breaks, footnotes, embedded templates, assets
and tables. Allow splitting at chapter boundaries. Preserve diagnostics
about lost or unhandled constructs. A fresh conversion can differ from
source Markdown because it reads the visible edition.

For a revision, bind each fragment to the selected chapter id and
export-time text. Read actual bookmark spans, including those split
across runs, and compare within their story. Keep source punctuation
outside replacements. Range coordinates are chapter-local UTF-16 on
the wire and paired UTF-8/UTF-16 in Rust. Rebase through unrelated
edits only when the correspondence is unambiguous. Overlaps, missing
or unverified anchors and generated labels require an explicit outcome.
Keep the original on conflict. Expose the resulting immutable revision
and individual outcomes so the application can review or decline it.

The original importer has a recovery path for files that lost their
map. Such a recovery must be explicit, auditable and tested against the
old writer. Do not equate blind replacement by converted Markdown with
a successful merge. Preserve the existing importers while support for
specific revision types, resources and host rewrites is incomplete.

## 039 · Bound decompression and XML tree lifetimes independently

**Accepted.** The Arabic Alf Layla facsimile in [#2457](https://github.com/drnachio/postext/issues/2457)
has a 366,689,544-byte main story in 16,957,284 compressed bytes. It
exceeds the ordinary 256 MiB entry budget. The main story is a sequence
of Word body children. Building one tree for the entire part makes
memory depend on the sum of their XML, attributes and text nodes.

Keep the ordinary budgets. Larger jobs have to supply larger explicit
entry and node allowances. Offer sequential ZIP entry decoding in the
existing Rust codec, retaining the 32 KiB history specified by DEFLATE.
Do not return a document until the decoded length and CRC have been
checked at the end. Commit neither an incomplete review nor a partial
import on an error, a size limit or cancellation.

Use an XML pull reader for record boundaries and the existing namespace
aware parser for validation and interpretation of complete subtrees.
The small pure Rust `quick-xml` dependency is limited to publication,
with no default features. Its byte search dependency is already present.
It avoids a handwritten XML tokenizer or a second Word decoder.
Keep document, review, field and relationship state across batches.
Treat a single oversized body child separately from the total story
budget. Do not silently relax the limits on fonts, images, custom maps,
note expansion, nesting or archive entries.

Bounded scratch space does not imply constant total memory. The caller
owns the compressed input. The output owns the visible story and review
data. Retain the single-tree path for small parts and UTF-16 inputs.
Check both paths against the same bytes and count nodes across all
batches, excluding only repeated wrapper nodes. Time the original
in-memory operation separately from disk reads and fixture construction.

## 040 · Keep one source block for a listing and share the placement machinery

**Accepted.** The 1.x interchange expands a listing to an opening frame,
the code block and a closing directive. Only the first two have visual
geometry. Forcing this expansion on the native source tree would assign
three identities to one Markdown range, invalidate following block ids
and make a line-number click ambiguous.

Keep the authored `BlockId` and the parser's original line ranges. Build
a breakable inset with the existing callout paginator. Give the outer
frame and inner lines the same stable owner and distinguish them by
visual role. Preserve the expanded ordinal for consumers of the 1.x
interchange. Resolve the inset once per listing and propagate the
effective face, line pitch, tab stops, body width and gutters to its
measurer. Make physical lines carry logical source ranges even across a
split or wrapped line. Generated numbers, continuation signs and titles
must not take any source characters away from the code. Keep unprinted
text in the source and expose overflow explicitly.

This is a composition rule shared by every output, including Word review
boxes. Exporters should consume resolved geometry. A separate path in
one writer that reconstructs the listing from Markdown would leave
other readers, hit testing and incremental composition inconsistent.
Reuse existing font bytes and shaping. No mandatory syntax-highlighting
runtime, renderer or system font is part of this decision.

Gate the change on the independent `--listings` differential. Compare
the declared fields separately from additional tests for visual adornments,
selection and review. A passing page and line projection does not prove
token color or editing equivalence. Retain the original controls when a
defect is traced to the host.

## 041 · Share prepared immutable OpenType faces among workers

The first page of a new session pays for parsing the same substitution
and positioning tables as every other session using the same faces.
The [session probe](../crates/engine/examples/session_cost.rs) isolates
this from document style resolution and from repeated page layout.
On the reference setup a one-row listing requests about 2 MB on the
first pass and 29 KB on its second. The setup call itself requests
40 bytes. A temporary allocation-size histogram counted 1,686 requests
of 544 bytes and 384 of 1,088 bytes on the first pass only. Attribute
the saving by measuring the same input after changing face reuse alone.

Prepare Rustybuzz's face lazily, once per immutable registered face
(including collection index and axes). The prepared value retains its
own reference to the immutable bytes. Never expose a parsed face with
an artificial static lifetime. Keep the existing audited lifetime
boundary inside the shaping crate. A variable-font change in the older
registry API must fork a shared instance before changing the axes.
Plan ids, language and feature handles, scratch, mutable caches and
glyph positions belong to the individual worker. No global mutable
registry, sharing by family name or locking around shaping.

The cache dies with the registration and workers that reference it.
Project-private faces stay scoped to the project. This trades retention
of used layout tables for lower repeated setup costs. Test concurrent
use, release of the original library, variation isolation, legacy
handles, glyph placement and all previous page controls. Measure both
first use and subsequent sessions. Defer any change to the word-width
cache until a separate same-input repeat.

## 042 · Use one lossless scanner for built-in listing tokens

The public highlighter accepts a host callback before built-in
classification. Its output must reconstruct every input row. Keep this
validation and host-owned extensions in the adapter. Implement the
built-in scanner once in `postext-parse` and expose source slices with
token kinds. Keep colors, font selection, labels and wrapping in the
composer. Classifying a token must never rewrite a scalar or consume a
newline. Preserve multiline comments and strings across line boundaries.
Use bounded scanning with linear progress on malformed input and a
separate test of pathological Markdown links.

Use the existing staged UTF-8 buffer to transport the language and
source. Send compact UTF-16 boundaries and numeric kinds back to the
host. Keep the old JS entry points, custom callbacks and their behavior
when an older addon or no synchronous WASM instance is available. The
native document engine never calls a host highlighter. Test the frozen
public token stream independently of line geometry, including unknown
languages, merged runs, aliases, empty rows and Unicode.

## 043 · Share picture parts and keep editorial captions editable in Word

Use the document's own resolver for both Word flows and fixed pages.
Identify each supported bitmap from its bytes before choosing an OPC
extension and content type. Keep JPEG, PNG and GIF bytes without a
decode/encode cycle. The package owns the image relationships and
deduplicates byte-identical parts. Media IDs count the relationships,
while the review fingerprint counts resolved picture resources. Those
numbers differ for two uses of one file and for an SVG with a fallback.

Keep one DrawingML picture writer. A flow paragraph uses an inline
picture with the semantic design's width policy. The facsimile places
a floating anchor using the VDT rectangle, z-order and fractional crop.
Preserve the accessible description independently of visible text.
Omission of a missing or unsupported image must remain observable and
must not discard a caption or silently introduce an external target.

Use the same standalone SVG validation, bounded rasterizer and document
font policy as the other publishers. With the optional raster feature,
keep the vector and provide a PNG for older readers. Keep the 300 dpi
flow and 600 dpi fixed-page policies distinct. Honor the operation's
pixel and archive limits. Document any degradation when a fallback
cannot be made. No network resolution, platform fonts, host graphics
callbacks or Office process are prerequisites for export.

Keep a generated figure number outside the editable caption range.
Preserve the resource target, Markdown spelling, UTF-16 offsets and
formatting in the version 1 review map, even across a line break.
Distinguish a generated label without body text from an authored caption.
Verify both package contents and the legacy importer's interpretation.
An unchanged chapter alone cannot detect a missing image.

## 044 · Expose Word through the session and CLI without a second publisher

Carry the three existing Word formats in protocol v1 as `docx` (book
design), `docx-semantic` (plain) and `docx-facsimile` (fixed pages).
Advertise the first two in `manuscriptFormats` and all three in `formats`.
Older libraries that do not list them can be identified before sending
a request. The session returns owned OPC bytes, with no Base64 envelope
or host file path. Access warnings through the existing export diagnostics.

The same typed Word policy applies to all three exports. A review copy
contains potentially private Markdown by default, just like the public
1.x writer. Reject unknown keys and ill-typed values in `word`. The
explicit `includeSource: false` removes the review map, hashes and
original source. It does not redact the published text or metadata.

Keep `docx --variant` and the default formatted output in the CLI.
Resolve a Word design name as a book condition only if the project
also declares it. Resolve configuration, selection, files and fonts at
the command boundary. Choose the manuscript or the composed snapshot
at that boundary, then call the same Rust writer as the SDK. Permission
to use a face for shaping is separate from permission to redistribute
it in a file. Never silently bypass an embedding restriction.

## 045 · Share resource placement and preserve editable cells in Word

The absence of a layout in a flow document does not mean the absence
of floats. Reuse the logical outline for counters, explicit resource
identities, cross-reference lookup and heading prefixes. A reference
places the resource after its first containing block if it is not shown
explicitly elsewhere in the edition and its resolved position permits
floating. A resource placed `here` requires a block. Share that guard
with composition. Emit independent generated fragments for chapter
numbers, preserving the original Markdown as the only editable heading.

Use real Word tables in the two reflowable designs, with repeating
headers, merged coordinates, column widths, styles, captions and the
original resource in the review snapshot. Cell offsets refer to their
own authored text. Use the existing inline writer for marks, links and
formulas. Fixed pages still take their geometry from the VDT. Locate a
floating table through the fragment's resource identity, as the containing
paragraph can be its citation rather than a table block. Keep Markdown
pipe tables editable as source in the two logical designs as in 1.x.

## 046 · Retain source text at its owning resource

Cells, captions and the note below a resource have independent source
coordinate systems. Do not assign their offsets to the calling paragraph.
Parse the resource's Markdown once for layout. Carry its resolved runs
in the VDT when they provide information beyond plain text. Separate
the resource note from caption numbering, chapter footnotes and page
furniture. A logical reader exposes the two separately, while page
renderers consume the placed lines and existing font handles.

Use the same cell model for rendering, editing and accessible export.
A grid placeholder covered by a span never owns text. The original
resource metadata remains available to a reviewer. Keep native controls
for table boundaries, reading order, feature combinations and mutation
of a proposed revision. Check the Word package, source map and visible
page separately. A difference in one is not evidence about the others.

## 047 · Place table content and rules once

Keep cell-local UTF-16 offsets through hard breaks. Preserve each image,
its crop, intrinsic dimensions, alternative text and placement in the
cell instead of synthesizing a chapter-level illustration. Resolve
column and row spans before distributing extra height to the last row
of a deficient span. A cell's image and lines move as a unit.

Keep grid, horizontal and outside edges parametric. Store booktabs
rules at their final page coordinates, including trim, stroke thickness
and group boundaries. Reuse those decisions in the display list,
preflight and fixed-page output. Keep semantic table rows and cells
in reading order, independent of decorative rules and background bands.
A Word review target identifies the resource and its row and column,
not an index in a serialized or painted table.

## 048 · Resolve Word fonts from the edition's own library

The neutral manuscript remains unembedded. Formatted and page-faithful
Word files can use the document fonts already resolved by a session,
or a library supplied by the Rust caller. An operation that only needs
logical content must not trigger print pagination. A project family
shadows all application weights of that family. Stand-ins must be
explicitly selected, registered and distributable. Avoid exporting the
application's entire font catalogue.

Both the provider's redistribution policy and the OpenType permissions
apply. Keep private faces out even if their font tables allow embedding.
Never copy restricted or bitmap-only outlines, never weaken an embedding
flag, and keep the original copyright and licence records. The library
targets editable review. For preview-and-print-only faces, keep a name
reference and a diagnostic rather than make the document read-only.
Reject unsupported variable or CFF outlines with a diagnostic. Use
entire authorized static faces. Preserve original bytes in the document
and construct a separate Word copy under a deterministic family name
that fits 31 UTF-16 units. Resolve nonstandard weights to their own
family, so Word's four built-in slots do not collapse distinct faces.
Report colliding or unsupported sources. Never seek the host's system
fonts, download a replacement or spawn a font converter.

The existing [OpenType reader](https://docs.rs/ttf-parser/latest/ttf_parser/struct.RawFace.html)
provides the selected face's tables, including collection offsets. Rebuild
the [SFNT directory and checksums](https://learn.microsoft.com/en-us/typography/opentype/spec/otff)
after changing only names and slot metadata. Respect [OS/2 embedding
flags](https://learn.microsoft.com/en-us/typography/opentype/spec/os2#fstype).
Use the standard WordprocessingML font relationships and settings. Test
the authorized output against 1.x at the font-part, style and visible
page levels. An absent, forbidden or invalid face must never result in
a dangling relationship or substitute metadata for the wrong font.

## 049 · Inspect Word input before deriving a project

Keep the parsed story, the import quality report and the converted
project distinct. Count style use and inherited tracking against the
same source blocks consumed by the converter. Walk text boxes, cells
and notes according to their roles. A report can mention a formatting
problem in a paragraph the import policy later drops. A hidden run
must not enter visible Markdown, a review comparison or a rendered
page. Preserve only the information the inspection requires, and
charge all additional reads against the existing entry and document
limits. Do not fetch external relationships.

Choose style targets through the existing Word mapping rules. Apply
spacing only where the book has no setting. Keep the source name,
destination and decision for each candidate. Make the Rust API usable
without constructing a report string or materializing a ZIP archive.
Provide explicit bundle naming alongside the in-memory import route.
Never treat a Word part name, title or resource identifier as an
absolute path. Resolve any output location in the host.

Conversion to a new book and review of an existing one are distinct
operations. Review can produce conflicts, unsupported edits and
comments. A dry run performs the same comparison and no write. A
failed validation or uncertain source mapping must leave the author's
files intact. The saved export map is untrusted input. Never infer
permission to replace an author's entire chapter from a relationship
or an unmatched bookmark. Test with old and edited documents, explicit
style settings, repeated imports and missing or damaged review maps.

## 050 · Treat resource text as a distinct source

A placed caption, note, alternative text or cell belongs to a field on an
edition-specific resource. The same field can appear more than once.
Its UTF-8 bytes and UTF-16 units start at the beginning of that field.
A chapter offset continues to identify the reference in Markdown. Never
write the text of a cell into that reference. Reuse the same typed field
address for editing, Word review and geometry. Cell indexes are zero
based. A missing row, a non-text cell, a generated label and a removed
resource are not writable targets.

Merge against the exported text in each field separately, using the
source checks, conflict detection and overlap rules of Markdown review.
Require an unambiguous resource ID. Resolve the host project before
consulting a review. All storage locations come from the project.
Produce one immutable document for a batch. Preserve original bytes
for comparing revisions and leave source serialization until save.

The declared home language writes to a field it already overrides,
otherwise to the shared declaration. A selected translation owns its
own corrections. If it inherits a table, copy the visible table before
changing its cells, so the shared book stays intact. A loose manuscript
can write only its existing resources.json. Preserve unrelated keys,
assets, other translations, table structure and cell presentation.
Writing a review is separate from previewing it or adopting a revision
in an editor. The CLI must never save a regenerated virtual project over
the original project.

## 051 · Address a painted field by placement and source

A field can wrap, rotate, flow to the next page, occupy a float or recur
as a repeated header. A resource ID and field identify its source.
A fragment and line identify an occurrence in one immutable snapshot.
Keep both, including the snapshot revision, in native caret results.
Use original UTF-8 bytes for writes and expose UTF-16 for clients.
Do not turn those offsets into positions inside a Markdown reference.
Keep the existing chapter selection and object hit APIs compatible.

Use the same cluster boundaries, writing axes, transforms and directional
edges for resource and chapter text. A generated prefix can contribute
width but owns no editable source range. Treat inline replacements as
atomic when several glyphs refer to one original range. Use the actual
field as the limit for offsets. Do not slice by a painted line's length.
Empty or non-text cells may support object selection without a text caret.
Alternative text that does not paint has no physical stops. Clipping a
selection to a requested placement must not select another occurrence.

Keep public resource geometry in the differential corpus before adding
new queries. Compare physical lines even when source APIs differ. Measure
owner or segment hit tests independently of caret construction. For new
operations without an older equivalent use independent boundary, geometry,
round trip, Unicode and edit tests. Publish remaining differences.

## 052 · Resolve the resource frame before breaking its text

A placement has three distinct geometries. The flow reserves a band in
its column or page. The unturned resource gets a width within that slot
and lays out its cells, image, caption and note at that measure. The
sheet receives the result with a translation or quarter turn. Preserve
the authored widths, use physical units at the document DPI and keep
alignment of the resource separate from alignment of text inside it.
Do not rotate glyphs one at a time or scale lines to fill a new frame.

Page coordinates in the native API refer to the displayed sheet. Use
the fragment transform for a turned frame. Its inverse is the only
transformation needed for resource hits. The 1.x interchange format
uses a flow frame that is itself rotated in a vertical book. Compose
both transforms for comparisons and consumers. A resource in vertical
text stands upright even when its local frame is counter-rotated
relative to that flow. An authored extra turn ignored by 1.x needs a
diagnostic. Keep the requested placement in the project for round trips.

Test real line widths, table and image bounds, post-transform baselines,
source offsets, caret hits, pagination, neighboring text and warnings.
Walking the display list or exporting the sheet must respect the same
geometry. Preserve the differences between a chapter hit, a field hit
and a hit on a floating object.

## 053 · Project native resource frames into Word at the drawing boundary

A facsimile is an export of a physical sheet. Use each fragment's
local measurements and final transform. Word positions a DrawingML
anchor by the top left of an unturned rectangle and rotates around
its center. Map the center once, keep the local extents and apply the
signed angle to the shape or picture. A quarter turn is distinct from
the East Asian text direction of the story inside a box. A turned
table needs a real editable Word table in a drawing, including its
cell shading and source bookmarks. Keep ordinary tables floating in
page coordinates where Word can express their placement.

Flowing designs have a different contract. Use resolved placement
to choose a column span and print width. Preserve logical story order
and the existing project digest, independent of the display rotation.
Keep original resource IDs and review targets across all three designs.
Test the XML, edit map, independent reader and final page renders
separately. A matched count or text string cannot certify where a
picture appears or whether the receiving editor can change a cell.

## 054 · Share script inference and apply regional defaults before placement

Edition matching, body direction, the binding edge and initial
line-breaking policies must agree about the document locale. Resolve
explicit script subtags before inferring a likely script. Keep the
regional exceptions and script data in the Rust distribution. Pin the
CLDR edition and its license with a reproducible extraction check.
The embedded table can omit the common Latin default. Do not query
the operating system, a host ICU installation or the browser at run
time. This subset answers script and layout questions only.

Keep the writing mode, direction of text, comic reading direction and
binding as separate decisions. An explicit spine edge wins. A language
or grid can select a default and must not erase a deliberate override.
Expose the resolved choices in the same native settings consumed by
the page solver and exporters. Preserve the authored settings in the
document. Public page construction, physical spread tests and Word
review digests check different aspects of the result.

## 055 · Distinguish a Markdown table from a project resource in Word

The input owns the editable address. A table written in the chapter
has a generated resource model for layout. Its presence does not put
that resource in the project catalog. Named Markdown tables also have
this distinction. Determine the origin from the parsed block and
document, not from a string prefix in the ID.

For flowing Word designs, keep the literal source paragraphs and use
the existing Markdown parser with table lowering disabled for that
bounded slice. Keep its emphasis, links, source offsets and separate
caption paragraphs. Avoid parsing the surrounding chapter again. For
facsimile output, give displayed cells and the caption their 1.x review
handles. Only real catalog entries become writable resource snapshots.
If a changed synthetic field lacks a writable snapshot, retain the
existing diagnostic. Inferring a replacement for Markdown syntax from
the painted text could destroy escapes or change the grid.

Keep the unchanged return path and test both readers separately from
structure and page rendering. A later structured Markdown table edit
API will need source ranges for individual cells, line breaks and
escapes, plus explicit conflict handling for repeated tables.

## 056 · Keep formula semantics separate from size and ink

The semantic MathML and Braille comparisons missed a 1,040/1,040
failure in page composition. The old Rust pages typeset the source
spelling. A page needs an indivisible object, a baseline, its ink
and a link back to its source. Use the existing native presentation
tree, preserving the original TeX and labels. Size it in font units
with explicit display, cramped and script styles before applying
the 1.x ex rounding, inline height cap and numbered display measure.
Scope numbering to the document. Never store labels in process state.

Use the same TeX outlines and font parameters as the installed 1.x
renderer. Pin the [3.2.2 font data](https://github.com/mathjax/MathJax-src/tree/3.2.2/ts/output/svg/fonts/tex)
and [metrics](https://github.com/mathjax/MathJax-src/tree/3.2.2/ts/output/common/fonts/tex)
from the MathJax Consortium under the [Apache 2.0 license](https://www.apache.org/licenses/LICENSE-2.0).
Preserve attribution, license and modification notes beside the data.
Generate compact immutable lookup tables in a maintainer-only step
and check their bytes into the crate. Building or using the library
must never require a JS converter, an installed font, a browser or
network access. Keep the low-level parsing and measurement crates
independent of these tables.

Share immutable placements between paragraph measurement, the VDT
and painters. Store glyph handles and transforms plus explicit rules.
Expand outlines on demand. Do not retain SVG or a second layout tree
in each line. Keep formula objects atomic for wrapping and hit testing.
Preserve editable source in review and semantic outputs. For unsupported
notation keep a diagnostic and readable fallback. A visually plausible
replacement without an equivalent source or geometry fails the gate.

Measure standalone and embedded geometry independently. Compare raw
path commands, dimensions, line boxes, page breaks and surrounding
text before assessing exports. Test repeated labels both in the same
document and in independent documents. Legacy process-wide error
state is a separate finding and cannot serve as a native cache key.

## 057 · Preserve Word's two equation editing contracts

An editable Word manuscript uses OMML and fingerprints structural
changes. A page facsimile instead positions a drawing over a no-proof
non-breaking space. Keep the two contracts separate. Use the same
native layout, transforms and colour as the page painter, including
fallback glyphs. Reuse Word's content-addressed picture catalogue and
the optional raster backend. Preserve original source offsets and atom
boundaries for inline holders. Standalone display drawings have no
editable Word text fragment in the facsimile contract. Track this
limitation and preserve the semantic writer for editing equations.

Measure the whole package, the review map and reopening independently.
Never report that the absence of an edit to a missing picture proves
that the drawing exists. Do not lose an expression because an optional
preview is unavailable. Test simple, repeated, tagged, adjacent,
styled, disabled and unsupported TeX, including text outside TeX fonts.

## 058 · Share the formula tree with editable Office Math

The facsimile and the manuscript need different representations.
Do not infer editable structures from SVG, or generate Office Math
by translating strings of markup. Work directly from the same
bounded presentation nodes and operator properties used for drawing.
Preserve operator arguments, delimiter groups, alignments, script
levels, spacing and typeforms. Keep the 1.x review fingerprint and
its rules for ignoring purely visual Word properties. A changed
operator is a semantic edit. A different font alone is not.

Expose standalone TeX-to-OMML conversion in the optional publication
module and compare its full output on the scientific corpus. A single
numbered display can use a separate number and a live Word bookmark
in a manuscript. Keep unrepresentable source visible with a diagnostic.
Never silently drop a second tag, replace a missing equation with a
blank run or use an unbounded recursive scan of operator arguments.

## 059 · Prove that an inline equation edit is local

**Accepted.** An inline object represents one text unit but may occupy
many source bytes. Never use equality of the placeholder, or even
equality of its advance, to infer unchanged content. Reparse both
delimiters in the isolated paragraph, measure the new formula through
the ordinary composer and publish a fresh line with its own equation,
source mapping and ink. Keep previous pages and their source positions
valid for readers of earlier revisions.

Restrict this path to enabled, independent inline expressions. A display,
a reference or a numbering change still needs the outline pass. Preserve
the full diagnostic path for invalid TeX and unknown commands. Test
vertical extents as well as line counts before reusing fragment slots.
Include both old and new ink in the damage and require the edited pages
and diagnostics to match cold composition. A speculative preview must
not advance the revision or change the reader's view.

Measure an actual edit inside `$…$` separately from a text edit and
include TeX and formula metrics in the host fingerprints. A rejected
preview is a failed eligibility test, never a fast successful preview.
Keep the pre-change samples separate so that selecting the full
publication path again fails the regular benchmark.

## 060 · Query formula semantics independently of page projection

**Accepted.** In protocol 1 a reader asking for runs could see the
replacement character, yet could neither name the formula nor position
its retained drawing. Table projection omitted source columns, cell
images, alignment and the rule pattern. Version 1 allows additive
properties and new operations. Do not change the glyph tuple or make
a larger payload mandatory for summaries or edits.

Project the equation's resolved TeX, labels, diagnostics, baseline
metrics and view-box transform on the run only when the caller
requests glyphs. Expose semantic MathML on a targeted request by
page, fragment, line and run, subject to the same revision guard.
Do not parse TeX in an adapter or eagerly copy all presentation trees.
Preserve the original source through block-relative glyph intervals.
When a cell spans multiple positions, keep its original column index
separate from its logical grid coordinates. Return the native rule
rectangles in paint order. Keep platform-specific drawing outside
the session interface.

## 061 · Keep PVDT v1 a lossless interchange boundary

**Accepted.** An application can use the typed Rust VDT without
producing any transfer format. Separately, a Rust consumer must be
able to read and write a complete 1.x document, including unknown
extension properties, without routing it through JSON. Reuse the
layout crate's frame, checksum and little-endian numeric kernels.
Keep the codec independent of engine state, JavaScript and serde.
Re-export it through the public VDT module. Never cast the session
summary or a page projection to a 1.x document.

Model undefined and null separately. Retain the bits of floats,
the order of own enumerable string keys, dense signed arrays and
typed byte slices. Borrow strings and byte fields from the caller.
Canonicalize property ordering and choose the existing compact tags
on write. A complete decode can materialize the value tree. For a
viewer, validate the entire frame once and index top-level pages
and blocks by offsets in the three streams. A single query should
materialize just that item. Bounds checks and aggregate budgets
must precede allocations based on input counts. Limit nesting even
on checksum-valid input. Treat the optional checksum only as a
transport integrity check.

Preserve the documented semantics of the public TS reader, including
own keys, U+FEFF in string data and independent byte arrays. Keep
the three pre-change failures in #2470 as evidence and fix the reader.
Do not change the writer or version to make the fixtures agree.
Require cross-reading and byte-for-byte reconstruction of independent
host frames. A binary round trip does not demonstrate equivalent
layout. Prove layout separately with full pagination, glyph and
semantic comparisons.

## 062 · Retain a validated archive outside the active editing revision

**Accepted.** An application can show a saved PVDT while the source
changes. A page request should cross the binding once with two numbers.
Keep at most one independently replaceable archive per session and
let the caller release it without closing the editing session.
Opening returns a session-local, monotonically increasing token.
Reject requests referring to an older token, including close. A failed
replacement must preserve the previous archive, pending project
files, fonts, exports and composition revision. Closing the session
releases both objects.

The in-process Rust caller can use a borrowed frame or move an owned
byte buffer into an archive. Store offsets in the owned directory to
avoid self-references and pointers into movable host buffers. Both
views share the same validation, decoder, budgets and index. In the
session ABI the staged input is writable by the host and will be reused.
Copy it once when opening. Send individual values in the existing PVDT
v1 encoding to preserve undefined, byte data, nonfinite floats and
ordered keys. A page value still has indexes into its original archive.
A value frame alone is not a full document. Rebuild a requested full
document through the codec, including its checksum.

Use optional capability discovery for this additive ABI 1 extension.
Keep small header statistics as JSON. Never route archive data through
a JSON or base64 model. Benchmark raw admission separately from a
successful open, random access and a full reconstruction.

## 063 · Keep authoring data separate from IDML conversion policies

**Accepted.** #2471 extends #2448. Follow the [IDML package
organization](https://community.adobe.com/havfw69955/attachments/havfw69955/indesign/632652/1/idml-specification.pdf#page=20),
the current package reader and the eight checked-in InDesign exports.
Preserve separate units for a single IDML ZIP, a collected job with
several documents and external assets, the parsed authoring model,
computed styles, geometry and reading order, conversion to editable
source, and publishing a new package. Loading one part must not imply
a filesystem or network request. Accept bytes in memory and make
external links and fonts caller-supplied. Keep file access, application
automation and native InDesign comparisons outside the library.

Use the existing ZIP index, bounded decompressor, checksums and writer.
Preserve the design map's part order, resource identifiers and insertion
order of lookup tables. Store document coordinates in points and keep
original transforms. Keep direct properties and their XML content
separate from computed values so based-on and nested styles can be
edited or inspected again. An XML part must retain the prolog, ACE
instructions, significant whitespace and literal unknown references
without resolving external entities. Bound depth, elements, expanded
bytes and referenced parts independently. Never follow a parent,
absolute, drive or NUL-containing reference. Recoverable missing parts
produce named warnings. Fatal input, caller limits and cancellation
remain separate errors.

Keep the implementation with the publication code. Reuse its quick-xml
reader where event-level recovery is needed. Use the already locked
indexmap and serde crates for ordered typed records and explicit exchange
projections. Enable those only with publication. Query the native model
directly. Keep serialization and hashing outside measured parsing and
outside the layout pipeline. Round trips in either direction must test
story content, style inheritance, placement, reading order, authoring
features and import findings as well as file integrity. A successful
parse does not certify a lossless conversion.

## 064 · Separate page projection from the IDML package writer

Write editable IDML from the physical layout. Treat the decision to
keep line breaks, the grouping into threads or frames, page pairing,
and the inclusion of sidecar files as export policy. Preserve the
original layout and never ask an external compositor to paginate it
again. Collect style choices separately from emitting ranges. Assign
object keys in document order and use the same XML and ZIP writer for
all entry points. Keep the IDML reader independent. The producer must
not call the reader to construct its output.

The adapter from a native snapshot can borrow page data and resources
in process. For differential tests a second adapter can replay the
display items of the frozen 1.x PVDT inputs. The latter isolates writer
differences from upstream changes in pagination, shaping or display
list construction. It cannot certify native layout parity. Keep trace
JSON, timers and reference decoding outside the production path.

Use the existing checked ZIP32 container with the IDML media type
first and stored, a fixed timestamp and deterministic member order.
Compare every expanded member and the independent interpretation of
the result. Measure whole archives too, but do not require a particular
DEFLATE implementation. Preserve the original controls and report any
packing, member, markup, resource or warning differences separately.

## 065 · Keep DEFLATE work space local to one archive

**Accepted.** #2472. The first 5,000-page IDML producer requests
3,379,965,582 bytes in one export. The compressor alone asks the
allocator for 2,954,231,808 bytes of fixed-size hash, chain and token
storage. Retain at most one set of these buffers per ZIP writer.
Initialize lazily on the first compressed, non-empty member. Reuse
capacity while resetting the active dictionary for each new stream.

The hash heads are the only roots of the back-reference chains.
Every reachable link has been written by the current member before
the encoder consults it. Positions are relative to the current input
and the 32 KiB dictionary still wraps at precisely the old boundary.
Clear the heads, clear the token length and reuse the links. Leave
the Huffman and bit-stream decisions untouched. No changes to serial
order, dictionary scope, level selection, time stamps or CRCs.

Forks share the same logical prefix but start with empty work space.
A failed push may have used private scratch space. It cannot change
the encoded archive, the budget remaining or the next stream. Do
not retain any caller-owned data or grow the work space with the
number of entries. Single-stream compression keeps its public API.
Check bytes against a fresh encoder per entry and the independent
pre-change IDML archive digests before counting performance gains.

## 066 · Separate InDesign folder discovery from document opening

**Accepted.** #2471. A printer's transfer ZIP can contain several
versions of a job, native INDD files, fonts, links and unrelated files.
Offer a borrowed, fallible index over the same bounded ZIP reader as a
single IDML. The empty document key selects a bare IDML. Never guess a
document when there are several. Account for all entries before hiding
Finder metadata, reject ambiguous canonical paths, verify selected
members on demand and share small inflated members within the archive.
Resolve links only against that index. Compare decoded, NFC-normalized
basenames, matching trailing folders, document home and depth. Break
remaining ties by folded path and original bytes to avoid machine
locale and ZIP insertion order affecting the result. Test such ties
explicitly where a locale-dependent 1.x order can differ.

A filename or discovered font is neither registration nor permission
to redistribute. Separate inspection from selection, actual parsing
and embedding. Expand one requested collection member at a time,
checking table bounds and the output budget before allocating, including
the case of many records pointing to the same data. Share sfnt assembly
with Word, retaining the original OS/2 and name data for extraction.
Drop obsolete digital signature tables during assembly. Preserve the
indices of broken collection faces. No OS font lookup or new runtime.

## 067 · Preserve verification on the materialized ZIP path

**Accepted.** #2473. A stand-alone archive CRC costs about 31% of
the full member read time for a large collection in #2471. Test
portable, table-based grouping of successive bytes. Compare against
the original one-byte recurrence for each alignment, tail and split.
Measure the additional read-only data in the shipped WASM separately.
Retain the public CRC results, on-disk bytes, cancellation and all
member checks. No target-specific dependency or unsafe path.

The XML reader consumes a sliding history window. Callers retaining
all member bytes can instead keep the same decoder, history and CRC
state in their eventual output buffer. Check the directory budgets
first, cap initial reservations and avoid a second materialized member.
A partial result cannot be published, including on cancellation.

## 068 · Adopt structured manuscript inputs without an encode/decode loop

**Accepted.** #2443, #2471. The Word importer builds a manifest value
and native chapters, encodes the manifest and all source files and opens
the result through the file provider. An IDML importer also produces
a structured manuscript. Add an explicit constructor to `OpenOptions`
that takes a manifest value, the selected native chapters and a map of
additional files. Share the edition, migration, resource, font and style
resolution logic with file-backed opening.

Only the source of the selected chapter objects changes. Check their
paths, order and titles against the selected edition. Reject ambiguous
paths, stale editions, collisions with generated files and oversized
inputs. Retain the supplied sources, including their shared revisions.
A generated document can enumerate and save its preset and chapters.
The normal file accessor returns its original attachments. Defer emission
of the generated preset and Markdown until an explicit save. Apply
uncompressed input budgets to the files and chapters. Check exact
manifest size on emission rather than encoding it just to discard it.
Preserve existing provider behavior, including the original preset
bytes for existing documents. Benchmark identical bytes in all saved
editions before routing a production importer through the new API.

## 069 · Treat editable IDML conversion as an independent operation

**Accepted.** #2471, #2443. Reading an Adobe document, planning an
editable Postext book, creating the project and paginating the resulting
edition have separate correctness gates. Start from the immutable
authoring model. Choose included stories and an explicit or inferred
layout using the existing reading order, frame geometry and effective
styles. Join continued and kept threads in a conversion-local view.
Never mutate a caller's IDML or reparse serialized JSON to perform layout.

Keep typed options, chapters, losses, style mappings, counts, links and
font usage. Use the existing extensible Postext configuration and resource
values at the project boundary. Read links and fonts from caller-provided
data or an explicitly selected delivery. Batch diagnostics by stable
finding ID and preserve the original 1.x message, counts, examples and
severity order for adapters. Preserve editable constructs wherever the
format allows it. A supported import may legitimately have a lossy verdict.

Share project adoption with Word through decision 068. Share the Markdown
writer and chapter file naming where rules coincide. A caller can inspect
losses before saving, compose a project immediately or request the ZIP.
Validate every import field against both independent reader controls.
Compare the saved preset, warnings, every path and payload separately,
including changes between imported resource objects and the bundle
planner's final paths. A correct saved manifest alone cannot establish
the fidelity of a newly composed page.

## 070 · One import policy for delivery archives and supplied files

**Accepted.** #2471, #2449, #2450. Preserve the command's fallback
order in the native library so callers can use it without a filesystem.
The reader always prefers embedded payloads. Given a link to look up,
consult an explicit caller catalogue, then the selected document's
package, then a second optional catalogue. Report which links came from
the package in order of first use. Never infer a local path from a URI.
Keep selection of the member explicit when a delivery contains several
documents. A folder, an archive and a browser upload have different
I/O capabilities but can share the same conversion and report.

Let the host provide an ordered collection of replacement fonts.
Inspect family names, legacy names and collection faces in Rust and
apply the same filtering as the original command before adding packaged
fonts. Respect user-supplied bytes and filenames even for matching faces
available in the archive. Keep the existing bare-document API for
callers that already know the desired inventory.

For local commands confine implicit picture lookup to the input's
directory and its Links child. Accept only simple image filenames and
regular files. Reject links and special files in resource directories.
Reading from stdin supplies no implicit directory. The explicit
`--links` catalogue has priority. The session interface accepts only
data supplied by the caller. Keep command formatting, directory scans,
status codes and output policy outside the library.

## 071 · Open authoring packages directly in a live session

**Accepted.** #2450, #2471. The existing session entry accepts
Markdown, a virtual project or a ZIP bundle. Feeding IDML through
the TypeScript reader and writer requires a second archive and can
move embedded fonts across the boundary twice. Add an explicit
`kind` to `open` and keep ZIP autodetection unchanged. Return the
normal document summary and a separate conversion report. Request
the bundle only when an application wants to save it. A failed
selection or conversion leaves staged companions available for a
retry and creates no editing session.

An independent catalogue query can list members without importing
stories. Accept linked pictures and fonts through the existing raw
file operation. Host paths, callback execution, directory search
and automatic network requests stay outside the protocol. Share the
engine's member, picture and font policy. Keep the 1.x API unchanged
as a control during the rollout.

Make the reader optional on binary adapters with `idml-import`
in the session crate and `session-idml` in the Node add-on. Expose
support through `capabilities`. Keep a default build available without
the additional code. Compare the same corpus with and without the
transfer archive. Publish module size alongside time and host bytes,
including regressions.

## 072 · Separate the page design from each placed instance

**Accepted.** #2474 under #2444 and #2445. Keep the approved
[composed page design](../../packages/postext/src/composed/DESIGN.md)
as the authoring contract. A book can reuse one template hundreds of
times. Preserve the active configuration and its JSON pointers, resolve
inheritance and references once per side, and borrow the resulting
settings. Fixed frame placement must also work before text shaping, for
a designer that supplies natural sizes. Compute coordinates in the same
page units as ordinary paragraphs. No canvas or host resolver participates.

Use Rust records to distinguish the resolved design, a fence and its
slot bindings, and the final VDT frame. The first can be shared across
pages. The second keeps original source positions and block identities.
The third owns page-specific size, transform, continuation and paint
order. Keep the existing arbitrary design properties as settings and
resolve the geometry that uses them without encoding those settings as
text. Make the 1.x projection an explicit diagnostic operation. Preserve
physical paint order and logical reading order independently. Do not
copy text into generated chapters to compose a box.

A cyclic parent chain is unusable, and a missing parent ends a chain.
Reject or diagnose malformed inputs without unbounded recursion.
Width, natural height, fitting and group movement may depend on content.
Cache the base design independently of those results. An edit affecting
flow eligibility or a continuation must invalidate its dependencies
before the ordinary paragraph fast path can run. A complete new layout
is the control for this optimization.

Retain the original TypeScript renderer and composer until differential
tests cover the complete route. Resolution alone says nothing about
paginated content, reading order, clipping, export or assistive output.

## 073 · Admit composed sheets into the book paginator

**Accepted.** #2474. After story assignment, measure original blocks
through the existing paragraph, inline, resource and callout paths. Keep
one authoritative line object through pagination, geometry, paint and
export. A page may be empty yet consume real space and a folio. A
spread consumes two facing physical sheets. An ordinary page before
or after it must respect that reservation, including when a later
reference pass changes the first page of the spread. Route loose
content back into ordinary flow. Preserve unresolved designs as
flowing source with a diagnostic.

Represent a placed frame in the public VDT by its identity, design
origin, source block, physical rectangle, affine transform, column
range and references to its fragments. Address text with existing
chapter and block indices, including for pieces that continue onto
another sheet. Resolve absolute source intervals through the snapshot
that owns the revision. Keep physical paint order distinct from the
order in which a reader traverses stories. Hit testing inverts the
same transforms that paint uses. Use exact page geometry from the
VDT for damage, selection and exports.

Treat the selected side, story membership, dependent anchors, growth,
overflow and subsequent pagination as layout inputs. The local edit
shortcut must prove that those inputs still hold or return to ordinary
dependency checking. Geometry-only changes still damage a page.
Compare edits with fresh composition, including the end of the book.

The initial source controls exercise page ownership before this step.
Further comparisons must count materialized frames and lines even
when a document happens to have the expected number of pages, and
identify every unsupported placement. A fast flowing layout of fixed
pages is an incorrect result and cannot establish a speedup.

## 074 · Reuse the layout of an isolated sheet without reinterpreting a book

The first placement benchmark in 9d170474c retained nineteen page
objects but reapplied the chapter parser and the frame planner for a
one-paragraph change. In the 100 and 1,000 page textbook series, the
number of blocks parsed grew from 2,300 to 23,000 for the same edit.

Keep a private, immutable layout plan keyed by the original page
opener for bounded sheets. Reuse placed labels, styles, frame
membership, paragraph identities and intrinsic object dimensions.
Look up reusable text through the current persistent revision. A
second edit to a different paragraph must never restore the text
recorded in the first version of the plan. Avoid retaining any
reference from that plan to a snapshot or a previous document.

A self-contained replacement with unchanged line metrics may keep
the placement. An internal change of height may run the normal
frame solver on the single sheet. Accept the new page only when
its axes, style, text measures, fragment ownership, source order,
continuation topology, page count and diagnostics remain valid.
Otherwise let the publication driver determine the affected pages.
Keep the existing cancellation and publication boundary in both paths.
Report the extra retained memory as well as work avoided. Recheck
both directions of each edit against a fresh build at each book size.

## 075 · Resolve diagnostic positions against the queried revision

The first isolated-sheet run reduced paragraph work to one block,
yet growing that block in the 5,000 page sample still allocated
2,161,000 bytes in 15,491 requests at the median. Repeated image identifiers
produced duplicate-anchor findings at absolute source positions. Editing a few bytes copied
unrelated diagnostic strings and advanced every later offset.

Index affected source intervals and page membership once on a full
layout. Preserve diagnostic order and keep one anchor relative to the
block sequence per original finding. A local change cannot intersect
a protected interval. The prefix of that anchor in the current revision
therefore supplies the entire displacement, independently for UTF-8
and UTF-16. Changing an intersecting block still requires a normal pass.

Keep the borrowed slice API. Materialize its shifted copy once per
revision on demand. Support looking up one finding without collecting
the others. Measure both the edit and the cost of requesting all findings.
Retain neither a parent chain of revisions nor an edit history.

## 076 · Publish independent physical pages while measuring the chapter

On the 5,000-sheet book in 9a6b905aa the first callback consumed
2,328.541 out of 2,383.710 ms. All page plans and stories entered a
chapter-sized batch before the application could show one page.

Keep a single publication outline and parse each chapter once. Read
the page source at its opener and finish each independent design before
starting its successor. Preserve warnings in their original order.
A forward jump reserves a frame on the first later page bearing the
target ID. Record pending requests in encounter order and consume each
request once. The bulk slot checker must use the same rules.

Stream the contiguous prefix of physically determined sheets through
the ordinary page callback with an unknown total. Use the same page
construction, numbering, running head and decoration logic for early
and deferred delivery. Stop before a dependency on later content or an
unknown total. Keep the final page index and send each page at most once
per pass. The callback remains provisional, cancellation leaves the
previous revision intact and a later reference pass can replace pages.
Measure first, tenth, middle, last and commit time. A separately built
fragment preview cannot count as delivery of the composed book.

## 077 · Keep a composed page's footnote band outside its named frames

The first 17-case comparison of generated sheets and converted books
matched all note and page fields on one chapter-end case. A note in
a named frame had been measured at the frame's width and treated as
unattached when the paginator received the sheet as a control item.
The 1.x placement creates one receiving column at the page measure.
Notes use that column even when the marker is in a narrow named frame.

Use actual placed line spans to find the physical sheet carrying the
first note call. Share the existing reservation solver and separator
logic between ordinary text and composed pages. Preserve the frame's
explicit rectangle and reading and paint orders. Store the sheet-level
note column after the named columns and the definitions after the frame
fragments, with normal logical block IDs, location indexes and source
coordinates. In the 1.x comparison the sheet's note column is column
zero. Native VDT clients use the actual index on the note area.

A note-dependent sheet must wait for reservation before delivery.
Keep chapter-end placement separate, retain the first citation rule
and never discard text that does not fit. Recheck multi-pass numbering,
selection, painting, source lookup, and the original ordinary note
suite. Compare changes to the first full layout with the 1.x outputs
without regenerating any expected result from the candidate engine.

## 078 · Move the unread story to an authored page

The old book controller hands the remainder of a story from call to
call, sometimes across chapter files. A Rust book pass has all the
chapter revisions and their lines in one address space. Keep the
original block addresses and transfer a cursor and ownership of the
measured items. A continuation must never become another authored
paragraph, reset a footnote number or copy Markdown into the receiver.
Keep the previous revision and the natural paragraph cache immutable.

- Resolve explicit `page:` and attribute targets only at the end of a
  frame chain. Make the destination index lazy. Independent sheets
  must not pre-parse the rest of the publication. Choose the first
  declaration in the chapter before consulting later chapters. Only
  move forward. An absent or earlier destination yields the existing
  warning and immediate continuation, without dropping text.
- An offered page is immutable during its pass. Resolve actual frame
  IDs for both ends before exposing a link. Reserve receivers in
  encounter order only for stories that have overflowed. Protect every
  frame in a destination chain with its own content. Prefer an explicit
  frame name, then the original chain head, the sender and declaration
  order. If the authored sheet is full, keep its content and place the
  remainder after the sheet. Use ordinary page limits and cancellation.
- A receiving frame can have another width. Keep the consumed lines,
  remeasure the unconsumed text when necessary and retain the original
  UTF-16, UTF-8 and paragraph addresses. Preserve the mark, physical
  folio and source chapter on each side. The ordinary sheet fit, VDT,
  display list and note solver stay in charge of the result.
- A connected sheet cannot use isolated-sheet replay. Compare linked
  updates with a clean build and check cancellation before broadening
  reuse. Keep the original synthetic and imported controls pinned,
  including the missing, occupied and ambiguous destination cases.

## 079 · Address physical continuations without scanning a book

Frame names are local to a template and generated IDs are local to a
chapter. An ID alone can identify the wrong endpoint in a multichapter
book. A single block can also appear on several pages, and an empty
sender can have no fragment at all. The block location index cannot
replace a physical frame index.

Keep one immutable index of linked frame IDs per chapter of the final
revision. Use the existing page traversal that indexes placed fragments.
Do not allocate entries for unlinked frames or an empty map for every
ordinary chapter. Store the physical page and the frame ordinal, sharing
the frame's ID. Use the chapter of the receiving sheet even when the
text belongs to an earlier chapter. Resolve both directions against
the queried snapshot. A local edit that preserves frame identities and
page indices can share the entire map. Rebuild it on publication layout.
Never keep a snapshot alive via its own index.

Measure a forward jump across the whole book separately from a story
with one receiver per sheet. Verify all IDs in both directions. Report
the old public fallback of a linear search by opaque ID independently
from any adjacent-page shortcut, including the cost of the new index
in full composition. A call to retrieve an existing endpoint should
require no allocation, source scan, or interchange encoding.

## 080 · Resolve a figure's wording in the source chapter

A figure fence describes a use of an existing asset. The manifest owns
its file, type, dimensions, anchors and default text. A fence can replace
individual fields for one chapter, including the empty string. Resolve
these fields in logical source order before placing or numbering a
resource. Keep the first set of words as one unit. A later fence that
supplies a new field cannot fill a gap in that set. Report conflicting
values at the earliest discarded word, keeping the authored words and
their UTF-16 ranges for inspection. Use the same overlay when an earlier
reference establishes the resource's title or citation order. Preserve
per-use Markdown images, generated tables and diagrams separately.

Share the selected words with the parsed chapter. Keep binary data out
of this step. Do not write resolved values into the catalog or the
original Markdown. Re-evaluate the override on structural edits and
retain it on edits that reuse the chapter's unchanged figure bindings.

The 1.x frame line array has one object placeholder. Its origin is the
flow origin, its width comes from the object and its height includes
the legends. Keep these exchange bounds distinct from native artwork,
cell and text geometry. Verify those independently using the pinned
object trace before counting a matching frame as evidence.

## 081 · Resolve page templates in flow coordinates

A template's x axis follows the page's inline progression. In a vertical
book its width can exceed the physical width of a page. An automatic
height measures progress across the lines. A mirrored horizontal page
also has a different origin from its physical sheet. Treating every
template rectangle as physical gives vertical auto-height frames a
one-pixel measure on the first pass. Their content can then consume
many lines or collapse their siblings to zero.

Compute design areas, anchors, stacks and the spread cut in the page
flow. Convert their resolved rectangles to the native physical frame
before measuring a paragraph or constructing a display list. A frame's
explicit writing mode controls its own text and padding. A vertical
picture stays upright and takes its physical width from the available
depth of the frame. Use the same invertible transform to project native
geometry into the 1.x exchange frame. Keep the two page origins distinct
when a spread is split. Mirror physical margins according to binding
before converting the content area to page flow.

Keep the placement of glyphs, resource ink, hit points, cropping,
markup positions and page damage in one physical space in the native
VDT. Check physical image and field bounds separately from the flow
line arrays. A matching placeholder on its own cannot establish which
way a picture or a line is turned.

## 082 · Measure synthetic capitals without replacing manuscript text

Status — accepted for native paragraph composition (#2444, #2474).

Preserve the 1.x contract of `measure/rich/tokens.ts` and
`pipeline/blocks/buildBlockKind.ts`. Keep original words for
hyphenation, selection and editing. Paint one-unit capitals at 70%
of the current face size for small caps. Retain the full size of
existing capitals, punctuation and units whose uppercase expansion
needs more space. The paragraph uppercase transform separately
applies the existing Greek accent policy. This is a deterministic
synthesis rule even when the font contains an OpenType `smcp` feature.

Use the same measurement and shaping machinery for both cases and
both sizes. Additional native font slots carry the same emphasis
and script bits as the ordinary slots. Existing binding callers keep
their existing slot limits and inputs. A UTF-16 position never changes
because a capital occupies a different number of UTF-8 bytes.

## 083 · Reuse an atomic inline box for measured color samples

A valid inline swatch contributes one replacement unit, the full
directive's source interval and a square plus a trailing gap in the
line's writing direction. Keep attributes available to native readers.
Resolve against the paragraph font size, document DPI and named colors
before line breaking. A missing palette entry still has geometry and an
outline. A missing or empty color attribute leaves literal source text.

Use the existing label box and vector paint path for the shape.
Distinguish a sample from a text field explicitly. A box can carry
ink with no glyphs. It must not add caret stops inside the directive
or expose a font's missing-glyph outline. Picture icons and alternative
text need their own resource and semantic handling.

## 084 · Preserve closed scopes across frame boundaries

Keep a completed inset's terminating block with the measured item.
At a cut, include the closing fence on the final slice and start
the following frame after that fence. The first child of the inset
cannot also be the start of the next story segment. Preserve each
child's original source interval for line and caret queries.

Resolve box spacing against the surrounding settings and the box
font size. A paragraph container's internal spacing belongs between
its children. At its closing edge respect the container spacing
policy, including the minimum set by the current body when margins
collapse. Keep this policy in native layout, shared by insets,
authored sheets and running matter.

## 085 · One logical frame for two clipped views

A crossing template frame has one owner. Choose the side containing
the center of the turned bounds, with ties on the first side in
flow coordinates. Reserve the gutter before measuring ordinary
frames. Handle page binding independently of the writing axes.
Map the facing view by one trim width, preserving page bleed.

An opposite-side frame keeps the template ID, geometry and source.
It refers back to the owner's immutable fragments. It has no new
logical blocks, caret stops, resource numbers, PDF form fields or
reading-order text. Stream its visible content as decoration through
a translation and the page clip. Expose a way to resolve the owner
and transform for consumers that need to map input across the spine.
Keep frame ordering for the 1.x exchange trace separate from iteration
over logical fragments. Include rotated and empty frames in tests.

## 086 · Bound the galley of a continued story

A multicolumn frame used to build every line and every legal cut of
the remaining story at each page. The measured allocation volume in
[#2475](https://github.com/drnachio/postext/issues/2475) grows much
faster than the number of input lines. Avoid a fixed line cap. It
could put a false break into a tall column or a mixed-size story.

Find a lower bound on line depth once for a monotone story. When
filling a limited frame, keep enough advances to exceed the room in
all its columns even if every gap at a break vanishes. Keep additional
lines for the child minimum at the last possible cut. Only take this
path when the unseen suffix cannot be reached. Use the existing legal
cuts and rebalance the actual prefix in its own coordinates.

A forced fit and the final sheet must still see all remaining content.
Negative pulls, nonpositive row heights and nested layouts without a
proven bound keep the complete algorithm. A page break still checks
cancellation. Require an unchanged full projection and fresh-build
equivalence before accepting performance results.

## 087 · Resolve a group's own area before measuring its children

A stack or row with an explicit placement or grid cell establishes
an area for its unpositioned members. A member with a grid cell or
an explicit placement keeps the page's area. A reference to the
group itself uses its own box. Later references to a group without
a box use the union of the final member rectangles.

Keep a group without a declared box elastic. Its starting position
comes from the first unpinned member and it has a page limit. Empty
space on the page does not count as distributable space in the group.
Apply any gutter constraint before using a member's width to shape
text or referring to the member from another frame. Preserve the
authored frame order and configuration pointers throughout.

## 088 · Account for a short stack even when a member has no text

Keep the member's declared floor, its natural content requirement
and the actual resolved height separate. For a fixed member without
a positive minimum the protected height is its own box. Reserve
pinned bands, debit members by priority and weight, then work back
from the foot. A remaining shortage can clip a reserved box. Report
the larger of missing box height and excess content, including for
unfilled slots. Retain the host's half-pixel tolerance at this step.

A fitting decision can change the whole stack. Try the steps in
template order. Growth, redistribution, scale changes and an
accepted continuation affect subsequent decisions. Do not iterate
over earlier siblings to make a previously accepted size fit again.
Retain the original metadata for source lookup. Keep derived sizing
state local to a single placement attempt. A cached paragraph edit
must fall back to the full solver if a new shortage can affect a
sibling. Verify source, frame links, sizes, overflow, line breaks
and baselines together. A local fit does not prove that the next
page received the right story.

## 089 · Continue a stack with a page-specific set of members

The area a frame occupies on the opening sheet cannot stand in for
the areas available on all later sheets. Keep the resolved template,
frame indices and source story immutable. Represent a continuation
by a cursor into the measured story, an active receiver, links and
the slots that travel with it. Resolve its area again in page flow.
On a reused template omit inactive members from the group and keep
their template addresses on the page. A different overflow template
has its own membership and receiver selection.

A stack member continuing off the page yields before its siblings.
When a story travels with empty answer space, test the cut with the
empty members removed. Keep them on the current page if removing
them would absorb the entire story, then test again. Stop at a pinned
or occupied sibling. If the current sheet cannot take one legal piece,
send the whole story once. A repeated failure must terminate with
an explicit finding. Neither alignment nor a continuation mark may
discard source text. Preserve one text owner for each painted line.

Keep the bounded multicolumn algorithm for independent frames.
Prefer reusing measured immutable text and page-local placements to
cloning a chapter or replaying an entire book. Each new sheet is a
cancellation boundary. Check the original source after cancellation
and all fragments and links after retry.

## 090 · Reuse the unread height only when subtraction is exact

A stack can need both the natural height of the text still to come
and a legal cut into that text. Solve these separately. Reuse the
positive line floor from a proven monotone story to bound a trial
cut. Preserve enough lines past its legal foot to apply the child
minimum. Keep the existing guard for the right and left portions,
list boundaries, headings and objects.

For a positive text stack with exact binary subpixel depths and
nonnegative margins, debit only the emitted pieces and the collapsed
space that would have followed a completed paragraph. An interior
paragraph cut has no such space. The proof must cover the entire
sum before taking the first cut. Exclude padding and marks from
the sum and add their current values to the receiver. Recalculate
if a pull, an unproved dimension, a control or a change of measure
invalidates these assumptions. Do not quantize a document to admit
it to an optimization. Compare the full native placement against
the unmodified baseline, including the final reserved answer space.

## 091 · Carry a source cursor across template boundaries

The activity books in #2477 send an unfinished activity into a
second design with its own notes slot. Preserve one ordered set of
measured stories per source fence. A sender passes a story index,
a cursor, the width used to measure the suffix, an optional mark and
an address. A physical page resolves its own template, parity, size,
frames and fit trials. Shaping a different measure can replace the
unread lines only. Previously built pages own their placed lines.
Discard all tentative results on cancellation.

Keep the distinctions in #859, #912 and #919. Process one generation
at a time in declaration order. Group requests for the same design
and collapse policy, queue conflicts for another sheet and prefer a
chain head, then flow, then sender name, then an unused slot. A
receiver inherits the rule that sent the text unless its own chain
tail supplies one. A collapsed repeat can carry attached empty slots.
An explicit template retains its own slots, even when it has the
same name as the opener. Never advance an already added page that
cannot take a legal piece of the story. Expose its overflow.

The frame name and configuration path address the destination. The
interchange ID of a receiving frame uses the original sending slot
and the generation. The 1.x fixture `prefer-flow` even has the same
ID on an empty bystander and the receiving frame. Preserve the wire
projection. Native code must distinguish them by page and frame
index or by the name on the page. Links and selections need a test
of the receiving content, independent of the string comparison.

## 092 · Preserve a word's native advance when the fast cache declines it

The original word cache verifies a subset of BMP runs for its
1.x callers. It declines an isolated supplementary character. In
a native paragraph this can move every word onto a simpler line
builder, including a paragraph continuing into a different measure.

Keep the existing host contract and the fast common case. Supply
the paragraph breaker with an optional ordered slice of native
advances. Each advance covers a complete token in UTF-16, with its
extended grapheme count. Obtain it from the same registered faces,
features, fallback and shaper used for glyph placement. Keep the
original text and spans. Validate boundaries at tokenization. A break
opportunity inside the token, an incompatible direction boundary or
an unrepresentable measurement leaves the general path available.
A width change may move the remaining words. It must preserve every
line already placed and its tracking. Keep the comparison of source
and geometry separate from the presence of a glyph in a test face.

## 093 · Keep the plain wrap separator out of the caret range

The 1.x plain greedy layout includes the collapsed word separator
in its line string at a soft wrap. Its runs, source end, shaped
advance and width exclude the separator. Formatted text, including
an explicit word-spacing adjustment, can take a different path.
Preserve the visible string and offsets in the native VDT. Provide
a separate text accessor for the wire convention next to the
exchange baseline, bounds and frame range queries. The exchange
probe must call this accessor. Never normalize or trim the reference.

Character spaces e.g. U+2003 and U+2009 can have actual advance
at a line boundary. They require a fit and source decision in the
breaker, independent of the collapsed ASCII separator.

## 094 · Preserve source positions after adjacent discretionary separators

A soft break can consume both an unprinted opportunity and a following
word space. In 1.149.1 the range walker advanced past just the first.
Every subsequent line could then lose a unit. The last line of the
`discretionary` control ended at 261 instead of 265.

Use the authored interval in Rust. Correct the existing 1.x range
walker at this boundary while that adapter is still supported. Leave
a retained opening space to the next line, including a nonbreaking
or character space. The existing typed editing and reference label
rules still take precedence. No new layout or font policy belongs in
the adapter.

Keep the historical host trace. The additional differential must
verify the four corrected source ranges against the manuscript and
the enclosing paragraph end, then recover the exact historical digest
by reversing just those field changes in memory. Geometry, line text,
page assignments, diagnostics and the other 30 records stay pinned.

## 095 · Keep list settings within their measurement scope

A frame without a selected style preserves the independent numbered
and bulleted lists in the document. An authored box style, even one
that omits `lists`, creates a shared inset, marker gap and item
spacing for both kinds. Its defaults come from the unordered list.
Keep the document's own list margins and hanging behavior per kind
unless the box supplies a margin. An explicit color can affect
numbers even when it equals the document's bullet color. Preserve
distinct per-level bullets and colors when the box merely repeats
their general value. A nested callout has its own measurement scope.

Compute the first marker offset from the requested indent. An
explicit level indent is absolute. Deeper derived positions add
the preceding level's marker column and gap once, in the same kind
of list. A nested bullet below a numbered item still uses the bullet
cascade. Keep counters, widths and style state local. Retain the
position and face of a label already measured. A continued fragment
of one item has no second label. Re-evaluate the distance between
remaining items when the receiving box supplies different spacing.
Measure the body and label as independent queries, including the
latter's center, size, color, depth and text in exchange axes.

## 096 · Draw standard task markers in physical page coordinates

A drawn task square is a marker with a checked state, an accessible
character, an outline and a known advance. Follow #765 and reserve
0.6 em of the resolved marker size. Inset the outline by half its
stroke and use the registered weight for the stroke ratio, with a
minimum of 0.05 of the side. The tick remains upright on a mirrored
or vertical page. Reuse the native path stream and the existing
line owner so region selection, transforms and accessible labels
use the same source. Avoid looking up U+2610 or U+2611 in a system
font. A custom character for either individual state and an explicit
`taskBox: "character"` continue to use normal shaping and fallback.
Keep each box out of the body's glyphs and editing stops. Validate
the square, tick, label and body start independently.

## 097 · Resolve list measurements on the receiving page

The controls in #2478 refine ADR 095. A change to a style's marker
gap affects the body's starting position even when the marker stays
put. Changing the indent, face or body can change the label itself.
A reusable list measurement therefore depends on the selected
style as well as the measure. Preserve the document's number column
and the counter on each item. Remeasure the unread rows where the
box changes. A mid-item cut retains the already placed prefix,
suppressing a second label. Unchanged styles at the same width
must keep the fast path, including any known unread height.

A frame label or title supplied by a source fence belongs to its
opening occurrence. A frame on an overflow template may happen to
have the same name. Avoid both the decoration and its space on a
continuation. Preserve the receiving style's own background, rule
and padding. Measure and paint the same content in the receiving
frame.

## 098 · Keep the task character and its drawing in one native line

Represent the drawn state and weight alongside the accessible
character. Store no glyph or body caret for a task square. Derive
its bounds from the placed marker line, in the same space as the
other fragment contents. The display list can then emit a rectangle
and one short polyline in a common coordinate system for all page
directions. Put the normalized coordinates on the line group. Add
a round stroke brush to the unreleased native API so caps and joins
are explicit for every backend. Existing plain strokes retain their
semantics. An application matching brushes exhaustively must add the
round case when updating this development checkout.

The PDF label owns a single text alternative for both strokes. Keep
the drawing and the accessible line together for fixed reading
formats. In reflowable content expose an image named by the same
character and scale it with the reader's em. Use the same three
points and weight ratio. Explicit character markers still follow
ordinary font fallback. A course control keeps its own state.

## 099 · Reproduce an actual registration set without host discovery

Keep the existing missing-family and deliberately substituted runs.
Use a third, caller-supplied tree of font files for #2482. Describe
each registration by family, numeric weight, slope, relative path,
length and digest. Validate the complete set before composing. Do
not choose files by machine-dependent enumeration order or implicitly
register other faces on a reader's machine. The comparison scripts
can consume the local font cache as an explicit directory. The engine
only receives bytes and descriptors. Do not redistribute fonts in
the trace data.

Keep unavailable names, unavailable character coverage and
mismatched placements as distinct observations. Inspect original
line breaks, font diagnostics, metrics and source intervals
independently. A matching list of family names cannot establish
that the selected glyphs are the same.

## 100 · Make PDF task labels searchable as well as visible

The first #2481 test used a tagged path with ActualText on the label
and its content. All six veraPDF invocations passed for three
directions across PDF/A-2u and PDF/UA-1. Neither Poppler nor MuPDF
returned the checkbox when copying the line. A structural check
alone would have missed a lost distinction between two list items.

Use a tiny document-local Type 3 font with a ToUnicode map and two
uncoloured glyphs per weight. The glyph procedures use the same
geometry as the display list. A placed square is one text operation
inside the existing Lbl element, with no second, invisible OCR layer.
Keep application font selection, editable source ranges and the
Rust glyph table independent of this PDF encoding. Compare raster
coverage as well as extraction, structure and archive validation.

See [PDF Reference 1.7 `5.5.4](https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/pdfreference1.7old.pdf#page=418)
for Type 3 resources and glyph metrics.

## 101 · Separate the compact host record from native font coverage

The JS kernels stage four slots in a fixed stride. Keep those
offsets and their decoder. A direct Rust client can register more
families. The first four families can even have identical bytes,
leaving no slot for Arabic or a CJK fallback. The named-face
experiment exposed missing glyphs despite matching line projections.

Allow the internal Rust measurement specification to borrow an
ordered face slice for longer stacks. Keep the compact representation
for the original records, including WebAssembly. Let the paragraph
worker own the resolved handles. The measurement cache key must
include all selected faces in order, variation instances, feature
handles, size and language. Scaled variants need their own key.
Use the same order in final grapheme selection, word measurement
and CJK widths. Preserve the existing choice of the first matching
family for the requested slant and weight. Missing primary names
still warrant a diagnostic even if a later family has the glyph.

Retain resolved choices only with the corresponding worker and
registry. Invalidate them on registration and cache reset. Preserve
the small case without a new allocation and bound cached combinations.
Check direct output with script coverage first and last, including
an entire paragraph with more than four useful families. Do not
change a design's requested typeface, add a machine-dependent font,
or copy a host width guess to preserve geometry made of glyph zero.

The fixed 1.x records use `FontSpec::staged` for compatibility
with their scalar-based text runs. Direct compact construction with
`new` and longer lists with `borrowed` use cluster coverage in both
the native and WebAssembly engines. Include this distinction in the
cache key. The internal workspace type now borrows its optional tail.
Low-level Rust users must construct it with these methods and supply
the lifetime when storing it. The public SDK and JS record sizes are
unchanged. A verified BMP word carries a base's selected face over its
marks. The engine's Unicode grapheme segmenter handles general runs.

## 102 · Apply bidi levels after selecting CJK line boundaries

The CJK solver owns its line breaks, punctuation, automatic spacing,
compressed widths and cell metrics. One such segment can contain
several directional runs. Resolve paragraph embedding levels with
`postext-bidi` on the original UTF-16 sequence. Apply L1 at line
boundaries, split merged segments at direction changes without
breaking graphemes, and let the existing ink path apply visual order
once. Keep inserted gaps source-less and controls in logical source
only. A sideways Arabic or Hebrew word needs horizontal RTL shaping
on either vertical axis.

The final run must carry the actual embedding level. Carets, selection,
the display list and the PDF writer read the same run. Special-casing
PDF strings would leave the wrong letter forms and coordinates on
screen. Reuse whole measured segments whenever possible. A split
must preserve total advance and a combining sequence's font. Ordinary
CJK text should need no extra bidi scratch. Check both the content
streams and the behavior of independent text extractors.

## 103 · Separate the folio sequence from the printed page identity

Resolve the digit system from the document setting and language tag
once. Keep its three choices independent of direction and font coverage.
A named series or case-sensitive token has its own spelling. Localize
decimal counters and padded decimal text. Never translate digits in
authored prose. Use only checked-in language data and the shared native
integer formatter.

A page has several independent coordinates. The physical index controls
placement, parity and damage. A logical counter can reset. A format can
change without resetting the counter. A directive after visible content
waits until the next occupied page. A parity blank still consumes a
number. The last valid pending instruction wins. Preserve an omitted
format or start from the running sequence. The first-article rule and
the document version pin stay in force.

A composed page can name its opening sheet and override what is printed.
An empty string suppresses that label. A canonical decimal or Roman
literal also supplies the visible value and kind on that sheet. The
second side of a spread can advance that literal. Continuations and
subsequent fences still use the underlying sequence. Expose identity,
explicit labels and restart boundaries directly on the native view.
Use the same resolved labels for references, running text, VDT export
and PDF navigation. Fields with a final total require a known count
before streaming a finished page. Preserve the native `{pageCount}`
spelling as an alias. Page and source identity must survive an edit
even when the rendered label is unchanged.
## 104 · Treat generated counters as measured content

Keep counting, formatting, measurement and page assignment distinct.
Use the resolved document numeral policy wherever the template emits
a decimal counter. A source number can use another script. Preserve
authored digits in the surrounding literal and keep explicit spelling
and symbol series independent. Each domain accepts its existing set
of tokens. Unknown formats follow that domain's current fallback.

Resolve the visible marker before sizing a list's number column. The
painter, VDT, editing offsets and accessibility projection need the
same text and advance. Share the generated heading prefix with running
furniture and references. Keep the title, separator and source range
independent. A new counter may change wrapping, reserved space and
the first page of the next section. Re-evaluate the affected content
before reusing any subsequent pages. Check position, source and text
separately. A matching string alone cannot establish equivalence.
## 105 · Record the purpose of each separator in the pagination pass

An authored break can ask for any fresh page, the next page of a
particular parity or a mandatory separator followed by a parity
check. An initial empty publication has no prior chapter to separate.
Spreads have an independent sheet alignment rule. Neither a folio
restart nor a literal printed page label changes physical parity.

Carry the reason for an inserted page from the flow cursor to the
immutable VDT. Keep `PageRole::Blank` for both types. The additive
reason allows native applications and the retained adapters to
distinguish them without reading text or inferring gaps from folios.
Keep the existing `style::PageBreak` side and expose the independent
`ParagraphStyle::force_separator` flag. A prototype added always
variants to the public enum. It broke the existing test for the
resolved H1 side and would have broken exhaustive matches. The
separate property preserves the existing style contract.

A mandatory separator keeps the old running chapter. A parity blank
immediately before a running H1 inherits the new chapter. A structural
break at the end of the manuscript may leave a final empty body page.
Resolve which title belongs to a blank against placed content before
delivery. No already delivered page can be reclassified in place.
A pending folio reset still waits for occupied content. Recheck
preflight, reference targets, editable geometry and page removal
against the resulting physical sequence.

## 106 · Lay out a module in a local area, retaining frame identities

The original hosts agree on the 51 controls in #2488. In the native
pre-change view all 51 open, 183/220 frame line sequences match and
41/220 rectangles match. Module expansion already resolves local
names, stories, elements and repeated grid cells. A flattened list of
those names is insufficient to determine row boundaries, a containing
area, or which modules must travel together. The VDT also lacks a
module record for a consumer to inspect independently of its frames.

Use the same resolved template, frame indices, body styles, measuring
code, group solvers and shaping caches for each instance. Cache an
order for the steps inside instances separately from the outer order
that keeps an entire module group together. A nested group contributes
a run of rows to a stack or one cell to a horizontal row or grid.
Respect gaps, exact widths, proportional growth and shrinkage and the
start edge of the flow coordinate system. Measure once at the assigned
width with the space left, ignoring foot-dependent members when the
other members determine the height. Reposition at the resulting height
for alignment, relative anchors and clipping. Bound nesting and trial
work. Do not copy the whole template, all frame rectangles or the book
for each instance. A layout that needs another page must either advance
the story or diagnose an overset.

Expose the module name, template, configuration path, optional box and
custom attribute sources. The identity belongs to the source even when
the row moves off a sheet. A continued sheet knows its remaining set.
Recover UTF-16 offsets from the original module opener at query time so
an edit before the module cannot leave stale absolute addresses. Keep
the existing frame address, reading order, paint order and placement
accessors. Do not change the PVDT v1 archive to carry a native record.
Measure the additional storage and verify incremental reuse against a
separate cold layout before claiming support for editing a module.

## 107 · Resolve secondary grid anchors in their column

A repeated set can have a main frame, a label anchored to that main
frame, and further members referring to the label. With #2488 the
two real gallery editions still use the full area width for each
caption. At the reference density their width is 312.99 px and the
native boxes are 1045.28 px. The native solver translated a secondary
frame after measuring its text in the page-wide containing area.

Use the column as the containing width for a reference inside a
repeated set. An external reference stays on the page. A member
without such a reference moves with the main frame's origin.
Resolve dependent boxes against the actual main rectangle before
measuring and again after row alignment. Measure the greatest extent
on each side of the main origin across the row. Honor fixed heights,
maximums and the half-pixel tolerance at the foot of the grid.
Keep the existing repeated-piece and UTF-16 mapping. A nested caption
and a separate piece with the same slot name have different owners.
The [two independent controls](BENCHMARKS.md#repeated-grid-anchors-2489)
exercise both cases.
## 108 · Lay out a continuation once per design and emit its physical sides

**Accepted for the native implementation.** The
[52 controls](BENCHMARKS.md#continuations-across-a-fold-2477) include
turns both from and to a spread. The routing guard currently rejects
both. Extending the same-sheet fallback to duplicate a sender can
repeat a story or change the positions and text width of its receiver.

Reuse the template transfer queue and its unread cut, even across a
change in the number of physical pages. Plan one logical receiver
per request. Keep the receiver's story identity in its content before
splitting the sheet. Use the existing spread clip to expose each side.
Only the owner contributes readable fragments and sends the next
transfer. A facing copy is for painting.

Reserve a verso for every new spread in the ordinary pagination
stream. This can add a parity blank in the middle of a sequence.
The inserted page has no template, source, story or editable content.
Use physical page offsets to select side variants and enforce page
limits. Continuation IDs count transfers. They skip both parity blanks
and extra physical views of one design. A no-progress turn keeps the
overflow visible, even when the next target would be another spread.

Keep named chapter jumps and whole-module transfers as distinct
policies. Do not select a receiver by an index into a filtered view
of the design. Some sides own no frames at all.
## 109 · Resolve continuation marks using the final printed folio

**Accepted for #2490.** The text on a continuation is generated art.
It has no text range in the originating paragraph. The marker reserves
a line box when the frame is cut. At that time the physical page guess
need not be the printed number. A link can skip pages, cross a gutter
or end at an unnumbered sheet.

Keep the pattern, measurement style and provisional line range private
to the layout operation. Look up the opposite end by chapter and frame
identity, using the owner of the flow on a spread. Resolve all copies
of `{page}` to the displayed label, including an explicit empty one.
Recompute the marker's painted lines and alignment in the reserved
area when necessary. Do not feed the final string back into the cut.
The existing hosts keep the original body break even when the new
label changes the number of marker lines.

Publish resolved geometry before delivering the page. A progressive
consumer must never receive a guessed number as a final page. Keep
the VDT independent of the measurement context and avoid a second
composition of the story. Ordinary paragraphs, frames without marks
and fixed strings do not need a folio lookup.

## 110 · Keep session module queries local to the requested page

**Accepted for #2450, #2488 and #2490.** Native snapshots can borrow
a module directory. A protocol reply crosses a memory boundary. Listing
all the waiting rows with every page would repeatedly copy source
attributes and deferred instances on long tables of cards.

Keep protocol 1 additive. Expose a capability for named module queries,
the placed window and a count of the unplaced suffix on a composed
page. A request by effective name may still find an instance in the
remaining suffix. Report its source immediately and leave its two
rectangles null. Return null for an unavailable name. An invalid
physical page is a position error.

A frame already exposes its generated marker lines. Associate each
reservation with a half-open range into that array and an incoming
flag. A facing copy retains only its owner link. Use native frame
geometry and chapter-relative source mappings directly. Neither
binding parses a fence, predicts a line break or computes a folio.

## 111 · Apply the continuation ceiling to the receiving generation

**Accepted for #2491, #2477 and #2474.** Both original hosts treat
the authored sheet as generation zero. The final receiver is generation
16. Several requests may reach one generation and a spread owns two
physical pages. A parity blank and a second half consume physical space
without advancing a story. Use that policy by default in the engine.
The caller's physical page budget remains a hard error. It applies
independently, including to a run with fewer than 16 transfers.

On a final turn, retain the unread material. Run fit with sending
disabled and expose the overset in the tree. Resolve warnings against
the physical owner, the story range and the actual receiver. Keep a
limit warning distinct from ordinary overflow. Several clipped frames
may describe the same lost tail inside a group.

Preserve a deliberate opt-in to run a long chain up to the physical
budget for the stress programs in #2475 and #2476. Record the choice
on an engine and carry it into each new session. Never infer that
choice from a large input, a host runtime or a benchmark filename
inside the layout code. Keep the 1.x expectations and the earlier
long-series measurements unchanged.

## 112 · Separate grid membership from trial geometry

**Accepted for #2492, #2489 and #2446.** A repeat ordinal identifies
the authored occurrence. A physical cell is needed when at least
one story survives in that occurrence. Keep empty pieces available
to source inspection, checking and repeat limits. Preserve a cell
for a styled empty story and preserve the original numbers of later
cells. Use the same rule for modules and ordinary grids.

Resolve stable group membership and placement order with the immutable
expanded design. Use the actual member list when a turn hides slots.
Only an independent grid with fixed bounds and all its local dependencies
accounted for may dispense with provisional placements. Keep the
general solver for external anchors and unresolved dependencies.
No measured rectangle, width, row height, clipping decision or fit
result may leak from one candidate to another. A trial must still
propagate changes from text size to the rest of the sheet.

## 113 · Resolve derived callout styles before measuring a story

**Accepted for #2493, #2443 and #2474.** A named slot, an ordinary
callout and an inset can share one design. Edition selection happens
before inheritance. The original settings remain available for saving
and for precise diagnostics. The effective list lives in `Styles` and
is reused when only Markdown changes. Apply document defaults after
inheritance. A missing list property still has to inherit its value
from the publication at the point where it is used.

Follow the [original rule](../../packages/postext/src/defaults/boxes/calloutStyles/inherit.ts)
from #905. Use the first declaration of a name. Walk the parent
graph iteratively. Merge ordinary objects by field, replacing arrays,
lengths and colors as a unit. Retain the child's own identity and
display name. Preserve explicit zero, false and empty values. A
missing parent terminates a usable prefix. A cycle invalidates the
entire path that enters it. Each affected style keeps its own values.
Emit one diagnostic per cycle on its earliest declared member and
one per unknown parent in input order.

Reuse the native configuration issue and suggestion machinery.
Expose source locations as JSON pointers, as in the template API.
The 1.x comparison translates only the path syntax of an inheritance
issue. Keep a setting without an authored parent distinct from an
empty reference. Inheritance does not change story source offsets.
Keep declaration checks separate from the fit, ink and reading
order of the resulting boxes.

## 114 · Keep generated contents entries addressable

**Accepted for #2494, #2444 and #2445.** The outline collects
headings, counter text and part boundaries in document order.
Resolve the list of included levels and heading overrides per
directive. Keep the document heading as a destination even when
the edition chooses to omit it from the contents. Use the same
folio map and convergence passes as cross references. Multiple
directives may include the same destination.

Measure each entry at its assigned width. Share this path between
ordinary columns, a named frame and its continuations. Preserve
width-dependent wrapping and the relative positions of the
number, title, leader, folio and subtitle. The title and folio
belong to the logical text. Repeated leader material is decorative.
Render it using the same face and glyph positions as the composition.
Do not read out a paragraph of dots or create a selectable source
character per repeated glyph.

Use a generated fragment for each entry or divider. Keep the source
of the directive distinct from the location of its target. An edit
can move the target to a different page, change the marker width
for other rows or change the number of lines in the contents itself.
Recompute affected measurements before deciding which pages are
unchanged. Label and geometry comparisons must cover the second
composition as well as a cold opening.

Build on the common VDT and drawing instructions. Keep the versioned
archive and session wire formats separately tested. Do not silently
add required fields to an existing wire version. Keep resource lists,
part artwork, grouping, font substitutions and malformed inputs
visible until their individual comparisons pass.

## 115 · Use the receiver's measure in a linked story

**Accepted for #2495, #2477 and #2494.** A chain within one
template can visit several measures on the same sheet. A repeated
page can return to the width of the first frame. Preserve the
authored text, issued markers and already placed lines at each
change. Reuse the suffix composer used by template handoffs.
Carry the current cursor and the measure used to obtain the
unplaced lines. Equal-width turns need no extra shaping.

Measure the remainder before fitting the receiver. Its first
line can be part of a paragraph that has already started. Do
not reapply the opening indent. Preserve logical ranges and
the mapping of a rich span to its authored link. Keep a generated
row's ordinal, directive and destination separate from those of
other rows of the same block. Refit its leader and page label to
the new measure. Retain the previous revision on cancellation.

Keep fitting, continuation and measurement results distinct.
An empty receiver, a frame too short for the first line, and an
overfull chain with a shared scale require their own checks. Track
work on a long alternating chain independently of the constant-width
fast path.

## 116 · Route vertical text according to its cells

**Accepted for #2497 and #2495.** The line progression and the
orientation of the glyphs are independent. In a vertical paragraph
of sideways words, use the same word solver, segment advances,
hyphenation and justification as for horizontal text. Retain the
writing axis on the line and rotate the shaped ink once. Test both
physical axis directions in native callers. The 1.x comparison
has only horizontal and vertical right-to-left modes.

Use the existing CJK classification, regional punctuation and
short digit grouping in the measure crate. A decimal, an identifier,
an accented word and a Japanese punctuation pair must not all take
the same branch just because some unit is outside the ASCII alphabet.
Preserve the upright and combined paths. A rotated fallback run
still needs its own direction, glyph offsets and cluster boundaries.

Measure routing separately from the sign of a transform. Compare
positions, text, baselines, source intervals, reading order and
actual glyph identities. A matching box for an unsupported code
point says nothing about a typeface's coverage.

## 117 · Link the retained contents, including repeated lists

**Accepted for #2494 and #2448.** An item number is local to a
generated list. Use the source block and list kind with that
number to distinguish two directives and a bibliography. Retain
the public keys of existing citations. A continuation has the
same identity as its first fragment. The exported label and link
target both come from the converged view. A reading excerpt must
only link to destinations it includes.

Group rows in logical order and preserve physical pagination.
For tagged PDF, use the existing TOC, TOCI, Lbl and Reference
roles. Associate the text and the link annotation with the same
Link. Keep one hit area per placed fragment, including its
subtitle and folio. A split or rotated row needs a separate
physical area at each placement. Use the file's structure
destinations and target references in the PDF 2.0 path. Keep
the print profile's exclusion of interactive annotations.

Check the exported files independently. Count page and structure
targets, duplicate HTML and EPUB IDs, reading order, visible text
and links. Compare at least one pair of repeated destinations
with two different heading levels on the same page. A validator
can accept a document with every link missing. Keep its result
separate from the six expected navigations in the control.

## 118 · Reflow the rows that can affect a linked frame

**Accepted for #2498, #2495 and #2446.** A measurement can be
valid for a prefix of the unread story. The measure and the first
item still awaiting measurement describe that prefix. An equal
receiver can extend it. A different width invalidates it from
the current cursor onward. Keep the consumed lines of a split
paragraph at their original positions.

For a stack with nonnegative gaps and a positive lower bound on
line depth, a frame has finite capacity in rows. Use the same
bound as the column balancer with extra lookahead for a legal
cut. A control consumes no rows. A change to the minimum depth
can only increase the work window. Verify enough *newly measured*
rows before placing content. A balancing probe and the final cut
must see all the pieces that either can inspect. A continuation
mark reduces the available space. Use the capacity before marks
as a safe upper bound.

Keep exhaustive measurement for an unbounded or non-monotone
stack, a forced remainder and a handoff which transfers the
unread story to another template or authored page. Preserve
ordinary publication stops, cancellation and ownership of the
already placed prefix. Limit changes in this decision to the
same-template collector. Compare all public page responses with
glyphs and diagnostics against the previous exhaustive collector
in addition to the earlier 1.x controls. Store costs separately
from page equality. A single very long paragraph can still have
a costly internal suffix.

## 119 · Retain the measured head and prove the placed edit separately

**Accepted for #2499 and #2446.** A block can have at least two
useful layouts. The first is independent of page assignment. It
belongs to the story head and seeds the next publication pass.
The second is visible at a specific point in the page chain.
It determines positions, selection and local paint damage. Never
use a line measured for the head as the visible line in a narrower
receiver unless both have the same measure.

For one fixed, repeatedly threaded story retain only the set of
eligible measures. Derive the visible measure from the immutable
VDT. Exclude side-dependent templates, automatic sizing, overflow,
cross-design delivery, changes of scale, mixed styles, panels and
other cases in which the slot itself can change. Keep the existing
independent sheet replay separate. A linked plan cannot replay a
single sheet with a different number of rows.

For a simple paragraph on a single fragment, check both revisions
at **every** measure that can affect a cut. Prove that the paragraph
stays on one line with unchanged baseline and depth. Its contribution
to margins, keeps and lookahead is then unchanged even in a preceding
slot which did not receive it. Disallow missing glyphs, substitutions,
emergency lines and dependencies outside the local parse. Check the
original placement against the previous measure before publishing
the replacement. Charge any additional shaping to the operation.
Keep materialized text and glyphs out of the retained plan.

If a check fails, run the ordinary publication solver with the new
head as its seed. A preview is speculative and must never commit a
change. Compare full new pages and diagnostics against a fresh run,
including an edit that adds UTF-8 bytes, an edit that changes the
number of lines at a different width, and a second edit after a
real reflow. Preserve both directions of all source mappings and
the ability to query older snapshots.

## 120 · Give line composition the occupied bands on its sheet

**Accepted for #2500, #2474 and #2444.** The original template
order can place a picture after the frame it pushes, for example
when the picture is anchored to its top right. A declaration
order, an anchor order and an order of reading serve different
purposes. Compute occupied areas from a placement pass. Refit
the receiving stories with those areas in page flow coordinates.
Keep the actual text and the obstacle independent in the VDT.

Use the existing variable measures of the native paragraph
composer. On a given row, keep the wider side of an internal
obstacle and add the insets contributed by overlapping shapes.
Respect the page's writing and mirror transforms, the text
frame's inner origin, collapsed spacing, indent, leading and
scale. A receiver set across the page's line direction uses its
own box. A turned obstacle contributes its bounding box. Keep
the host's 0.01 px edge tolerance, including on the last row.
Do not allocate a row vector for an unbounded page extent. Cap
work by the amount of actual text the active paragraph can set.
Separate a fixed frame rectangle, which contributes even if
empty, from an optional picture silhouette. An unknown silhouette
falls back to the rectangle with a diagnostic when applicable.

Retain the rectangular head measurement as a reusable input.
A placed line affected by a band cannot substitute for that
measurement. A transfer can change the bands even when the new
box has the same width. Preserve the issued prefix and re-break
only from the actual source cursor of the first unread word.
Check cut positions before and after a turn. Invalidate retained
sheet proofs if they cannot account for changes to an exclusion.
Include retries for shrink, a changed natural height, a missing
picture shape and cancellation in regression coverage.

Every unsupported combination stays in the differential report.
The canonical measurement and geometry belong in the engine.
Neither the visual adapter nor the exporter should move words
after the paragraph is composed.

## 121 · Fit image pixels independently of lettering

**Accepted for #2502, #2500 and #2444.** Use the image rectangle the
resource builder resolved, including its intrinsic pixel dimensions,
density, orientation, alignment and fractional crop. A smaller picture
has the same source, crop and accessible description. Scale the visible
body about the selected alignment edge. Translate any following
caption, note or caption background by the depth saved. A legend
above the picture stays put. The physical letter sizes, glyph runs and
line metrics stay valid at every trial. This is a separate operation
from the transform used to fit a text frame.

Evaluate the largest successful 2.5 percentage point step, including
the declared minimum even when it falls between steps. Keep the
minimum and report real overset if no step fits. Use the existing
0.5 px tolerance. A frame allowed to continue may defer shrinking.
Preserve the unmodified measurement for future sessions. Rebuild the
occupied strips of the reduced picture before placing its neighbours.
Keep the reference lines and physical body destinations as separate
checks. A successful fit says nothing about text lost at a cut.

## 122 · Respect the complete paragraph at a forced break

**Accepted for #2479 and #2500.** Text before an authored break may
end on a short line by design. Only the final segment pays the runt
penalty. Track the number of lines used by earlier segments when
indexing a variable measure, moving an indent or testing a hyphen
avoidance request. A candidate for a shorter ending must use the
same tracking throughout the paragraph and respect the other
segments, including their explicit breaks and styled runs.

There is also a fallback distinction in the existing exchange format.
The plain greedy walker can consume a word separator without drawing
it. Carry that fact from the actual line breaker, including emergency
fallback from optimal breaking. Never extend the native glyph slice,
selection or source span just to transmit the exchange string. A
formatted word may need a visible emergency hyphen. Prefer a legal
boundary and preserve entire grapheme clusters, joining script runs,
nonbreaking text and the document's hyphenation exceptions.

## 123 · Reserve and paint frame decoration on the writing axes

**Accepted for #2503, #2474 and #2447.** Resolve one logical inner
rectangle for a frame. A stripe consumes its own edge. A title
advances the block start. A projecting tab takes a nonnegative rise
or drop. Joined tabs take their full height. A negative offset moves
the tab inside without reducing the story depth. Convert the insets
to physical sides once the additions have been measured. Share that
conversion with the fitter and the painter. Never subtract a tab's
protrusion from the line length of a vertical story.

Resolve start and end against the direction of the frame within
its page. A mirrored page already moves the leading edge. Applying
that reflection a second time swaps the stripe and reserves the
wrong side. Keep the outlines, tab surface, labels and title ink
in agreement. Vertical type needs its own central baseline and
physical glyph orientation. A frame's optional turn remains a
separate transform. The encoder for the 1.x exchange VDT can invert
the axes without reshaping any of the text.

At reduced text scales the head and foot padding and the tab
are fixed physical dimensions. Title text and its gap follow the
story scale. Compare the unscaled coordinates used by the original
exchange frame as well as native physical bounds. Verify a selected
line and the panel's own lettering independently. Record differences
in wrap, strips, margins, clipping, fitted scales and title spelling,
even when the document's final page count agrees.

## 124 · Keep fitted frame queries in protocol 1 page units

**Accepted for #2503, #2445 and #2450.** Native Rust borrows the
design's physical surfaces and the text's unscaled glyph arrays.
The display list applies `transform` to the former and
`content_transform` to the latter. Protocol 1 has always documented
a single `transform` for all of `panel`. Preserve that contract by
expressing the fitted label and title in unturned physical page
units in the projection. Map absolute positions about the frame's
origin. Scale advances, glyph positions, ink relative to the line,
font sizes, baselines and spacing once. Keep glyph identity, cluster
addresses, bidi levels, word-space ratio, stretch factors and rotation.
Story fragments and marks keep their current coordinate systems.

A new optional `frameText` capability permits a `frameTextAt` request
by named frame, page point and optional revision. Return the field,
zero-based line index, page envelope and the entire source value in
both encodings. The source can be null for text supplied by a design.
A missing frame or miss yields null. A stale revision or invalid page
remains an error. Use Rust's exact inverse hit test on the stored
geometry. Leave small edits and unrelated hit queries independent of
projecting the page, its glyphs or any source text.

Rebuild the [session controls](baseline/composed/session-panels.ndjson)
from the two pinned 1.x traces. Check the original spelling, inline
coordinates and scaled widths, the visible target position and the
source on the current revision. Measure both full page reply sizes
and the bounded cost of the new lookup. Keep visual publication tests
separate. No host should recalculate a title break.

## 125 · Shape the opening of a paragraph without rewriting the source

**Accepted for #2504, #2444 and #2445.** The opening letter and a
possible hanging quotation mark belong to the same source paragraph.
Keep an immutable copy of the complete attributed text in the natural
measurement. Give the opening glyphs their own shaped lines with
explicit roles, ink and caret stops. The following lines retain their
original display and manuscript ranges. A prefix, a combining
sequence, a link, a surrogate pair and a collapsed space are separate
tests. Never manufacture a new Markdown paragraph for a capital.

Resolve eligibility from the innermost paragraph group, its first
running paragraph, then the effective heading and frame assignment.
Keep an explicit opt-out. Exclude ordinary callouts, verse, notes and
a cut through a joining pair. Use the existing Unicode joining table.
Retain the legacy vertical warning. The ratio for automatic size
comes from shaped ink in the selected fonts. Measure the lead words
again if the first line determines their count. Decide whether to
reserve, shrink or omit a short initial before line distribution.

The sink changes the first measures. The rise reserves space above
the text. Preserve both when fitting the same story into a new width.
Only its opening fragment paints the letter. Keep actual page and
frame geometry separately from the legacy exchange fields. A narrow
continuation can issue a warning even when the opening lines fit
somewhere on the page. A changed initial must invalidate dependent
breaks, ink and source positions. Verify every timed edit against a
separate full build. A deferred preview is counted separately from
a preview with usable geometry.

## 126 · Distinguish published font choices from incidental coverage

**Accepted for #2507, #2504 and #2444.** A document can name a
`symbolFont`. It belongs in the cascade immediately after the
authored family and explicit fallbacks. An application can register
faces for many documents. It may expect a missing character in
one document to use a face available for another, or require
strict adherence to the declared lists. Keep the two behaviors
explicit and testable.

Keep generic registered coverage as the default. Offer a declared
mode for reproducible proofs and comparisons with the font-file
stack in 1.x. A missing character in this mode keeps the first
selected face's missing glyph and the existing diagnostic. If
strict coverage is also required, fail instead of printing it.
When no requested face is available in declared mode, fail
explicitly. Do not query host fonts. The first valid requested
family may cover a missing primary in a permissive proof, with
a substitution diagnostic. Preserve the choice in the immutable
font library of a session, including libraries with project fonts.
Never let another document's symbol family leak through a cache.

Use the same order for compact stacks, extended stacks, initials,
word measurement, final glyph runs and painting. Never trade real
coverage for a lower difference count in the default engine.
Keep old and corrected measurements distinct from policy changes.

## 127 · Retain paragraphs with initials by body lines

**Accepted for #2508, #2504 and #2446.** A shaped opening can add
one or two lines to a fragment without consuming any extra body
rows. Use the same rule, text and measurement path in a candidate
as in a fresh document. A paragraph group fence can delimit a
self-contained edit. Keep the existing restrictions on parsing,
dependencies and non-local markup. A preview is the prospective
natural paragraph. Mark it as flow preserving only after all
fragment, diagnostics, opening and row checks succeed.

Index placements by the first body row. Recreate any hanging
punctuation and the initial once on the first fragment, through the
same placement operation as a complete build. Check the original
source of each placed opening. Require equal reservation, rise, sink
and per-row vertical metrics. A wider letter may move every body
glyph in the fragment. Invalidate the union of the old and new ink,
including text outside the column. A changed warning, split,
missing glyph, unknown face, obstacle, dependent frame or
unproven cut requires the document path. The stable single-row
proof across linked widths does not cover these openings.

The benchmark varies the number of unrelated sheets. Compare the
resulting pages and diagnostics with a fresh composition in each
direction, outside timed samples. Distinguish shared pages from
work spent scanning a book to discover those same shared pages.

## 128 · Preserve the original word through a detached initial

**Accepted for #2509, #2510 and #2448.** The source paragraph
defines logical order and word boundaries. A line containing a hung
quotation mark, the initial and the lines that flow around it are
separate physical instructions. The presence of three elements alone
says nothing about spaces, punctuation order or where a hyperlink
starts. The content of the original first word, ranges in the
resolved paragraph and the first body offsets determine how much
text has already been painted. Make every source character available
exactly once to a reader.

- Reflowable writers keep the manuscript and its inline structure.
  Decorate only the graphemes picked by composition. Use ordinary
  text when a reader lacks initial-letter styling.
- Fixed pages keep the print coordinates. Join the selectable text
  in logical order. Preserve a consumed space on a single-word
  initial. Treat a mark left inside the body separately from one
  placed outside the column. Retain the hyperlink for both the
  detached letter and the remaining linked characters.
- PDF has two independent consumers. Expose one marked logical word
  in the structure tree, with a replacement string. Give unstructured
  extraction a continuous first word at the first line. Retain the
  true glyph IDs, faces, placements and link rectangles. Compare
  two independent extractors even when a file passes validation.
- Both engine families compare the same ten paragraphs, with a
  fixed date, face aliases, paper size and two tagged PDF profiles.
  Keep both original traces if the two implementations disagree
  with the source in different ways. A screen-reader check remains
  an independent gate.

## 129 · Preserve the Unicode reading of an initial in PDF

**Accepted for #2509 and #2448.** A marked word in the structure tree
and a correct ToUnicode map solve two different reading problems. On
the first page of the original report, replacing `alf` with `Half` in
the marked content while suppressing the physical H works in Poppler.
MuPDF retains `alf`. Replacing the complete word on just the first
body glyph can lose the prefix again when the last character matches
that glyph. In a separate in-memory copy, both extractors returned
`Half` when the first body cluster also mapped to `Ha`.

- Keep both physical runs and the source mapping intact. For tagged
  books, associate the detached pieces and the body portion of the
  word with a single logical replacement under their semantic parent.
  Leave the independent link rectangles in the annotation tree.
- On the first body cluster after any retained quote, insert the
  removed graphemes and their actual separator into its Unicode
  reading. Reuse the descendant font, widths, CID and glyph outline.
  Assign a sparse ToUnicode map to that occurrence. A conflicting
  reading of an existing CID takes the next available map. Use the
  same map for other CIDs and repeated identical readings.
- Keep the regular CID mapping for all other occurrences, including
  the next letter in the same word. Preserve the existing replacement
  path for a cluster using multiple glyphs or an overlong mapping.
  Verify both extractors independently. Re-run archived validators
  and pixel comparisons before considering the publication path ready.

## 130 · Reuse compression buffers across independent PDF streams

**Accepted for #2511, #2448 and #2446.** A marked opening exposed
two extra small CMaps, each paying the price of a complete DEFLATE
workspace. Each page, image, font and metadata stream may also need
a compressor. The PDF object writer exclusively owns a single file
until it can return a complete immutable publication.

Give that writer a lazily allocated zlib encoder from the existing
compression crate. The ZIP writer already resets the match heads,
token count and links between independent entries. Reuse that
algorithm. Reset the bit buffer and the output length at every
stream. Start a fresh zlib header, checksum and DEFLATE history,
including stored and empty members. Consume the encoded slice
before the next call. Keep the public one-shot functions and
the existing bytes for every input and level. The PDF writer
continues to choose the smaller of plain and compressed streams.

No thread-local pools, retained book data or new dependencies.
The encoder drops with the file, including error and cancellation
paths. Compare every byte, decode streams in isolation, record
per-export allocation totals and include peak RSS for the wider
workload. An improvement in cumulative allocations need not
reduce resident memory.

## 131 · Refer to opening lines in a retained session

**Accepted for #2504, #2507 and #2450.** The native fragment already
owns the positioned letter and any hanging punctuation in paint order.
Give those lines an explicit role. The optional fragment opening points
to them by zero-based line index. Carry the sink, clearance, raised
height, word, fallback and consumed source range even when the caller
omits glyphs. A page missing its initial due to an editorial decision
can still have an opening with a notice. A continuation has no opening.

Allow a client to read just that record from one fragment with the
usual revision guard. Keep source positions in both chapter byte and
UTF-16 units. The initial's painted grapheme and the source consumed
by the opening can have different lengths. An edit preview owns its
own lines and has no committed source positions. Include the preview
letter and punctuation directly, separate from the paragraph lines.
Do not invent offsets into the previous revision.

Accept the engine's declared or registered font fallback at open time
per document. Reject unknown policies. Leave the existing default in
place. The session hosts only forward this choice and the commands.
Keep the stable C ABI for the JSON transport and advertise the added
queries via capabilities. Native callers can use typed references
without crossing this boundary.

## 132 · Resolve text exclusions at a linked receiver

**Accepted for #2513 and #2500.** The text cursor transfers the
issued prefix of a story. A slot's obstacles describe that slot's
physical location. Two columns can have identical widths yet
intersect different pictures, or opposite sides of one quotation.

Use the existing page-space obstacle list at the receiving slot's
measure and content origin. Include its continuation mark. Clear
measurements affected by the previous slot before computing new
insets, even for an equal-width transfer. Only remeasure the
unissued tail. Use the same rule for an ordinary chain, a repeated
template and a changed template. Keep the unmasked path independent
of these calculations.

The 1.x child placement rule preserves the counted lines when a
receiver opens inside a child. Pin these cases separately from a new
paragraph beginning beside a mask. Measure source continuity and
actual intersection before changing that rule across engines. A
matching projection can still overlap artwork.

## 133 · Let the caller reuse PDF output storage

**Accepted for #2512 and #2448.** The 5,000-page
probe releases every repeated allocation after each result but
process residency still grows across requests. A consumer publishing
successive proofs can offer a vector whose previous contents are no
longer needed. Keep this explicit. A snapshot never retains or
synchronizes mutable output, and independent consumers may publish
the same book simultaneously.

Use one PDF writer for fresh and supplied storage. Clear the output
before starting. Return only complete bytes, with diagnostics on
success. All cancellations, invalid settings and exceeded limits
leave the caller's vector empty. Reuse is an optimization, with no
capacity guarantee. Check both the logical byte limit and the final
progress callback, even when the caller provides a large allocation.
Measure live and resident memory on short and sustained jobs, output
bytes, allocations and latency before adopting the new method. The [measured implementation](BENCHMARKS.md#repeated-proofs-with-caller-owned-pdf-storage-2512) is available as `Snapshot::export_pdf_into` with the `pdf` feature.

## 134 · Use the text cut to restart a partial child beside a mask

**Accepted for #2514.** A frame may pass the rest of a paragraph
to a receiver with a different set of obstacles. The split preserves
the prefix already printed. A sender's number of lines is a hint.
Use the first unread source position to resume. Apply the receiver's
insets from its first printed line. Keep the original tracking,
markers, hard breaks, word boundaries and source correspondence of
the prefix. A new measurement cannot move or repeat an opening
letter. Restore the available width when the story leaves the mask.
Avoid any extra work for an unmasked handoff.

In 1.x the block breaker can force a cut at a text offset. Resolve
the actual start of the resulting suffix, including an empty final
line of a rebroken prefix (#2496). Rust can slice the styled text
and retain its published lines and clusters. Keep the check of text,
reading order and physical clearance independent of host agreement.
Archive both original host projections using their existing digests.
A correction must identify each changed case and demonstrate which
obstacle it cleared.

## 135 · Resolve breaks in the local measure and source at the final cut

**Accepted for #2515.** The text style that supplies the initial
metrics can be justified even if a named paragraph or box is
ragged. Resolve dictionary use and its ragged zone from the final
alignment and size. Keep the publication's permission for ragged
hyphenation, each local enable switch and the separate optimal
ragged control. A heading uses its own alignment and break policy.
A plain greedy line can consume a word separator in the 1.x exchange
string, while its glyphs, selection geometry and source range still
end at the visible word. Check emphasis and a number prefix too.

An addressable empty receiver has no text to claim. Decide which
fragment ends a story from the cut and the remaining content,
independently of whether a next slot exists. Include trailing
container delimiters in the enclosing frame span of the final piece.
Keep the paragraph, word and glyph ranges unchanged. Never add a
delimiter to a piece with unread content in a later frame.

## 136 · Reserve the real space under a balanced group

**Accepted for #2516 and #2517.** A frame's last logical line
can sit far above the bottom of its tallest column. The difference
is white space inside the group. Subtracting it again as padding
can produce a blank sheet followed by genuine overset. The
four-column 29-line control has 92.4 px of excess after shrinking
to 90% on the second sheet. It fits at 100% in two frames.

Use the physical group depth to locate the bottom of the content
when the last unit belongs to the group. Keep padding, marker
space, icon growth and the actual last item of an ordinary stack.
Continue to fill the columns up to legal cuts and balance the
prefix again after cutting. Reserve only the tallest occupied
column in the native composer. This retains the bounded prefix in
#2498. Basing a cut on an arbitrarily distant column's white space
would reintroduce a dependency on the entire unread story.

Correct the 1.x split probe at its source. Preserve the old and
new results independently. Require a demonstration that the
previous reserve was spurious, check the exact changed stories,
ordered text, page geometry and diagnostics, and compare the two
1.x hosts before checking Rust. Retain the original SHA-256 files
and replay path. Report changes to previously matched manuscripts,
including the article in the IDML import. A change to a column
break is visible to an editor even when no words were lost.

## 137 · Compose tabs in the actual line

**Accepted for #2518.** A tab depends on the text already set,
the remaining field and the current line's indent, exclusions
and end. Treat it as a line-specific advance. Resolve the next
eligible position in the current measure, including percentages,
the end edge and repeated intervals. Recompute the field after
a break. Align a decimal field on its chosen separator, using the
numbering locale for Western digits unless overridden. Look up
the explicit alignments on the paragraph, box and directive.

A tabbed paragraph follows the greedy line contract of #622.
Reuse the existing source map, measured runs, bidi ordering,
fallback and glyph placement. Retain the logical tab at its
authored location even when its leader is many glyphs long.
A literal tab without configured stops and a vertical tab behave
as word spaces. Report vertical tab directives at their manuscript
spans. Spaces and leaders must not introduce new caret positions
or source characters. A printed rule has no text.

Expose the stop, alignment, occupied interval and optional leader
as typed geometry on the composed line. A Rust or WASM consumer
should never have to parse a PDF or subtract the widths of words
to discover them. Keep decorative runs separate from accessible
text. Do not copy entire tab settings into every line or perform
an extra measurement pass for a document without tab characters.

## 138 · Reuse directional scratch and limit isolated field edits

**Accepted for #2520 and #2521.** A Unicode line and an aligned
field both need paragraph embedding levels, before the line reset.
Compute these on each call with the original direction, language
and text. Reuse the composer’s classification table, level vectors
and work space. A fast path for a label that needs no reordering
is insufficient here. Keep this scratch private to the composer,
clear it with the other caches and never store a reference to it
in a retained paragraph.

Reparse the entire changed paragraph when editing a field, including
the stop and the text on both sides. Check eligibility on both
versions. A literal tab or a local, self-contained stop needs no
outline lookup. An explicit vertical stop can add, move or remove
a warning and must use the diagnostic path. Keep the existing
admission checks on continuation, column width, height, other
inline objects and source boundaries. A preview may predict a
change in flow. Only publish a local replacement if the final
geometry satisfies the retained plan, including any receiving
frames. Check cancellation before replacing a live revision.

## 139 · Separate immutable Unicode classes from resolution scratch

**Experiment for #2522, following #2201, #2380 and #2521.** Unicode
18 bidirectional classes depend only on the table version and the
code point. Workers should share the table. Preserve private mutable
buffers for explicit levels, isolates, bracket pairs and working
sequences. Never share input or output text through this facility.
An unpaired surrogate is classified on its own. A valid pair keeps
the supplementary class and the existing tail sentinel.

Compare the current private BMP table with an immutable table built
once per library instance and a compact table derived at compile
time from the same ranges. Make no changes to the Unicode data,
line reset, mirroring or paragraph rules. Compare scalar and batch
lookups, fresh and reused workers and the distributed binaries. A
shorter first call does not justify a large loss in repeated
classification. Check every BMP code unit, every scalar, both
conformance subsets, concurrent callers and the public binding
results. Keep a single source for the versioned classes. Rebuild
the embedded module and check the production addon together.

**Resolution.** Use a fixed 4,096-byte index of 16-unit blocks.
The block table fits 256 slots, with a compile-time overflow check
if a future Unicode release needs more. The two tables occupy 8 KiB
together. Each worker keeps only mutable solver state. The same
lookup serves individual code points and paragraph input. Keep the
existing supplementary search and UTF-16 pair logic. For 32 units
or more, use a simpler loop when the maximum unit lies below the
surrogate range. Shorter inputs keep the original single pass.

In the [comparison](BENCHMARKS.md#choosing-an-immutable-classifier-2522)
a flat array had the cheapest scalar lookup and substantially grew
the native test binary. Initialization on first use required a heap
allocation and synchronization. The compact scalar loop alone was
slower on repeated Arabic paragraphs. The selected variant keeps
that data compact and improves both the repeated Arabic and long
Latin batches. It gives up several nanoseconds on some short inputs
and still needs a second scan on long text with supplementary
characters. Keep those controls in the performance report.

## 140 · Preserve aligned fields as line details in sessions

**Decision for #2518 and #2450.** The 1.x interchange records a
field's logical pen position, alignment and decorative leader.
The native engine can additionally identify the tab after visual
reordering. Publish both coordinates. Resolve the authored span
against the current snapshot on demand. Several literal stops may
share one display character and one source span. Do not assign
source to decorative glyphs, invent source for generated material,
or interpret a pending edit against a committed document.

Expose the complete list for one line as an indexed, revision-checked
operation in protocol 1. Include the same optional array with glyph
detail, and in unplaced paragraph previews with null absolute source.
Keep compact page and line queries unchanged. Consumers determine
support through `capabilities.tabStops`. One Rust projection supplies
the data for all hosts. Host libraries may validate protocol types,
but must not recover stops from text, infer alignment from glyphs or
measure leaders. A missing line is an error. A line with no aligned
fields returns an empty list.

## 141 · Keep the Unicode of decorative ink separate from copy

**Decision for #2523 and #2524.** Repeated text in a gap is ink.
A leader has no selectable text, no hyperlink, no spoken content
and no source interval of its own. Its glyph IDs nevertheless need
a mapping in an embedded PDF font. An empty extraction result and
an empty font mapping have different meanings. [The proof](BENCHMARKS.md#aligned-fields-in-reading-editions-before-2523)
fails three independent validator profiles when the only use of
the en dash is a leader.

Preserve a small dictionary of real cluster readings per affected
line while the source shape is still available. Share it on retained
lines. Allocate no extra space in ordinary glyphs or runs. A Unicode
value from ordinary text takes priority over an artifact for the
same subset CID. Preserve the existing empty ActualText and zero
logical clusters. Verify the glyph indices and appearance separately
from the words reported by readers. Apply the same rule to generated
contents and body leaders, including repeated text, mixed faces,
spaces and ligatures.

For solid leaders use the paragraph text size, including in otherwise
empty gaps. Follow the established #622 geometry shared by the 1.x
renderers. Place the centre 0.1 em below the baseline. Use the larger
of 0.05 em and 0.5 layout pixels as the thickness. Generate one
backend-independent rule. Check changed ink independently of the
unchanged text and link rectangles.

## 142 · Preserve fields across fixed and reflowable reading editions

**Decision for #2523 and #2525.** The visual edition already has
positioned ink from Rust. Place its selectable text and links at
the shaped field coordinates, with the original logical tab between
them. No browser tab width can reconstruct decimal alignment or
a repeated leader. Measure the first character and the clickable
link at the actual viewport size.

A reflowable reader can resize both the type and the viewport.
Preserve authored rows separated by hard breaks. Let automatic
line breaks adapt. Divide a row only at tabs that actually take
a stop. Retain the source text, reading order, links, emphasis,
page anchors and note identities. Size intermediate columns in em.
Count an advance once, reserve space for a terminal price and allow
shrinkage on small screens. Preserve a leading right-aligned column
as in #2119. Reflow may approximate a terminal centred or decimal
stop by end alignment as in #622. Represent decorative guides by
hidden, non-textual borders. Include field CSS only in editions
which use it. The fixed edition remains the exact position reference.

## 143 · Emit page text in physical points

**Decision for #2526 and #2454.** Use PDF points for page text
operands, group translations and clips. Keep the downward page axis
conversion at the root. Preserve the engine's resolution-independent
geometry API, its document pixels, font units, nominal advances and
relative text adjustments. Apply the same convention to shaped form
appearances. There is no font-specific or density-specific correction.

The old writer multiplies a rounded document-to-point scale by a
rounded em in document pixels in the PDF reader. At 300 dpi the pair
`0.24` and `45.83333333` can resolve to 10.9999990463 pt in place of
11 pt. In the two-page field control this changes thousands of edge
pixels. A reader can also round the resulting size upward. This is
a boundary error between two coordinate systems. Arbitrarily
enlarging fonts, adjusting expected raster tolerances or changing
the compositor would also change cases that are already exact.

For a uniform conversion `S`, a placement `M` becomes `S M S⁻¹`
acting on converted points. Only the translation changes. Convert
lengths, path coordinates, stroke widths, image destinations and
font sizes once at serialization. Keep glyph design matrices and
kerning adjustments dimensionless. Type 3 task glyphs, mathematical
drawings and SVG forms retain their own local spaces. Scale each at
its placement. Destination, link, form, print and accessibility
rectangles already use physical units independently of the stream.

Reject the change on geometric, semantic or conformance regressions.
Use complete-page comparisons, including fixed fields, retained
examples, transformed artwork, trim and bleed, forms and negative
proofs. Keep both versions of the observations. The byte stream and
its compressed length can change. Determinism requires identical
repeats of one edition with the same version and inputs.

## 144 · Every placed note owns its resolved reading

**Decision for #2527.** An authored note and a generated citation
note both expose the text used to shape their physical lines. This
includes the formatted label and its gap. The source definition and
the citation processor's unnumbered record stay available separately.
The original outline remains unnumbered so a later pagination pass can
renumber from its own counters. No text prefix is removed by comparing
characters. The first authored character can be the same digit as the
number.

A note can have any number of backlinks. Each stores the address of
a call only. The reader writes exactly the resolved spans, preserving
superscript or inline position, numeral style, gap width, links and
emphasis, then provides a return link for each call. The editable
Word writer still takes the source definition and lets the word
processor generate its own note reference.

## 145 · Measure the base and the reading independently

**Decision for #2528.** A ruby base is addressable text. Its
reading is associated ink with its own face, advances, side,
language and bounds. Do not insert the reading into the paragraph
or count it in the source offsets. A positioned reading can cross
the end of its base or extend into an adjacent line. A visible
region query must then visit it even when the ordinary base ink
misses the clip. Selection, caret movement, a clicked reading and
a hyperlink must resolve to the original base. The reading remains
available to assistive and semantic consumers.

Keep the flags for a requested orientation on their own spans.
Pass explicit upright, sideways and tate-chu-yoko through the
existing Rust CJK units. Keep the automatic digit rules. In the
existing host, a ruby-bearing paragraph always selects CJK
composition, even if its first base contains Latin letters. Tabs
in that route become word spaces. Keep unannotated prose on its
current path and test the difference with paired controls.

The existing measurement kernel has the classes, character
spacing, prohibition rules and line fitting. Extend its native
input to admit measured annotations, with a plan per annotated
span. Keep the ordinary path free of a second interpretation of
the source, a new object for each character or a second solver.
Resolve widths with neighbours and recompute allowances at actual
line edges. A long reading must not split an indivisible base.
Draw an annotation with shaped glyphs, using the same display
list interface for CPU, GPU and file writers. The native VDT must
retain enough information to inspect the annotation or render
it without looking up Markdown. Keep the previous binary segment
format and its capability checks until an explicit extension
carries the same information.

Track line projection, native glyph coverage, displayed readings,
positioning and source coordinates separately. A paragraph without
reading ink can have the correct line breaks. The one imported
Latin example remains verbatim, alongside clean Japanese, Chinese
and mixed prose. A family registration is verified byte for byte
before comparing results. No font discovery is needed by the engine.

### Reading cache and ownership

The composer retains shaped, local labels for a single resolved
annotation style. The budget counts at least eight bytes per entry,
up to 1,024 bytes of label text in total, and rejects individual keys
longer than 128 bytes. These limits apply to input keys, not total
resident memory. The style, size variant, orientation and exact text
participate in lookup. Asking for mutable access to the typesetter
or dictionaries discards the cache, as does `clear_cache`. Never
cache a base position, source span, neighbour allowance or break in
the label. Prior snapshots retain their own glyphs. Two labels can
share one shaped line even when their base intervals and positions
differ.

## 146 · Encode the actual writing mode of each PDF run

**Decision for #2530 and #2528.** An upright glyph in a vertical
line needs a vertical PDF text resource even when a horizontal
text matrix can put its outlines in the right place. The original
Rust control gave Poppler four columns in reverse order. Raw content
order and MuPDF already agreed with the logical text. Changing just
the writing mode and compensating for the PDF origin in memory fixed
both Poppler reading orders while leaving all rendered pixels intact
at 72, 144 and 288 dpi. Repeating the experiment with the annotations
attached gave the same result.

Create the `Identity-V` Type 0 resource on demand. Share the
descendant font, widths, embedded program, CID sequence and Unicode
map with the horizontal resource. Use the standard default `DW2`
values, 880 and −1000. The horizontal component of the position
vector is half the encoded glyph width. Translate that vector through
the glyph's linear text matrix before setting the pen. See the
[Adobe PDF Reference, CIDFont glyph metrics](https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/pdfreference1.5_v6.pdf#page=424)
and the [1.x vertical font adapter](../../packages/postext-pdf/src/verticalFonts.ts).
The VDT continues to specify all glyph origins, including offsets in
the actual font. Never rotate or advance the glyph a second time.
Keep horizontal text in a vertical line, combined numbers, horizontal
form appearances and turned Latin runs on their horizontal resource.
No vertical resource is needed for an ordinary horizontal book.

Create one `Ruby` structure per annotated base. Place its `RB`
and `RT` under the same logical owner as the base, including any
link. Assign their page content references in paint order. Keep the
authored pronunciation on the `RT` and the real glyph Unicode in the
font. Suppress the extra pronunciation only in plain text extraction.
A reading can extend beyond the line or base. Include its ink in the
link hit area and record the intentional expansion separately from
page artwork. Validate structure, pixels, links and both text readers
independently.

Retain the vertical glyphs produced by the shaper when the font
supplies them for upright kana. The test font maps の from 120 to
469 and た from 108 to 457 through both `vert` and `vrt2`. Comparing
the actual contours embedded by the two writers confirms that the
old export selected the nominal forms for these characters and used
vertical alternates for the brackets. Keep this delta visible, and
test against the source font's substitution table. Relevant references
are the [OpenType vertical feature definitions](https://learn.microsoft.com/en-us/typography/opentype/spec/features_uz)
and [Unicode vertical text layout](https://unicode.org/reports/tr50/).

## 147 · Admit a reading edit through the original source map

**Decision for #2531.** On isolated Japanese sheets, the current
fallback already retains all neighbouring pages. It still plans the
whole book after an edit to a reading. The narrow paragraph path
declines before measurement because a pipe may delimit table cells
and brackets can introduce a link. The [5,000-page control](BENCHMARKS.md#editing-an-annotated-paragraph-before-2531)
shows why retaining page objects is insufficient.

Keep the hard block boundaries and independent paragraph tests.
Use the normal parser on the prospective paragraph. On both revisions,
require each newly admitted delimiter to belong to a compact reading
or a ruby directive whose simple base is covered exactly by the
parser's ruby spans in the original UTF-16 map. Validate attributes
against the inline typography settings. Decline nested syntax,
unrelated brackets, link destinations, block objects, declarations
and markup with ambiguous ownership. The gate grants permission to
reuse context. Only the parser resolves syntax. Use its result for
all source text, styling, measurement and placement.

Reuse the native checks for diagnostics, row height, baseline, break
sensitivity and available measures. Run the normal wider pass when
those checks fail. Compute damage from both revisions, including
reading ink outside the base. The speculative paragraph has no
committed chapter range. Its local geometric association is useful
even when the final page boundary might change.

For a session client, add an optional `rubyReadings` capability, a
revision-checked `readings` operation and the same projection in
detailed lines. Report the logical paragraph base separately from
the source span. The displayed reading may differ from authored
text because of kana substitution. Use local glyph clusters for
its shaped parts. Reuse the same glyph schema, line-space ink and
physical offsets at every binding. A detailed base run can name its
reading by index. The page summary and plain line request remain
small. The Rust API continues to borrow the VDT directly.

## 148 · Paint a pronunciation after the complete base line

**Decision for #2530.** Preserve one `ActualText` span for the 1.x
base line and its text state at both boundaries. This
keeps punctuation compression, justification, tracking and intentional
spaces under the same extraction contract. Draw the base segments in
logical order. Record the positions, colour, language and `Ruby` owners
of the pronunciations until the end of that line. Draw them in their
original relative order in a separate span whose plain replacement
is empty. Give each `RT` its own pronunciation in the structure tree. A `Ruby` retains its `RB` then `RT` in the structure
tree even when their page content identifiers are separated.

The [original files](baseline/reading-book.json) repeat 書いた。 and
a final 。 in MuPDF. Its [structured text device](https://github.com/ArtifexSoftware/mupdf/blob/master/source/fitz/stext-device.c)
tries to associate the replacement with glyphs in each text object,
including matching prefixes and suffixes. A reading painted between
two bases can consume replacement characters before the suffix arrives.
In a stream experiment on both axes with PyMuPDF 1.27.2.3, a nested
empty replacement inside or around `RT` dropped base characters in
Poppler and duplicated several suffixes in MuPDF. A property on the
`RT` itself also duplicated text. Delaying the reading until the end
of the line within that same span fixed character recovery. A stricter
comparison found that Poppler shortened the first 180 pt box to 108 pt
and added indentation in layout mode. The last painted glyph controls
the end of the inferred box. Closing the base span first and opening a
sibling for the readings preserves all the original word rectangles,
including the leading punctuation on the second line.

Use this paint order in block and resource text. Keep the existing
font, link, spacing and tagging paths and the source of the base
string. No supplemental invisible text, normalisation of duplicated
words or extraction-specific changes to the editorial model. Test
structure order separately from physical drawing order and compare
the glyphs and raster with the original artwork. The Rust writer
continues to use the same ordering for native reading ink under
[decision 146](#146--encode-the-actual-writing-mode-of-each-pdf-run). This compatibility fix can disappear
with the 1.x writer once the replacement gates pass.

## 149 · Open a part on a scoped first sheet

**Decision for #2533, #2494 and #2474.** The part fence already
contributes a level-zero contents target to the outline. Keep its
authored block as the identity of the divider. Retain the trimmed
number and title, the local title range and the palette. Resolve
the range through the same attribute scanner that maps frame titles.
Store it relative to the block so preceding edits do not stale an
absolute address on a shared page. Preserve hidden marks without
manufacturing an editable visible title.

Emit a flow boundary for a visible opening and an independent
deferred boundary at the end of its body. The former counts as
occupied even without paragraphs. The latter is consumed by following
content, so a last divider needs no trailing leaf. Use the existing
physical parity and blank reasons. Resolve numbering and destinations
on the real page, including empty dividers. Propagate the part to
the preceding parity leaves and through later body pages until a
new mark takes its place. Header and footer text for such a page
depends on the mark even when the page contains none of its blocks.

Measure body paragraphs and list markers with scoped style overrides.
Use a single unbalanced first frame at the part margins. Subsequent
pages use the ordinary page geometry. A first frame can be taller
or shorter than the book frames. A height cap cannot enlarge the
ordinary frame. Use a first-page configuration in the existing flow
solver, including its line splitting, heading lookahead and retry
rules. Preserve the existing uniform entry point for ordinary flow
and WASM callers. A continuation must not skip or duplicate a line.

Keep layout, drawing and source mapping separate. Use the native
page furniture for positioned part artwork. Keep a visible opener
distinguishable from an inherited mark, so a reader can expose the
heading once and skip repeated furniture. Compare the body, artwork,
folio, provenance, hit regions and actual publication independently.
An exact content rectangle alone cannot close #2533.
## 150 · Give the divider one semantic location

**Decision for #2533, #2494 and #2448.** An opening is a source
heading even on a sheet with no body fragments. A page decoration
alone has no `Location`. It cannot be the target of an index link,
participate in source selection or appear in the accessible reading
order. Create a heading fragment for the paired opening fence. Put
it at the front of the physical fragment list, outside the body
column's fragment indices. Its source block is the fence itself.
One ordinary block location now serves the native interaction API,
the contents entry, links and navigation.

Group the positioned elements into an opening band on the page.
Each text element points into the heading's line array. The logical
heading carries the authored part number and title once, even when
a design repeats the title or substitutes another number format.
Only glyphs derived from the title have editable source clusters.
Decoration text and clipped ellipses have no editable characters.
Retain panel fills in the existing furniture and paint path. Share
the line shaper, glyph positions, clipping, page axes and fonts with
the rest of the publication. Exclude the opening from body-flow
projections in the 1.x comparison and compare the band separately.
A running mark has no band, creates no heading and cannot add a
duplicate navigation target.

Track separate checks for semantic and physical output. Passing
the measured rectangles does not establish reading order, link
ownership, caret positions, tagged PDF or print fidelity. New design
kinds need their own controls and unsupported artwork must remain
visible in diagnostics.

## 151 · Separate outline depth, reading level and reserved rows

**Decision for #2533, #2494 and #2448.** An opening is at level
zero in the navigation tree. Each subsequent top-level chapter
belongs under that opening, including across source files, until
the next visible division. A part and a chapter each introduce
top-level content. Keep H1 for both in the document structure
and calculate navigation depth separately. The reference book's
PDF outline and both EPUB tables of contents agree on this rule.
Its PDF structure and reflowable spine also agree on H1. Preserve
ordinary per-file behavior for books without a divider.

A part row in a generated contents list reserves one flow line.
Its design can paint several lines, a folio and independent
decoration. Replacing the flow line with those separate elements
would change pagination, line identities and the number of link
targets. Keep the reservation, attach the placed design to the
generated row and paint its lines under the row's single owner.
Keep geometry in the fragment's coordinate system until its
existing transform applies. Share the opening's number and palette
resolver. The row text must use the destination's folio even if
the current page has a different label.

The [pre-migration book](baseline/part-publication.json) tests
navigation, title ink, page geometry, link ownership and spoken
text separately. Empty link text can survive format validation.
Check the decoded artifacts as well as running the validators.

## 152 · Measure literal code before selecting line breaks

**Decision for #2535, #2474 and #2445.** The configuration for
an inline example is optional. Only activate it when the edition
supplies `codeStyle.inline`. Use the family on the fenced code
style as a fallback. Resolve the size from the surrounding text,
including a callout, a heading or a named frame. Keep the existing
ordinary-text path in editions that omit the option.

A styled example is a sequence of shaped words. Its spaces and
some existing hyphens are legal line endings. On a given line the
sequence shares one background and two outer edges. When the solver
keeps adjacent words together, charge the width of the intervening
separator less the two inner edges. That correction can be negative.
It has no justification stretch or shrink. Drop it at a break.
Each remaining half then has its own complete border. A single
indivisible label fails the narrow controls. Painting a border around
each word changes both the width and the appearance of a wide line.

Keep original UTF-16 intervals through the existing line solver.
Reuse positioned glyphs in the public line and attach the box as
decoration. A native reader must be able to query the letters and
select a substring. A single replacement cluster for the entire
example would lose those boundaries. The same geometry must feed
the display list and export. Preserve the style, link owner, nested
emphasis, logical text and original source when a piece moves to
the next line. Explicitly test differences between requested and
installed faces, ink and line advance. A correct offset alone does
not imply the correct glyph was painted.

The [control](baseline/composed/inline-code.json) records the
pre-change measurements. Each 1.x input and observation is pinned
independently of timing noise. Keep the existing composed guide
and its separate named-font trace as integration checks.

## 153 · Preserve line choice when justification would leave a large gap

**Decision for #2536 and #2535.** The 1.x threshold in
`knuthPlass/constants.ts` is 3. It applies strictly above 3 on an
otherwise justified non-final line. Store the required ratio as
a separate observation. Keep the chosen words and discretionary
ending, restore normal spacing and undo only the tracking added
by the solver. Retain the author's own tracking. A comparison of
unadjusted widths misses this difference. Test actual positions
and report each affected line on its final page with the source
where available. A measurement trial discarded by the solver
must never create an author-facing diagnostic.

A separate control in the same [capture](baseline/composed/loose-lines.json)
checks the factory Note. Its default geometry is expressed in em.
Resolve it with the local paragraph, just like an explicit Note that
omits the body fields. Use the edition's actual declaration when it
is present. A serialized factory example includes already resolved
text, list and title defaults belonging to a different edition.

## 154 · Index line findings by their final sheets

**Decision for #2536 and #2446.** A solver may try many widths
and line counts before it commits a paragraph. A loose-line
finding belongs to one placed line. Keep its ratio next to its
glyphs and store the number of such findings in the page
sequence. Reuse its subtree totals, which currently carry zero
source offsets for pages. Give the sequence a private additive
type parameter. Block sequences keep both offset units.

A snapshot exposes the existing parser and composition findings,
then the final line findings in sheet and reading order. Count is
constant time. A single lookup descends the page index and visits
the lines on one sheet. Only consumers requesting the whole slice
pay to build and cache all the messages. Local recomposition
recounts replaced pages and drops a cached slice even when the
edited source has the same length. Earlier snapshots retain their
own caches. The index of protected parser ranges stays independent.
A new line warning must not disable the next local edit.

Check adding, changing and removing a finding against independent
compositions including its page and both source units. Retain the
[cost without these findings](baseline/composed/line-findings.json)
as an explicit baseline.

## 155 · Keep word fitting separate from shaped glyph advances

**Decision for #2537, #2444 and #2474.** A plain emergency
break has two measurements. For the first nine characters of
`countryside` in EB Garamond at 12 pt, `measure/plain/prepare.ts`
assigns 43.332 pt to the box. The display list shapes the prefix
as a run and paints 43.092 pt. At a 43.33 pt measure the 0.005 px
fitting tolerance even changes the selected prefix.

Retain a fit cursor across continuations of a forced plain word.
For a short word, accumulate independent graphemes. For numeric
sequences admitting division, use the preceding pair. At 80 px
or more compare the isolated sum with the shaped word, test pairs
next, and allow prefix reshaping only up to the 1.x bound of 96
graphemes. Retain the adjustment for the first grapheme after a
cut. Never remeasure the entire unplaced suffix on every line.
The cursor determines which text fits and its logical width.
Shape the actual run to determine the ink. Keep this distinction
when a short suffix shares its line with another word.

A number that `measure/rich/numbers.ts` protects keeps its value
even if overset (#1549). Joining words, nonbreaking groups,
dictionary exceptions, combining marks, styled runs and long
identifiers have separate [controls](baseline/composed/forced-words.json).
Changes to these routes require inspecting the original painted
text as well as the box, separators, source intervals and breaks.

## 156 · Keep a complete number legible under overflow

**Decision for #2538 and #2537.** Match the number grammar in
`measure/rich/numbers.ts`. Keep a number that cannot fit on a line
intact. Prefer a break at an existing no-break separator inside an
overwide group when possible. Never insert a hyphen inside a number.
Use a bounded, single-pass reader for the signs, currency, digit
groups, exponent, unit and closing marks. A slash in a short unit
and a sign in an exponent are part of the numeric token. A range,
a date, a scholarly identifier and a plain long word have their
own rules.

Store the cause of the overflow on the native line and expose its
final `LineId` with the indexed finding. The caller can resolve the
same ID to its resource target, cell or note and local source range
with the existing editing API. The chapter range continues to mark
where that resource was placed. Keep references local to the current
snapshot and avoid a second copy of the project or a parallel table
of source offsets.

## 157 · Give identifiers and authored spaces explicit break rules

**Decision for #2539, #2538 and #2537.** Measure a DOI or URL
using the joints in `measure/rich/syllables.ts`. Keep the scheme
and the beginning of a DOI intact at ordinary breakpoints. A
single slash can end a line. A dot, hyphen or query character
can open the next one. Distinguish such opportunities from
emergency hyphens when no normal piece can fit. Typed text and
link destinations must survive a break. Do not fetch a URL
or resolve a DOI during layout.

In 1.x plain text the character spaces U+2002, U+2003, U+2009
and their relatives can ride with the preceding text, including
at the end of a line. In a styled phrase they may be word spaces.
Neither path permits arbitrary removal from the original source.
Preserve existing behavior for ordinary separators, unbreakable
numbers, fixed gaps and inline code. Check both measured and
painted positions. A run boundary difference can be observable
even when the total advance matches. Keep the original hosts
and the [before projection](baseline/composed/word-joints.json)
as independent evidence.

## 158 · Expose measured segments alongside shaped glyph runs

The 1.x display list can record three intervals for the word
`countryside`. Its PDF exporter joins the pieces before drawing
(`packages/postext-pdf/src/pdf-backend/text/wordPieces.ts`).
A break opportunity can even lie inside a single ligature in
`office`. Splitting the glyph would change the painting contract
of [decision 013](#013--distinguish-source-caret-edges-and-painted-ink).

Expose a borrowing `Line::segments` iterator over the measured
intervals. Each segment refers to the run that paints it. Keep
the display byte ranges and the inline advances of unused joints
on the owning line. Use sparse storage, share it between snapshots
and preserve the existing run and glyph arrays. A consumer can
walk the intervals without allocating. The positions describe
the breaker's budget. They do not imply independent outlines,
a new caret stop, a source code point or safe reshaping of the
substring. The run carries the hyperlink target, face and style.
Use the whole glyph stream for raster, SVG and PDF output.

Test a cut inside a ligature and one at a kerned pair. Verify
that a line's intervals partition each run's text and budget.
For the original control files, record both the shaped-run view
and the segment view. Keep the 1.x expectations frozen and keep
the historical glyph projection available independently.

## 159 · Preserve a printed character space after a forced split

A greedy split can leave a printed em space as the first or
only character on the next line. Consult the next written unit
before consuming a character space in the 1.x source walker.
Keep the ordinary collapsed separator, hidden opportunity,
forced line break and editing rules. Use the actual source
ranges in the Rust VDT. Check the original offsets separately
from the corrected 1.x observations. See #2540 and #2480.

## 160 · Give a hanging ideographic space its full advance

When the plain word breaker admits a word because its final
U+3000 can hang past the measure, distinguish the width used
for fitting from the advance of the complete text. The logical
box excludes only the hanging width actually used. The glyph,
caret endpoints and source interval keep the entire character.
Use the extended measure when justifying or aligning that line.
An ordinary space must not acquire negative width just because
the line ends in a hanging space. A required ratio above three
still triggers the existing loose-line rule.

Use the 1.x line span with the original direction and alignment
for this exception. Respect any narrower width beside a picture.
The choice of this span belongs to composition. PDF, Canvas,
HTML and hit testing should not infer it from the substring.
In a proportional word with only U+3000 outside the Latin text,
measure the letters and the actual space. Reserve CJK cell
geometry for actual CJK text. Preserve the prior mixed-style
and CJK line choices. Record any other change as a difference
against the original [control](baseline/composed/hanging.json).

## 161 · Align on ink and edit the full advance

Use the same terminal tracking allowance for aligned editing
geometry and for painting (#2542, EF-153). Keep line and run
advances. Account for the last applicable segment override, the
line's tracking and the block's tracking, including negative
tightening. Include the resulting allowance in placement reuse.
When the final caret lies beyond the box, hit it in the existing
second pass for overhanging glyphs. An actual adjacent block
still takes priority. The logical source boundary does not move.

## 162 · Preserve measured words across a fallback space

A proportional word ending in U+3000 can have its letters in
one face and its space in another. Substituting a missing glyph
or dropping the space would lose the actual font coverage and
source mapping. Keep every glyph run. Mark a continuation only
when the composer groups the space with a neighbouring word
interval. Preserve the actual style, link and direction boundaries.
The fitted width of a hanging space follows ADR 160.

Expose the complete borrowed run slice on a measured segment.
The existing singular `run` identifies its first face. Always
draw the original runs once. A measured boundary can still fall
inside a ligature (ADR 158). The geometry API uses the original
source clusters and advances in either case. Keep this metadata
in the native layout without an exchange round trip. A solver
may reuse the same shaping when its line choice leaves different
word intervals on an otherwise identical line.

## 163 · Carry a code link through its visual lines

A Markdown link can own one or more inline code intervals.
Preserve existing URL resolution and filtering for ordinary
hyperlinks. Keep the link attached to the text through measurement,
including any separator between pieces of the same example.
Changing the destination must leave the line widths, fonts and
source intervals intact.

Use the whole visible code box as the hit area on a painted
line. A label that wraps has one area on each line. Keep the
surrounding punctuation and adjoining unrelated labels separate.
A reflowable book keeps the link around its continuous text.
In tagged PDF, check the text owner and the annotation object
reference together. Format validation alone failed to detect
both lost targets in the [original example](code-labels.json).

## 164 · Distinguish the outside fill and the stroke center of a label

A label with an inside border has two outlines. Its background
reaches the outside edge, even when the ink of the border is
transparent. The stroke runs half its thickness inside that edge.
Subtract the same inset from the corner radius, clamping at zero.
Only a zero thickness permits the two outlines to coincide.

Retain curves with the immutable box. Emit rectangles directly
for square corners. Keep the unshaped palette square on its
original single rectangle. The styled swatch and the text
label follow the outer fill rule in the existing PDF and
Canvas painters. A wrapped label measures a fresh width before
constructing its contours. Repeated labels can share the paths
without sharing text offsets. Screen and publication backends
must draw the same paths from the display list.

The [linked book](results/publication-code-labels.json) captures
the original inset of 0.15 pt on all 14 native fills. Compare
path coordinates and text independently of antialiasing. Keep
the original glyph placement when changing a background.

## 165 · Compare alignment on the sheet and editing at the glyphs

An edition's body and paragraph `textAlign` values are expressed
in its flow. Treat `left` and `start` as the start of the paragraph,
`right` and `end` as its end. Resolve an override on the paragraph
before choosing the physical edge. Keep explicit physical
`Alignment::Left` and `Alignment::Right` for Rust callers that
position objects, furniture or labels in a fixed local frame.
Never mirror an entire run of Latin glyphs to obtain right
alignment. A justified line owns its own spacing.

A sideways label in vertical composition follows the alphabetic
baseline of the surrounding style relative to its central axis.
Keep the caret and highlight centered on the line. Apply the
fragment transform only once. Compare the 1.x painted label after
rotation around its text item's center. Keep the unturned positions
in the existing placement corpus for diagnosis.

A label's internal glyph clusters and source ranges remain
available even when its surrounding paragraph needs a single
embedding level and one atomic measurement. Avoid replacing a
strong Latin example between Arabic words with a neutral that
can reverse the two neighbouring words. Keep explicit formatting
controls inside the label from escaping into the surrounding
paragraph. Test with both paragraph base directions.

For editing, test the box and each actual glyph boundary
separately. The 1.x caret model can distribute the whole padded
width evenly over four letters. The native text cursor must
track the actual shaped letters. Padding belongs to the label's
border and link area. Preserve the source byte of the last
letter independently of a following Markdown delimiter. Record
these differences in the raw comparison.

## 166 · Keep a label's natural offset in logical order

For #2535 and #2545 expose `CodeBox::natural_start` in addition
to `CodeBox::start`. The former sums the measured advances of
earlier segments of this line in reading order. It excludes
justification, visual reordering, frame position and paragraph
alignment. The latter is the position used to draw the label,
relative to the aligned line origin. Use `PlacedLine::code_bounds`
and the fragment transform for a hit or a link on the sheet.

Record the prefix while assembling the logical line. A piece's
last byte is the next piece's first byte or the length of the
line. Reuse that slot for the prefix so lines without examples
need no additional scratch space. Do not recover the value by
subtracting the width of stretched spaces from a visual pen.

The 1.x placement trace is in each painter's unturned frame.
For a 90 degree text item rotate the measured origin back around
the item's center when comparing this trace. The separate physical
comparison applies the forward transformation on 1.x and queries
the native sheet directly. Keep both controls and their digests.

## 167 · Distinguish the printed endpoint from the source insertion point

For #2543 retain the original UTF-16 range and UTF-8 byte mapping
of each printed glyph. Do not assign delimiters, link targets or
unprinted edge spaces to the last glyph. A selected suffix with
no ink contributes no rectangle. A visible em space or nonbreaking
space still has two edges and its own selection.

A text click at the end of ordinary prose names the insertion point
after the block's closing marks and trimmed suffix. Keep the
stroke on the last printed character's edge and respect that
block's source extent. An explicit caret query inside a trimmed
suffix may use the same stroke without changing its requested
insertion address. Do not advance to the following paragraph or
walk a different page to find a matching coordinate.

At a gap between displayed characters, respect affinity. For
example, after closing marks and before a retained em space, the
upstream caret can be on the preceding word and the downstream
caret on the space, even at opposite ends of a bidi line. The
source map determines the corresponding plain boundary. Preserve
the more specific padded code hit from ADR 165. Avoid projecting
the end of a generated reading, reference, caption or resource
onto unrelated Markdown. Test lists separately because their
parser owns the prefix and applies different line-end rules.

## 168 · A forced cut does not turn a fixed character into word glue

For #2543 and #2540, use the prepared character's break class
through the end of plain line construction. A standalone full
cell such as U+3000 and the suffix of a split text segment such
as U+2003 keep their measured advance. Preserve its face,
selection and corresponding source range even if it is the only
painted character. If an ordinary word space precedes the cell,
only the ordinary space may stretch. Apply ADR 160 independently
when the last cell actually hangs past the nominal measure.

The previous greedy path classified the visible slice again by
trimming the string. The native fallback explicitly reclassified
a detached em space before another word as a separator. Both
produced a required space ratio of 5.456666666666667 on the
line `\u2003ink` at 28 pt. That line has no adjustable gap.
Keep both original findings recoverable under the old digest
and check their removal independently of the source changes
in ADR 159. The measured intervals must still distinguish the
cell from the letters that follow it.

## 169 · Reuse the production line-break ABI in corpus replay

For #2547, a record describes the exact paragraph passed to
the search. Extend the existing ten-number item format. The
penalty slot on glue holds its break cost. Keep the final forced
penalty and the elastic filler distinct. The declaration of a
box's own stretch remains separate from an ordinary word space.
Older records without a cost still read as zero. Historical
mismatches are evidence and must stay reproducible.

The reference replay must call the TypeScript implementation
explicitly. Run each WASM search through the production adapter
with only the looseness mode varied. For ladders and other hyphen
rules, record the normalized costs passed to the kernel. For
repeated line edges (stacks), keep the exact edge ids and reaches
from that adapter for Rust. Keep the minimal box text and
separator flags needed to reconstruct the TypeScript edge test
only when stacks are on. These local debug dumps can contain
source text. Do not publish a dump of a private document.

A record with active rules and missing inputs must report the
omission. Use the normal two-pass algorithm for a strict replay
gate. Report the single-pass research variant separately, since
its response to a requested line count can legitimately differ.
Neither the corpus reader nor the benchmark chooses the breaks
on behalf of an implementation.

## 170 · The final stretch completes a line and cannot start another

For #2546, treat zero-width, positive-stretch glue with no shrink
immediately before the final zero-width forced penalty as part
of the paragraph terminator. Keep its width and stretch in the
prefix sums. The forced penalty is the sole candidate of the
pair. Apply this in both Rust searches, before evaluating
demerits, and in the TypeScript fallback. This also applies to a
request for extra lines or an obsolete fixed choice on the filler.

Do not filter the resulting VDT, discount the short-line penalty
or drop authored hard breaks. A visible separator, an internal
stretch, a discretion with its own advance and a following
non-forced penalty must retain their ordinary behavior. Use the
existing forced-break semantics for the closing penalty. Keep
the original corpus records available and check each changed
page assignment, source interval and stroke.

## 171 · Discretionary breaks and a trailing ideographic space

For #2543, a word with an internal soft hyphen can also carry a
U+3000 in another face. Keep its optional printed mark, the bare
opportunity after the space and the word's natural advance separate.
Use the same face selection for a whole word, a prefix and the rest
after a break. A prepared advance for a whole unbreakable word is
insufficient here. Reuse the word cache for the measured prefix and
each full-em character. Leave script-specific or unverified pieces
to the existing shaping path.

Formatted text uses the CJK line-break table at the cell boundary.
An emergency division inside Latin letters can carry a hyphen even
if the word ends in a full-em space. A division immediately next
to that space carries no extra mark. Spaces on the horizontal plain
path retain their separate optical rules from ADR 161. A fallback
face can produce several glyph runs for one measured segment. Keep
the source, glyph and measured intervals distinct in the public VDT.

Exercise short pages and repeated divisions without replacing either
the existing 1,008 observations or the narrower controls. Report
legacy inconsistencies between the remaining advance and the glyphs
that actually paint. Do not repair those by silently stretching
individual glyphs.

## 172 · Remeasure the remaining letters after a forced division

For #2548, a CJK opportunity elsewhere in a token cannot justify
carrying a kerning adjustment between Latin letters separated by a
line break. Reuse the bounded remainder measurement from #770 for
horizontal text with ideographic spaces. Retain the CJK break
positions, the width of cells outside that letter run, the tracking
and the width of any later discretionary. Do not introduce a
second hyphenation algorithm or infer the space width from a
hardcoded em. Keep the existing rules for vertical composition,
joining scripts and actual CJK punctuation.

In EB Garamond at 12 pt, `bove` measures 21.576 pt. When cut
between `bo` and `ve`, the letters measure 12.120 and 9.636 pt.
Subtracting the prefix leaves a spurious −0.180 pt. The same
effect can reach a separate full-em space after a further cut.
Check the cuts with independent isolated measurements before
checking the original digests.

## 173 · Test paragraph shortening before emitting final ink

For #2549 the paragraph compositor owns the acceptance rule. A
shorter setting must save exactly one line, remove the short final
line, stay within the ragged-line budget and respect the larger of
the original and configured word-space limits. Keep the existing
tracking steps and the restriction on joining scripts. The rich
measurer already returns the last-line flag and space ratio used
by the ink builder. Apply the same loose-line rule to those fields.
A zero-segment row cannot add an output line.

Keep natural setting, public looseness requests and final glyph
placement on the production route. Allow the rich path to decline
ink for a losing automatic trial. In paragraphs with authored
breaks, run the existing line-count search over compact per-line
results. A changed count can move all later insets. Only a
successful combination is worth a full replay. Specialized paths
that need ink to decide their line count can still supply fully
placed lines. Keep their error handling. Compare the selected
paragraph to complete candidate composition through the public
API, including exact glyphs, runs, source and space decisions.

This change concerns materialization only. #2550 tracks a separate
cost in the shorter-line search. Do not silently substitute the
fast natural setting when a shorter one would pass the quality
tests.

## 174 · Preserve exact shorter settings with a checked line-count limit

For #2550 keep the complete negative-looseness search as a
reference and a fallback. Once all following measures, fixed
positions and avoid rules are independent of line number, candidates
at the same break can take the same future breaks. Keep several
successive counts starting at the smallest such line count `m`,
and every earlier nonuniform count. Beyond this range retain the
cheapest candidate per fitness class to bound the competing cost.
Do this after all offers for a position. Preserve original order
among every retained low-count candidate.

Two facts make this check possible.

1. A longer prefix at the same position can never catch up to
   the retained range. Every legal extension of that prefix is
   also available from `m`, even when the two have different
   fitness. At the next break the smallest uniform count is thus
   at most `m + 1`. Inductively the same gap or a larger one
   remains. Replacing a prefix by a cheaper one at its own count
   does not invalidate reachability.
2. Within the longer range, prior fitness affects the next cost.
   Retain one minimum per fitness. At a given break the hyphen flag
   is fixed, so the cost of a consecutive hyphen also agrees. A
   shared suffix adds identical demerits. If the best longer result
   ties or beats the retained minimum, repeat the complete search.
   With a strictly cheaper retained winner, its requested shorter
   count also lies entirely in the exact range. The existing final
   gates then see the original spacing, fault counts and tie order.

Disable this reduction where a stack or a longer ladder can change
future costs, or the search needs the exact history cap. Keep the
fallback for an irregular ending and for arithmetic that cannot
certify a minimum. This rule makes no assumption that a merged
natural search will choose the same chain, or that longer lines
are inherently worse. Keep TypeScript and the single-pass reference
available for exact differential checks.
## 175 · Fit pictures in the space shared by their neighbours

For #2551, follow the template's order for competing requests. A
short frame can ask all the pictures in its group to scale, including
its own. In a repeated grid the boundary is one occurrence. In a
module, use the local group if it exists and the enclosing module
otherwise. Neither a shared file ID nor a placement anchor grants
access to another group's pictures.

Use the triggering frame's minimum, growth and continuation policy.
Test the minimum first, retaining that trial if the frame is still
short. Otherwise find the largest fitting step by bisection. A later
request replaces the earlier scale relative to the **original** body.
For a frame that goes on, undo changes that it alone requested.
Never shrink the caption or note as a side effect of a picture trial.

At fixed measure, keep the already composed words and the original
body depths. Evaluate trial sizes through the same group solver as
the final frame placement. Only move ink for the chosen scale. Keep
the arithmetic path for an isolated fixed box. Constrain the number
of trials and check cancellation before resolving another set of
boxes. Changing an exclusion, a story cut or a receiver requires
checking the resulting text geometry as well.

The controls compare frame rectangles, line geometry, source ranges,
continuation and overflow separately from inner image, note and
caption positions. A matching placeholder does not prove a matching
picture. A caption text mismatch caused by the project's resource
type catalog is a separate failure (#2552).
## 176 · Keep the counter, reference and printed caption distinct

For #2552, retain the authored catalog and compute the effective
type separately. Complete partial types from their localized built-in
record or the custom type's name. Add video, music example and
unnumbered defaults for matching resources where the project left
those types out. An otherwise unlisted type has no number entry. A
declared empty numbering template has an entry with an empty number.

Store the counter result once. A reference can still print a number
when the caption prefix is empty. A missing entry yields `?` for an
automatic inline reference, while explicit reference text takes
priority. Join a reference to its number only when both are present.

Build the caption from the prefix and number separately. No prefix
means description only. Without a number, trim the end of the prefix
and honor its existing punctuation. Use the configured separator for
a numbered prefix. Share the resulting content through layout,
measurement, painting and publication. Keep the actual picture
target addressable even when the caption has no printed label.
Test the counter and the resource line independently, since either
can look correct while the other is wrong.

## 177 · Resolve permission to elongate before choosing insertion points

For #2553, use the publication's likely or explicit script to turn on
automatic kashida. A local language for shaping, paragraph direction
or the mere presence of Arabic text cannot stand in for the document
locale. A request for `auto` is explicit permission in any script.
Honor `none`, the local alignment, the effective face, the number of
points per word and the maximum length at each point. Preserve the
authored configuration on disk.

Keep one algorithm for finding and prioritizing insertion points.
Pass the resolved preset, count and pixel budget to the existing
rich measurement kernel. It can remeasure a changed word and accept
whole tatweels. The default 0.6 em budget can admit one in a
substitute face and two in the named face at the same size. Capping
the number of characters globally would lose this distinction.
A synthesized tatweel can change a word's ink and its caret edges.
It must not add a position to the source or remove a typed tatweel.

Use the 1.x publication runs as the reference for the physical
origins, keeping glyph distance, advance box, logical owner,
selection and the answer to a physical click separately testable.
In #2554 a valid stroke can round just outside the containing
fragment. Resolve that at the editing boundary. Do not round the
composed paragraph, alter the display list to match a click, or
make the document margin editable.

## 178 · Distinguish a pointer hit from an editing direction

At a change of direction, the end of one word and the start of
another may have the same physical coordinate but different source
offsets. For #2554 first consider the run under the pointer. At an
exact shared edge follow the order of the logical segments as 1.x
does. Keep the two affinities for keyboard movement. A user's drag
toward another line must still choose the nearest line. Include
points just inside each neighbour so roundoff handling cannot turn
a two-sided boundary into a single position.

A calculated caret center can fall a few floating-point steps beyond
the owning block. Give exact hits in other blocks priority. If none
exists, recover the edge with a scale-dependent tolerance in local
coordinates. This is separate from hanging punctuation, the visible
clipping of spreads and clicks outside text.

Keep `Highlight` pieces, their source ranges and directions. A paint
consumer can join adjacent regions from the same selection, page,
fragment and line if the bands coincide and there is no intervening
ink gap. Do not assign a single direction or logical source to that
union. Make this projection available to native callers without
copying or walking the document again.

### Visible spaces after a closing delimiter (#2543, #2554)

An RTL paragraph ending in a left-to-right word followed by a
visible space has another kind of tie. The downstream point after
the closing Markdown and the beginning of a preceding run can
be physically identical. Preserve the editable edge after the
delimiter when the final space is the only character beginning
there after a jump in the source map. The gap side still addresses
the space, the other side the run. Without a closing source gap the
logical-first rule applies. A padded code label owns its closing
edge including its padding. In horizontal LTR or vertical text the
adjacent gap starts just beyond that edge. Keep upstream and
downstream source queries distinct.

The 120 `--trimmed --suffix` controls from 831c0f127's two host
builds have digest
`36defdc9668a931d4af6f54263be32e67a070904d6483d30367a3b8b3e95131d`.
The previous `--trimmed` test probes only upstream. Do not edit
its reference. The downstream native test for `echo **red**`
followed by an em space or an NBSP requires offset 12. Both 1.x
hosts returned 0 for this point before the correction.

## 179 · Justify after the fallback breaker chooses a line

On the second sheet of the Arabic atlas, a closed en dash late in
the paragraph sends the whole paragraph to the general Unicode
breaker. The fast measurer declines overflow at a dash. The 1.x
coordinator still calls `justifyLinesWithKashida` on the reconstructed
lines. Native Rust only calls the equivalent routine inside the
fast measurer, so the first line can lose five letters' worth of
advance when a later line changes. An inserted tatweel has an
empty source interval. A typed tatweel keeps its own source.

For #2553, reuse the existing Rust justification routine and its
word measurements when the general breaker supplies the pieces.
Keep the effective preset, limits, direction, font slots, and
language. Justify a non-final eligible line once, after choosing
its original breaks and removing line-end glue, before recording
the advance and shaping the final ink. The original source remains
the authority for editing. Avoid allocating this work on unrelated
lines. Keep visual elongation separate from editing and reading
text, including on an incremental edit.

The original 1.x VDT separates three decisions. A word can break
at a closed dash without appending a character. This sets the
division flag but leaves `hardHyphen` false. An authored hyphen
retains both flags and a generated hyphen retains the first.
Do not infer either flag from a painted dash alone. Do not divide
a numeric range at its en dash or begin a continuation with the
dash in a closed word. Preserve the existing plain paragraph and
CJK break policies, including their different exchange flags.

## 180 · Resolve automatic frame heights from the accepted trial

For #2556, shrinking a frame changes the available text width in
local coordinates. It can also change the number of lines, the
height of a title, and the final height of the whole frame. Fixed
heights stay fixed. For an automatic height, use the fitted natural
height, subject to the same minimum, maximum, cell and page-edge
rules that apply on initial placement. A bottom anchor changes
the origin too. Anything referring to the frame's new bottom must
see the accepted rectangle before hit testing or paint.

Use the existing dependency-ordered geometry solver. A changing
constraint in a stack or repeated grid may affect other trials.
For an independent frame that only shrinks within the current
capacity, defer resolution until the chosen trial. Keep the
bounded scale search, overflow tolerance and whole-word preference.
Restoring an earlier trial must keep its own title, body, scale
and resolved bounds together. A failed trial must leave the
previous geometry intact.

## 181 · Carry the script of neutral text from measurement to ink

The full stop in the atlas license illustrates #2557. With the
same face, size and direction, shaping under `Latn` chooses a
different glyph and advance than under `Arab`. The 1.x PDF writer
reads a hint on the segment. Recovering a script later from a
string like `4.0` alone loses the context.

- Resolve document policy with the existing locale tables. In an
  RTL publication `Arab` and `Aran` select the Arabic number rule.
  An inline language change, paragraph direction or a language
  prefix is insufficient to identify that policy.
- Keep the `bodyText.scriptContext` opt-out independent from number
  direction. In the enabled case look for a supported strong script
  in the surrounding text before using the publication fallback.
  Keep the existing odd-level rule. Unhandled scripts have no
  fallback. Preserve the underlying UTF-8 and UTF-16 ranges.
- Use the existing Rust probe widths and tokenizer. Cache whether
  the cascade responds to the script on the typesetter, for the
  actual registered faces, features, size and shaping language.
  Registration or cache reset must invalidate these decisions.
  The common case of ordinary words should avoid unnecessary probes.
- Pass the selected context through the line and glyph runs.
  Shape the actual text in that script. The marker characters used
  for measurement own no ink, caret, semantic text or selection.
  A backend using positioned glyphs need not remeasure a word.

Keep source order, the order in which glyphs appear in the line
and the order of selection rectangles distinct in the oracle.
A correct union can conceal a change in the first rectangle used
for scrolling or a menu. The comparison must retain that failure.

## 182 · Share Unicode script data across both paragraph routes

In #2557 a letter outside the five scripts that select a
punctuation context must stop the search. An incomplete list of
BMP ranges can skip that letter, treat a supplementary letter as
two neutral code units or apply a Latin fallback to a number after
a Devanagari word. These are source properties, independent of
the presence of an outline for that character.

Use the `unicode-script` package already locked for shaping and
used by the engine's glyph runs as an explicit dependency of
`postext-measure`. This changes a dependency edge. It adds no new
package, system library, runtime or global language database.
Use its Script property, preserve Common and Inherited as neutral
and treat any unhandled script as a boundary. Consume complete
UTF-16 scalars in both directions. Keep the compact script codes
of the existing JS staging record. Recheck kernel size, host
captures, fallback costs and the Cargo consumer after the change.

Keep the supported marker set identical to the existing probe.
Testing Hebrew alone would turn absence of a positioning table
in otherwise ordinary Latin fonts into a false positive. Hebrew
can still be the selected context when a face is sensitive.

## 183 · Reuse the script between successive strong letters

For #2558 the 2,048 numbers in the initial measurement cost
10.55 ms with an earlier Latin word, 14.94 ms with a later one
and 0.72 ms with the probe disabled. Each query currently inspects
many of the same UTF-16 scalars again. A preceding eligible letter
wins for every neutral piece before the next such letter. Without
one the following letter or the publication fallback wins.

Keep the most recent interval and result per bidi parity on the
stack, scoped to a single immutable input and fallback. An odd
level ignores strong LTR letters. An unsupported eligible script
ends the interval. Keep the one-off entry point for callers that
do not traverse a paragraph. Check malformed boundaries and
compare forward, reverse and mixed orders with a scalar scan.

Capture both original hosts before changing the kernel. Check
line endpoints, natural widths and contextual glyph counts against
the same pin on every run. Alternate native binaries and include
ordinary words, both ends of a neutral interval and the disabled
case. Recheck full glyph placement on the multilingual corpus.

## 184 · Choose CJK spacing before resolving the visual order

The initial #2485 fix applies paragraph levels and line
reordering to the cell composer. A later word-breaker choice
prevents an unannotated horizontal paragraph on a right-to-left
page from reaching it. In the new series this changes the width
of `本 4.0` from 67.225 to 67.375 px with the registered Han
face. The adjacent product code `GP本4.0` loses two quarter-em
intervals. A page direction must not turn a CJK gap into a
Western word space.

Keep the test for the majority of CJK letters over spaces
between words, regardless of the paragraph base direction.
Retain the rich path when there are more word spaces or a tie.
Tabs, annotations and mixed directions keep their existing
contracts. Verify the cell breaks, glyph positions, source hits
and the public bidi levels for each line independently.

Continue reporting the unmodified VDT comparison. Some legacy
CJK lines omit a segment level and leave a terminal period on
the right. Also pin the results of `resolveParagraph`,
`lineLevels` and `visualOrder` with the same base direction and
publication number policy. A level omission is distinguishable
from a wrong direction. Keep the resolved levels in the native
tree, which editors need for caret movement.

## 185 · Use the script of the actual word fragment

The 1.x plain and formatted paths can produce the same ink but
differ on an unpainted space in the exchange string (#2559).
Keep that distinction out of the editor's source offsets and
the paint stream. The paragraph's language, face, break marks
and actual measure can affect which path is appropriate. Reuse
the face probe and existing fallback flags. Preserve the word
when it fits. Only measure and shape a fragment independently
when the selected break actually separates it.

A neutral part of a mixed word draws its script from the word
itself. An earlier letter in the same word wins, otherwise use
the first supported script in that word. An unsupported strong
script stops lookup. Separate words still use the paragraph
resolver. Keep the authored mark and the generated mark distinct
at a line boundary. Never count an insertion against the next
source character. Verify disabling the feature and a face which
does not respond to the script probe.

## 186 · Test the break policy and the selected shaper together

#2559 crosses two decisions. The policy determines whether to
offer a division. The script and face determine how to measure
the part on each side. In `CC Book–4.0 BY Novum` at 124 px with
both dash switches off, the whole word fits a fresh line. Do
not recover a prohibited division from the Unicode line breaker.
At 82 px the word exceeds the measure. A forced cut can put a
generated hyphen after an authored dash. Preserve ownership of
both. Use the same rule for width, paint and editor queries.

Keep the quick path for the host language and an insensitive
face when the word permits it. A face that responds to a
script change can need formatted measurement even if only
a potential remainder consists entirely of digits. Exercise
greedy, justified optimal and ragged optimal composition on
both faces. Test the actual lines from each policy independently.

## 187 · Distinguish a slash opportunity from an emergency cut

In both named copies of guide chapter 10 the last publishing
list item above the EPUB entry reads `PDF & PDF/X: accessible
PDF/UA or CMYK press-ready sheets.` Splitting `PDF/UA` at the
slash reduces the height of three cards (#2561). The ordinary
rule in [#1164](../../packages/postext/src/measure/breakRules.ts)
uses a minimum of three letters, marks or decimal digits on
each side. Adjacent decimal digits rule out the break. Use the
current UTF-16 boundary convention. Never split a grapheme.
Retain the separate punctuation rules for URLs and DOIs.

For a formatted word that exceeds an empty line, try an allowed
slash before dictionary syllables or an emergency hyphen. Leave
the slash in the head with its original source. Neither slash in
a doubled pair qualifies. Keep actual numbers together. Keep
the authored zero-width space independent from a discretionary
hint inserted by a dictionary. A disabled slash rule must stay
disabled when the Unicode boundary iterator runs.

Use measured segments to compare with the exchange display list.
A formatted greedy solver shapes an intact word together and
must charge the same advance when touching pieces remain on the
line. The optimal solver exposes its boxes. The plain solver
has its own Latin-1 pair boundaries. Check the original raw
run output as well as the segment projection. Preserve these
differences in the Rust layer so no host has to infer the
policy from glyph IDs.

## 188 · Apply the ragged zone to dictionary syllables (#2562)

An unmarked joint in a word, a soft hyphen supplied by the
author and a dictionary syllable can have different eligibility
at the same position. Keep these distinctions through line
selection, including after splitting off a prefix. A line with
a printed hyphen need not count toward the dictionary run limit.

Follow the [1.x defaults](../../packages/postext/src/defaults/text/bodyText/defaults.ts)
and [greedy selector](../../packages/postext/src/measure/rich/measure.ts).
On a ragged line with dictionary hyphenation enabled, compare
the remaining measure before adding the word, excluding trailing
space, to the resolved zone. Offer normal dictionary breaks
strictly above that threshold and only after fewer than two
successive dictionary endings. Keep zero distinct from the
default of three ems. The author, free joints and hard hyphens
remain eligible. Preserve the separate escape for an overlong
word on an empty line to guarantee progress. In the optimal
path preserve the [penalty attributes](../../packages/postext/src/knuthPlass/richAdapter.ts)
and leave line choice to the existing search. The ragged
threshold has no effect on a justified paragraph.

Inputs, modes and baselines are in
[conformance](CONFORMANCE.md#ragged-hyphenation-zones-2562).
Any new default must also pass the existing composition,
retained edit and publication controls.

## 189 · Keep the reason for an emergency word cut (#2563)

The [1.x contract](../../packages/postext/src/vdt/lines.ts)
distinguishes a hyphenated line from a word divided to fit the
entire measure. A free joint may mark a line as hyphenated
without adding ink. A dictionary point chosen in normal flow
may add ink without producing a content warning. A word too
wide for an empty line may use an emergency syllable, or a
character boundary if a syllable will not fit. Only these
last two choices produce a division finding. The text alone
cannot identify which operation occurred.

Carry that decision from the splitter into the immutable Rust
line. Expose a typed optional division, separate from the
existing hyphen, hard-hyphen and number flags. Keep the more
general overflow flag for an indivisible joining word or a
number, with a specific number diagnosis taking precedence.
A cut between a number's groups, a free slash or an author's
zero-width space has no division kind. Generate diagnostics
on demand from the placed lines, retaining their current page
and source after edits. Preserve both findings if a line also
has a spacing warning. A syllable is informational and a
character cut calls for review.

The [content warnings](../../packages/postext/src/pipeline/contentWarnings/layoutWarnings.ts)
and print preflight have distinct consumers. Keep the existing
print checks and their severity thresholds. A caller must be
able to read the content review alongside the print report
without walking all the text manually. Test the actual content
payload and keep print and file inspection results comparable.

## 190 · Separate line findings from pagination dependencies (#2564)

An emergency split can change the line count, the ink and the
review of a paragraph. It can also leave all line heights,
baselines and reservations unchanged. In a book of 5,000 pages,
rebuilding the chapter index even in the latter case required
140,321 allocation requests for a single revision. Reusing the
other 4,999 pages alone did not bound this work.

Use the line classification from decision 189 as the only
reader-facing report of an emergency word cut. Retain the
paragraph flag as a composition detail. Placed line findings
have no independent source anchor to move. The page already
owns both the lines and their count of findings. Replace both
together, invalidate any resolved slice, and derive each source
and page from the requested revision. Check a distant warning
as well as the changed findings in both directions.

Allow the existing paragraph proof for these cuts. When line
count or height changes, require a separate proof for reflow
inside an isolated page. Preserve the checks for directives,
links between frames, font substitutions, fitted text, initials,
protected diagnostics, movement across boundaries and every
dependency that can alter the surrounding layout. In particular,
a preview may only promise a stable paragraph when the commit
will preserve the same rows. Fall back to the full pipeline
when neither proof applies.

## 191 · Ask for the count, one finding or a full report (#2563, #2564)

A consumer displaying a status bar needs a count. A consumer
displaying the focused row needs one finding and its current
line address. A consumer preparing a full report can afford to
read the entire list. Each of these operations already exists
on a native snapshot. Give the same choices to a retained
consumer. Map the summary through `diagnostic_count()`, and a
single revision-guarded lookup through the native index. Keep
the old `diagnostics` array and the default press report intact.

Advertise the additions in protocol 1 as `wordDivisions`. The
line and its unplaced preview use the same projection. Omit
absent flags. Add `diagnostic` for one item or null past the
end, with a nullable line address for non-placement findings.
An optional `includeContent` on `preflight` adds the complete
content list in a separate field. It has no effect on the
press-only critical threshold. Older peers can still request
`diagnostics` and `preflight` separately. No adapter classifies
a word or chooses a severity.

## 192 · Separate point insertion, object hits and drag snapping (#2565)

The receiver in #2514 is an especially useful counterexample.
After #2545 aligned a ragged line to its real edge, the printed
advance starts at x = 815.17. The old session test expected an
object hit on that text at x = 774. Both 1.x display lists put
that point outside the text. A text editor must still be able
to place the cursor there. A drag measuring Euclidean distance
can select a longer line below it.

Preserve three separate questions. The exact hit test checks the
painted advance and returns the containing fragment in a blank
part of its box. The drag operation can search outside the box
for the closest editable line. Text insertion on the other hand
must first find the line under the pointer inside the block,
then look for a character on that line. Use the block axis in
the local coordinate system, including for vertical or rotated
frames. On an exact shared boundary use the first matching line.
Keep the special treatment of initials, ruby and object labels.

Expose the third operation directly from the session. A consumer
should never have to guess it from the origin of the next line.
Retain the original point in regression tests for all three
queries, including the old object hit as a recorded difference.
Check a point inside the actual ink independently and compare
before and after edits against fresh documents.

## 193 · Review authored settings before default removal (#2560, #2566)

The CLI opens loose Markdown by building an intermediate project.
Writing that project intentionally strips redundant settings.
Some sections lose unknown properties in that step. A typo then
escapes strict checking even though the same option written with
`--set` gets a suggestion. The native command also passed the
`--set` case. Agreement on a silently discarded setting is not a
successful parity check.

Keep the archival normalization and the order of overlays intact.
When a caller supplies a configuration, review its original keys
with the same checker the editor uses. Reuse the reporter's
per-run deduplication for keys that survive opening. Preserve
the spelling, path convention and existence of a suggestion.
The display text for a page template uses JSON pointers. Other
sections use dotted paths and bracketed indices.

Own the ordered key vocabulary and hints in Rust. Derive the
compatibility tables and continue to check them against the
public TypeScript definitions. Their order matters for equally
close suggestions. Reuse the existing UTF-16 spelling comparison
and template field checks. Do not infer the accepted vocabulary
from a default object, which omits optional settings. Preserve
open dictionaries such as author variables. Restrict each
comparison to sections with an established public rule.

Offer a typed native check on settings alone, separately from
font loading or composition. For a document cache the findings
with its configuration. A text-only revision can share them.
Replacing the settings invalidates that cache. Wire print and
content review through their existing diagnostic paths. Validate
status codes and messages after the real CLI and in-process
consumers have run.

## 194 · Inspect the text actually printed in a running slot (#2534)

**Decision for #2534, #2444 and #2451.** A design line can own
the visible string while its containing block supplies the face.
When a line has positioned runs, use each run's text and face
instead of checking the concatenation in the block face. Keep
the existing page traversal, coverage registry, first-use order
and reporting threshold. Inspect only placed content. An element
suppressed by parity, role or an empty slot has no printed glyphs.

Limit automatic face choice to the factory header and footer.
Use the normal first-level heading and body families and their
weights already requested by the document. Prefer a distinct
document family for a non-Latin script. For a Latin document keep
the established face when it covers the actual string. Try the
document faces when a mixed-script field needs them. Use known
coverage for the complete string and retain the established
choice when no candidate is suitable. Do not fetch a font,
rasterize a sample, infer intent from an element id or mutate a
user-authored slot, including an override on a page or section.

An authored face that needs substitution must remain inspectable.
A registered fallback may preserve the text in a permissive proof.
A glyph ID of zero is a different result and warrants a missing
glyph diagnostic. Keep page-level information separate from body
block offsets and reuse shaped recurring lines. Aggregate repeated
warnings without losing the first physical page. Verify the actual
embedded glyphs as well as the preflight status. A weight reported
as unavailable in an offline catalogue is independent of glyph
coverage.

## 195 — Separate family eligibility, weight matching and availability

**Decision for #2567 and #2444.** Retain registration order for
equal candidates, the existing choice of eligible fallback families
and the library's nearest-weight contract. Make static publication
matching an explicit library policy. The 1.x publication hosts use
[CSS Fonts 4, font matching](https://www.w3.org/TR/css-fonts-4/#font-matching-algorithm).
For both policies prefer the requested slant and evaluate a tuple
for each candidate without allocating or sorting. The policy belongs
to the library that selects the font. Apply it in the short stack,
the extended family index, registered project families, native
lookups and the CLI. Keep already-open sessions independent.

The native publication CLI selects CSS weights. Session transports
can request that same policy when opening a document. Keep their
existing default for previous consumers. The protocol carries a
choice, never a table of rules or a selected glyph id. A variation
instance already registered by the caller is a fixed face. Continuous
matching within a variable range requires registering the chosen
instance before shaping and remains a separate contract.

Keep knowledge of available variants out of the shaping result.
The standalone executable may read the variant metadata of an
explicitly configured offline cache. Treat metadata only as evidence
that a particular requested variant exists and was unavailable.
Its presence must never supply a face or change the text or metrics.
Use no cache or system font lookup in the library. Unknown variants
and explicitly absent cuts retain the existing expected-substitution
diagnostic. Compare the output font, the actual paint and the
availability report separately.

## 196 — Use the measured running line to validate PDF space forms

**Decision for #2568.** Keep Rust's positioned glyphs authoritative.
Both original layouts and the Rust display list agree on 27 running
lines. Seven original PDFs exceed that advance. A static face can
reach the same wide space through either a contextual substitution
between Hangul characters or a language substitution on a Latin run.
A change to the publication language alone cannot repair both paths.

For an affected horizontal design line in the original writer, use
the VDT advance as the constraint. Retain the current operators when
they fit. Where they do not, try shaping the words with their spaces
isolated and neutral. Allow a replacement only if it reproduces the
measured advance. Preserve the word's own kerning, substitutions,
font files and ligatures, including in host mode. Keep the primary
complex-script, vertical and silent paths. Preserve the authored text
of a no-break space when a subset shares a glyph with an ordinary
space. Never change the text in the source or layout to do this.

A subset index is meaningful only in the file that contains it.
Check embedded advances and outlines, extracted text, glyph origins
and raster samples. Track PDF language metadata separately in #2569.
Changing a catalogue tag must never be needed to obtain a particular
glyph advance.

## 197 — Keep publication language independent of shaping

**Decision for #2569.** An editorial setting, an explicitly named
language in a chapter and the language actually served by an edition
have different sources. The PDF catalogue and XMP must name the same
content language. Use the existing native publication order. A caller
override wins. For ordinary project exports use the configured locale,
then the book's `lang` front matter, then the served chapter locale.
A translated chapter map can serve a different locale from the one
requested. Hyphenation patterns can come from another language.

Carry the edition as optional data through the original composed
document and the existing chapter job. Keep it outside the resolved
settings, so that loading an older document or inspecting settings
cannot change the shaping language or break opportunities. Older VDTs
and loose Markdown without a supplied edition retain the existing
fallback in each client. Preserve their before records separately,
including the difference between default `en` in the Rust command
and `en-US` in 1.x. A programmatically supplied `en` is explicit.

Use this choice consistently in tagged, untagged and archival metadata.
Keep the original paint language until the physical effect has been
verified independently. The final period in the Korean paragraph
(#2570) illustrates why. Altering the locale used for glyph selection
can change outlines even if every origin stays the same.

## 198 — Let PDF paragraphs inherit the publication language

**Decision for #2569.** The [catalogue](https://www.w3.org/WAI/WCAG22/Techniques/pdf/PDF16)
sets the default and a [structure element](https://www.w3.org/WAI/WCAG22/Techniques/pdf/PDF19)
can override it for a passage. Preserve an explicit block language
and genuine style changes. A body shaping or hyphenation default is
insufficient evidence for a different spoken language. Compare a
local value to both the published language and the inherited layout
locale. Normalize separators and case at every PDF language boundary,
including readings. Preserve extension and private-use subtags using
the [BCP 47 conventions](https://www.rfc-editor.org/rfc/rfc5646.txt).
This is formatting and comparison. Registry alias resolution remains
a distinct operation.

The initial edition probe measured the catalogue, XMP, glyph origins
and page pixels. Inspecting all language entries revealed four extra
paragraph overrides in Rust. Two repeat the document locale with an
underscore. veraPDF 1.28.0 reports ISO 14289-1 clause 7.2 test 29
for `es_mx` and `zh_hant_tw` at the first paragraph. Two others
override `lang: pt-BR` with the edition's `ko` or the declared `ko`
edition with the `de` dictionary. The latter are syntactically valid
and must be tested separately. The same record can prevent both
problems while still allowing an explicitly marked passage.

## 199 — Resolve layout language independently of edition selection

**Decision for #2570.** The selected edition chooses chapters, localized
resources and the fallback publication language (ADR 197). A project
can select Korean chapters without asking for Korean line breaking.
Follow the layout input used by `pipeline/config.ts`. An editorial
locale takes priority over an explicit hyphenation tag or locale.
Absent both, use the factory hyphenation locale from the checked-in
defaults. Preserve legacy host shaping. An explicitly declared passage
can select a different OpenType language in document mode. Normalize
regional separators before interning shaper keys, including raw shape
requests. Keep the requested and served edition available separately.

Resolve these defaults together at the project boundary. In particular
the resolved tag governs neutral script fallback and Korean word breaks.
A low-level `Styles::resolve` caller supplying an explicit default text
language can still use that language. Keep publication metadata, logical
reading order and an explicit paragraph language independently testable.
Avoid substituting a code point, rounding an advance or matching a
specific font family to repair a layout difference.

The original CJK line builder can measure an isolated punctuation mark
and later paint the contextual glyph. The advance of a cell, the
position of a glyph, the natural width of its outline and the embedded
font's nominal advance are separate observations. Compare all of them.
Keep the original host record when a writer and a line builder disagree.

### The default text language of a native author

`Document::book` accepts an explicit default text language. Applying
the empty-preset fallback to this constructor changed the direction
of an Arabic paragraph and decimal alignment in two Spanish tab tests.
Preserve the caller's choice when resolving replacement settings.
For an authored book with no language setting, persist this choice in
`bodyText.hyphenation.locale`, the lowest-priority existing text tag,
so a subsequent reader can select the same defaults. It leaves the
catalogue and spoken language priority intact. Existing presets keep
their original settings on disk.

Use the document painter's Latin script for neutral eight-bit lines
with automatic script context enabled. Retain the unscripted case for
an explicit opt-out. The Naskh probes identified twelve changes in
glyphs and origins when the opt-out was overlooked. A context tag
from surrounding letters still takes precedence.

## 200 — Preserve section openings independently of printed title lines

**Decision for #2571.** A hidden heading is a structural, source-addressed
block. Keep its explicit visibility override, heading level, chapter,
anchor, pagination request, numbering and contents membership. Allocate
zero depth even in a spanning heading and avoid body ink, caret lines and
font requirements for an unprinted title. Readers can get the title from
the source block. Navigation and section decisions have to survive a page
with no visible flow text. A text paragraph hidden by an ordinary
paragraph style keeps its separate suppression semantics.

Track the section using its opening block, heading level and the first
matching entry in the ordered heading styles. Decide transitions in flow
order. An override of page furniture, margins, layout, body or palette
starts a section. A display-only subheading can leave that section open.
Apply the final transition on a page to its header and footer. Include
immediately preceding parity leaves, keeping a forced blank with its
previous section. A part ends the preceding heading section at the
divider. Resolve the two slots separately. An explicit empty design clears
one slot. Retain the origin in configuration, including the style index,
in both VDT geometry and cache identity. Equal text can have different
typography or resources. Keep running chapter fields independent of
lower-level section switches.

Share the existing design primitives with part and contents artwork.
A running element has a measured rectangle, optional crop, source path
and ordered drawing operations. An image or rounded box can be the
entire visible contents of an otherwise empty page. Preserve authored
text and resource identity for downstream consumers. Repeated furniture
and editorial content embedded in settings need distinct accessibility
review. Check the existing content-in-configuration diagnostic and
explicit opt-outs against both original hosts. Preserve the old page
projection and its costs before extending it.

## 201 — Expose the reading sequence of full-page section designs

**Decision for #2571.** A hidden title can be the only structural block
of a lesson page. The visible title and paragraphs may live in the
heading style that opens it. Preserve this distinction in the native
VDT before publication. Keep the existing source block, outline target,
page breaks and selection offsets. Publish a borrowed sequence of
design elements associated with that block and with the exact drawing
ranges on that page. Text offsets there refer to the template text.
Never invent Markdown ranges for configuration strings.

Recognize the legacy representation conservatively. Require a single
hidden heading on the opening page of its own section, a unique
page-anchored title matching that heading after case and whitespace
normalization, and additional page-anchored editorial material from
that same style. Take authored order, including a kicker before the
title. Exclude ordinary slots, inherited pages, running numbers,
placeholder-only furniture, rules, panels and decorative images.
A title supplied by a heading field can still identify the heading.
Keep the full logical string and inline emphasis of an accepted text,
separate from its visual wrapping. Do not silently restore a hidden
tail from a clipped or shortened label. Keep the design diagnosis
independent of these decisions. An allowed phrase, threshold or switch
affects author guidance only. Ambiguous layouts keep the existing
source-block interpretation.

Use the same sequence in fixed and reflowing publications. Reuse the
heading's identity exactly once. Connect actual PDF ink to the heading,
paragraph and figure nodes in logical order. Keep the repeated artwork
outside that order. Preserve existing backdrop painting and text
positions, including in the display list. This intentionally improves
on the [previously measured behaviour](results/sections/reading-before.json).
Both 1.x PDF modes lack structure associations for all 16 text elements.
The native output has three empty headings. Reflowable books omit the
nine lesson paragraphs and the native fixed overlay also omits them.
All three native file validations pass even with this loss. Check the
association graph, actual words and order separately from validator
results and bitmap equality. Never use these legacy omissions as the
expected output of a new accessible publication.

## 202 — Keep page design details local and optional

**Decision for #2450, #2494, #2533 and #2571.** Keep the version-one
session responses for page, fragment and line stable by default.
Add a capability-discovered `pageDesign` operation and an explicit
`designs` flag on the existing page request. The latter nests the same
payload so a worker can cross the boundary once. Both accept the page
index, the usual optional revision guard and glyph detail switch.
A direct Rust client continues to borrow the VDT and drawing instructions.

Use page-local fragment and decoration indexes into that same revision.
Reference line ranges already on the page. Return new lines only where
the visible contents artwork differs from the reserved navigation row.
Keep local transforms, source title ranges, paint clips and each
element's identity. Carry logical reading content separately from
visual lines, preserving their distinction when a heading has zero
height. Screen readers can consume the authored order without guessing
from coordinates. A consumer interested only in design identity or
the origin of a configuration warning need not transfer body glyphs.
Expose typed `contentInConfig` findings for a supplied configuration or
the composed revision. Keep both review and classification in Rust.

## 203 — Give vertical lines a family axis and resolve automatic orientation

**Decision for #2572 and #2483.** A vertical line has a central
axis in native sheet coordinates. The alphabetic baseline in flow
coordinates also needs the primary family's regular central metric
times the paragraph's em. Keep that offset with the line. Use its
opposite sign when placing a sideways horizontal baseline on the
clockwise-turned sheet. Reuse it for inline labels. Neither the first
glyph, its weight, fallback nor the em of a leading label can choose
the axis. A spacer retains its explicit baseline. Preserve the existing
exchange query for callers and make a stored metric available without
looking up faces during paint.

The CJK solver records forced sideways, forced upright and combined
orientation. An absent override still requires automatic orientation.
Resolve it from the shared vertical character rules before shaping
the final runs. Keep the chosen breaks and advance of every solver
segment. Test the actual outline transform, including frame and page
transforms, independently from the line's exchange rectangle. Reject
changes that recover old dimensions by reinstating missing glyphs.

## 204 — Pass unscaled family metrics to the CJK dash solver

**Decision for #2573, #652 and #680.** The shared measurement crate
accepts the family centre as a fraction of an em. Ink extrema are in
pixels. Apply the em once, inside the existing solver. Preserve its
decision to join strokes, its horizontal stretch, ink offset and signed
baseline shift when the native shaper places the glyph. For vertical
joined dashes, use the same horizontal outline and turn the complete
placement onto the column. Retain the solver's source cells and pen
positions for interaction. Single marks and faces with touching
outlines must also respect the font's vertical forms and the automatic
orientation fallback.

The document language and paragraph content control mark routing.
Resolve the punctuation region independently. Chinese prose uses
contextual full ems, Japanese prose joins dash pairs at their measured
advances, and Korean prose keeps proportional widths. In other
languages, look for kana and hangul in the text, following
`routesSharedMarks` and `joinsDashPairs`. These decisions belong in
composition. Exporters receive positioned glyphs.

## 205 — Resolve vertical cells before painting

**Decision for #2574.** Inline progression, the choice of outline and
the location of its origin are distinct. A column can advance down
the page with an ordinary horizontal glyph in each em. Preserve the
ordinary shape of an upright grapheme. Request OpenType alternatives
only for the classes and regions that need them. Compare `vert` plus
`fwid` against both the default and `fwid` to distinguish a real
vertical alternate. Use the existing shaping cache including the
feature choice. Follow the regular family's measured central axis.
Keep connected graphemes, source spans, local edit data, carets and
semantic text independent of the paint choice. Fallback punctuation
may need a different outline, a turn, an ink offset or a corner
placement. Record those decisions in the native glyph placement.
All renderers and bindings consume that result.

Preserve a horizontal control and a separately recorded physical
observation for each route. In PDF, compensate the vertical writing
mode's origin using the same metric the descendant font advertises.
An odd horizontal width can give a half-integer default horizontal
component. For such glyphs prefer a declared integral `W2` origin
and compensate it in the matrix so a reader that truncates half
units sees the same origin. Leave the horizontal width, outline
and default displacement alone. Test subset and full-font CIDs.

## 206 — Request positioned predictions on the current session

**Decision for #2575.** The revision, edit, source unit and replacement
already identify a proposed paragraph. Extend that request with an
optional `glyphs` flag and advertise `previewGlyphs` in protocol 1.
Keep the existing preview by default. An unsupported or context-dependent
edit can still return null. Do not copy the full book, allocate a second
public revision or infer placement from a previous page.

Borrow the shaped lines in `Preview`. Use the same projection of runs,
glyphs, combined cells, alphabetic baseline, inline objects and code
frames that a detailed committed line uses. A cell can have a unit
scale and two glyphs even when its neighbours do too. Only the shaper
knows whether the group occupies one em. Carry that bit explicitly.

A prediction has no committed frame. Give glyphs and local drawing
operations an aligned line origin of zero. Report alignment separately
so a consumer can position the line after indentation. Preserve the
block-local UTF-16 indices in glyphs and the line-local UTF-8 bytes
in runs. Absolute source fields for readings, formulas, initials and
tab stops remain null until layout. Keep committed baselines in their
existing coordinates. Expose the vertical alphabetic baseline in the
same coordinates as the central axis. A consumer continues to apply
the fragment transform after line placement. Thin bindings select
the projection, never reshape or reconstruct it.

## 207 — Require local ownership of bracketed inline content

**Decision for #2576.** A bracket can belong to a self-contained
label, a link using a chapter definition, an anchor, a note, a
citation, table syntax or just text. A visual line of equal length
cannot establish that its dependencies are local. Use the existing
parser and its original offsets in both revisions. Only use the
isolated path if every candidate delimiter belongs to an eligible
object, reading or simple inline link. Preserve chapter parsing for
unresolved syntax and publication-wide dependencies. Retain the
existing placement and warning checks, including the test for an
unchanged line reservation. A locally parsed change can still need
a wider layout.

The field identifier and its attributes are editorial data. Keep
them with the shaped object. Exporters read the updated snapshot
and apply their own publication checks, including duplicate or
calculated field rules. A colour or link change can leave all glyph
origins unchanged and still needs damage and new semantic data.

For positioned predictions give the caller access to the paragraph's
typed text as well as the line metrics. Keep `Session::preview` and
the existing public `Preview` record usable. Associate an authored
destination with the span selected by `GlyphRun::hyperlink_span`,
including punctuation carried by that run. Use the same method for
committed runs and speculative text. Return authored data. Consumers
must apply their own link activation policy. No runtime performs URL
fetches during composition or preview.

## 208 — Keep atomic inline layout separate from the words a reader receives

**Context.** In [the reader control](inline-reader.json) a colour
sample is one U+2064 and a field is one U+E1A0 during line breaking.
Both are implementation details. Copying the logical slice into
XHTML or a label can discard an entire editorial object and a field
name. Replaying a second composition can confirm the same defect.

**Decision.** Preserve atomic offsets for breaking, hits, predictions
and edits. Recognise an object by its typed span and source owner.
Project each logical object once in a reflowable paragraph, including
the text owned by a table cell. Use the same native resolver as the
composer for palette keys, dimensions, the style fallback, emphasis
and label parsing. The style's horizontal padding precedes minimum
width centring. CSS must describe that authored padding, even when
the compositor used a wider centred box. Resolve shape dimensions
against the text em and express them in reader units. Never interpolate
authored CSS, selectors, colour expressions or URL schemes unchecked.

Follow the 1.x grammar for a literal `:chip[]` and an unfilled
`:chip[ ]`. Keep a field name distinct from its current value. An
empty control needs a name in an accessible projection. Preserve
logical text order for mixed scripts and retain the enclosing link
when the author supplies one. A nested object in a label must not
recursively compose its own inline content.

Keep fixed artwork, its semantic overlay and SVG labels independently
testable. Accessible names must come from the logical projection,
without painting another label. No general character substitution
is allowed. An author may have intentionally typed either scalar.
Inspect extracted XHTML, CSS and page art alongside the public 1.x
controls and the retained versus fresh checks. Record any changes to
geometry caused by correcting parsing before comparing writers.
See #2577, #2578 and #2576.

## 209 — Name an inline object once for each reading surface

**Context.** After #2577 the fixed book still exposes U+E1A0 and
U+2064 in SVG names and sometimes in selectable text. Both PDF
profiles pass structural validation with zero links for the two
enclosing destinations and zero figures for the twelve keys. A
validator cannot infer what the author intended to publish.

**Decision.** Preserve the line's raw string and every byte, UTF-16,
glyph and source range. Offer a separate logical string for speech
and a label on each typed box. Keep the resolved status of a swatch
through shaping. Transparent black and a colour lookup failure
have distinct names. In a separate accessible layer use the typed
field name or tooltip on the control, its words as the selectable
value and an inline image for a swatch. Retain the glyph origin of
each selectable part on a line containing boxes. Reuse the original
paint as the only visible layer.

For a linked object in a PDF, apply the existing link policy to
the containing run before entering its label. Use the transformed
border box as the hit area. Decoration and spacing outside the box
stay outside the annotation. An active form widget owns its own
area. Tag the colour sample with a named figure and its true page
box. The outline and fill belong to one logical object even when
painted with separate commands. Verify the annotations and parent
tree, the intended names, drawing and validation independently.
See #2578.

## 210 — Keep code words and paragraph boundaries independent

**Context.** #2579 exposes four failed compositions in a 254-document
control. A soft hyphen or zero-width space is usually a potential
paragraph break. An authored character inside a code word can be
the only content of that word. Projecting it away changes source
length and prevents the code frame from being attached. Conversely,
the mere presence of a frame can suppress breaks in an unrelated
quotation. The word can also have different logical and painted case.

**Decision.** Preserve UTF-16 units for a literal example and shape
even zero-advance text as part of its word. Resolve the visible
case before measuring. Retain the source interval, the spelling
required by the exchange format and the painted glyph sequence
separately where necessary. Resolve word and hyphen opportunities
inside a code frame with the code breaker. Outside it apply the
paragraph's existing punctuation, cell and word rules. Do not copy
a tokeniser into a host or replace a missing character in one font
with another silently in the parity test.

**Verification.** Compare logical lines, source pairs, boxes,
typography and face intervals independently. Keep a rejected
document in the results. Exercise both declared and registered
fallback and compare fresh edits in both directions. The original
host controls and their digests remain separate from any later
changes to the compatibility layer.

## 211 — Resolve spacing on both sides of an inline label

**Context.** #2579. A code example or text badge between kana
uses the break class of a box. A Latin word inside the same box
also needs the configured Han–Latin spacing. Looking only at the
replacement character loses the word. Giving every box a Latin
class would insert space beside a swatch, an empty field or a
Japanese label and change kinsoku.

**Decision.** Carry the two text edges to the shared CJK spacer
without changing the break class, the unit's source coordinates
or the unlabelled host ABI. Use the existing spacing rules, including
replacement of a typed space, Western punctuation policy and the em
size on the Han side. Determine edges independently for a mixed
label. Keep the line breaker responsible for discarding unused
spaces at a wrap. An automatic space has width and no source
length. A word separator can provide a legal line break inside
a multiword example. Coalesce only the selected words on one line
and use the measured internal space for both frame and glyph origins.

**Verification.** Test each side, zero spacing, wide spacing,
number labels, punctuation, typed spaces, wrapped words and an
adjacent second label. Compare physical positions as well as text
and line geometry, then repeat with retained sessions. Preserve
the earlier 1.x captures and the overflowing #2575 prediction.

## 212 — Count a painted leading space exactly once

**Context.** #2579. In `` 先生の本に` echo `と私の名。 `` a wrap
just before the backtick moves an example starting with an ASCII
space to the next line. Both 1.x hosts treat the same space first
as a discarded separator and then as part of the example. This
moves subsequent line endpoints, even when the box widths match.
A separate separator just before the backtick really can be discarded.

**Decision.** Preserve literal units in native editing and in the
exchange VDT. Check the first written segment at the existing source
separator boundary in the compatibility layer. Distinguish an outside
space from a printed one by the number present in the plain source.
Keep the entire 1.x projection as an independent control. Require
each corrected range to account for the original source positions and
every other value to reconstruct the historical digest. A space
between words uses the face of the preceding run and the advance
assigned by the solver. Choose the correct glyph in that face even
when the code font uses another index for space.

**Verification.** Exercise both writing modes, lines before and after
the example, a separate separator, spaces between code words, and
horizontal Latin mixed with Japanese. Verify the fresh and edited
VDTs, source units of individual glyphs, positioned runs and frames.

## 213 — Rejoin body text at a verified paragraph boundary

**Context.** #2580 and #2446. Replacing only the modified source
block is insufficient for a height change. The existing publication
driver allocates chapter-wide work tables, walks all paragraph
measurements and emits every provisional page. It can share most
pages after that walk. The 5,000-page one-sheet case therefore
reports 4,999 shared pages while requesting nearly 30 MB per edit.

**Decision.** Attempt a bounded placement after the existing
same-height and isolated-frame paths. Work with the previous
snapshot's immutable measurements and the edited measurement.
Use the normal flow kernel and its physical column builder.
Enter at an unmodified whole paragraph on a fresh page or at
the start of the book. Include an unedited successor beyond
the affected pages. Require that the successor still begins
at row zero of its previous first column, at the same origin
in a fresh frame, after every preceding line has been consumed.
An identical page count or a match inside a split paragraph is
insufficient. At a fresh column the regular paginator clears
pending margin and resets the occupied depth and heading state.
A body paragraph has no heading lookahead. Under these conditions
the unchanged remainder has the same inputs to the same algorithm.

Reject unresolved dependencies before reporting a provisional page.
Exclude heading keeps, changes that can invoke paragraph loosening,
reserved note and float areas, anchored or generated material,
unverified special frames, overflow, and source-sensitive findings.
Rebuild the owning fragments and each changed block's reverse
locations together. Share the untouched pages and preserve absolute
offset lookup via the revised chapter. A work limit on the local
attempt bounds the cost of a failed proof. The full publication
driver remains responsible for long repagination and dependency
changes. Each route keeps the old revision valid until the final
cancellation check succeeds.

**Verification.** Use four naturally flowing Spanish inputs with
no manual breaks. One edit changes a single page, one moves text
to the next sheet, one moves it to the next column, and one changes
the page count. Compare the page tree, source intervals, locations,
diagnostics and predictions against independent fresh builds and
exercise cancellation, bidirectional edits, column and grid settings,
later destinations and notes. Measure provisional delivery separately
from completion. Check the original 1.x document operation separately
from retained range edits.

## 214 — Preserve the text anchor when reserving a figure slot

**Context.** #2581. A figure queued after body text cannot make
room by removing the very lines that made it eligible. In an
eight-group Spanish document the Rust trial fits the figure by
moving its preceding text, then moves the figure to follow it.
This releases the original lines. Repeating the operation eight
times can end at a foot slot on a page where the figure should
have been at the head. Reference convergence and reservation
convergence are independent. The former can be true even with
a `float-convergence` warning.

**Decision.** Keep the occupied depth at the queue's text
anchor with its column and page. Measure that depth relative
to the start of the body after the previous reservation. When
trying a regular column slot after the text, preserve room through
the anchor in addition to the proposed head and foot. If the
candidate cannot fit, use the normal next-column or next-page
search. There the explicit top, bottom and automatic rules apply
to a fresh frame. Do not give the new slot the characteristics
of the displaced paragraph's old column.

The existing 1.x coordinator has a separate constraint for
stacking a second band. Keep three lines of space for text on a
frame with a previous floating band. See `minTextPx` in
`packages/postext/src/pipeline/build/pass/floats/floatMeasure.ts`,
the fresh and strict branches of `floatPlace.ts` and `fitsStrict`
in `pipeline/floats/floatSlots.ts`. Keep the existing allowance
for a single large plate in a fresh frame. Retain the guards
for preceding figures, full-sheet turns, spans and notes. Keep
the retry ceiling and report unresolved interactions. Do not
discard a warning based on a page count or repeated trial count.

**Verification.** Use identical SVG dimensions and captions on
both builders. Check single and double columns with the figure
before, at and after a fit boundary. Test the reference, note,
heading, manual break, opener and second-figure variants. Check
that no body or figure rectangle intersects a figure, all retained
edits match a separate layout, and previously stable projections
remain stable. Track unresolved text, note and label differences
separately from slot placement.

## 215 — Separate a resource label from its placed destination

**Context.** #2582. The public [span contract](../../packages/postext/src/parse/types/inlineSpan.ts)
and [label resolver](../../packages/postext/src/pipeline/resources/resourceLayout/refSpans.ts)
distinguish resource numbers, full labels and short labels from
anchor styles. With a page restart, a citation on folio 8 of a
figure on folio 7 can incorrectly read “pág. 8”. A forward citation
can read “pág. 8” even when its destination is correct. A figure
placed by its first citation can share a block with the referring
paragraph. A block ID alone then identifies two possible targets.

**Decision.** Resolve the key to one catalog entry before choosing
a style. Prefer an exact name to its typed alias. A declared
placement owns its resource even if a citation allocated the
number first. Other mentions do not move the destination.
Apply the resource contract for all such references, including
those with a page default. Only references whose text actually
depends on pagination need folio feedback. Keep ordinary heading
and inline anchor behavior, including restarts and page fields.

Resolve navigation on the immutable snapshot. Select the matching
object fragment in the block's reverse index and expose its page
and printed label separately. Return no placement when the object
is missing. Never redirect a link to the paragraph just because it
shares the block. Make placement opt-in on the session wire so the
original target response stays stable. Reuse this lookup for page
links and reserve stable bookmark names for reflowable formats.

**Verification.** Exercise forward and backward references, first
mention placement, named anchors, aliases and case overrides. Check
the original 1.x labels, the placed fragment, retained edits, both
session hosts and the destinations recovered from exported files.
Keep layout feedback, serialized destination and displayed text
as separate assertions. Source-only formats can encode an editable
field or a logical label when their reader determines pagination.

## 216 — Continue a plain text run from a retained page boundary

**Context.** #2583. ADR 213 handles local height changes that
rejoin a known successor. When a final page appears or disappears,
even an edit to the very last paragraph can trigger another walk
through all 20,000 paragraphs. Sharing the prefix at the very end
leaves the first changed page waiting for the earlier pages.

**Decision.** Record the earliest safe block of a terminal run
during normal composition. Its source, retained measurements and
solver input must correspond one to one. Restrict continuation to
independent body paragraphs in the last chapter, clean boundaries
and a single converged, unreserved pass. A pending keep, changed
total in a running element, dynamic design or dependent placement
requires a publication pass. Keep the existing rejoin check for
short changes that settle earlier.

Re-enter on a fresh page before an unchanged paragraph, or at the
start of the book. Include a preceding page when an edit could pull
its first row back onto that page. Carry the original solver cursor
across batches and use the same item packing, line cuts, physical
frames and fragment builder as full layout. Use a single suffix
splice for each persistent tree. Rebuild the changed reverse
addresses together with their page fragments. Measure damage by
physical equality and report removed pages separately.

**Protocol.** Reaching the end of the publication retains
`Reflow::Publication`. The prefix is already present in the
caller's snapshot. Announce only changed pages, in order. The
final count can stay unknown until completion. Validate eligibility
before delivering the first provisional page. From that point a
cancellation, work limit or error discards the attempted update.
A second layout that contradicts a delivered page is unsafe.

**Verification.** Keep the original mid-book controls, then move
the same edit to the first and last pages and double the columns.
Compare both directions to clean builds, previous output, the two
1.x kernels and the SDKs. Include exact reverse addresses, range
movement, storage identity, work counts, cancellation, retries and
ineligible layouts. Measure time to first change separately from
complete delivery.

## 217 — Resume page-local running matter with the original resolver

**Context.** #2584. ADR 216 can keep a 4,999-page prefix, but an
ordinary footer reading `{pageNumber}` still forces 20,000
paragraphs through placement. A book total has a different
dependency. An edit at the end can then change the first page.

**Decision.** For the same verified body run, retain the last
active chapter mark. Reuse an existing page's running matter
when its physical index, folio, inherited heading, design, column
frames and resource inputs remain the same. For an added page
use the usual page builder, slot selection, drawing, shaping,
strict font policy and column rules. Give this resolver the small
read-only view of the document and style inputs it actually reads.
Keep template and section content identification on the shared
path. No second folio or text formatter belongs in the editor.

Check every enabled header and footer definition, including the
other parity and elements hidden on the first page. Text and
image identifiers can both interpolate a total. A reference to
`{pageCount}`, `{totalPages}` or `{bookTotalPages}` requires the
complete count and an ordinary publication pass. A section change,
a different master and a pending placement remain outside the
continuation proof.

**Diagnostics.** A new physical side or the next digit can first
require another font. Keep per-page findings and distinct coverage
in physical order. Only append a new diagnostic when no prior
occurrence represents it. Changes that can remove or move an
earlier finding still go through the ordinary driver. A strict
failure on a new sheet invalidates the entire attempt. Caches and
provisional pages must never make that failed revision observable
as the committed result.

**Evidence.** Repeat ADR 216 with alternating heads, a footer and
a two-column rule. Keep a last-page total as a full-placement
control. Pin the earlier body digests, the 1.x printed text,
complete Rust pages and reverse addresses. Test a new parity
with a previously unused font, inserted and removed pages, strict
rollback, a heading or folio inherited from the preceding chapter,
image placeholders and cancellation.

## 218 — Resolve page design roles separately from physical padding

**Context.** #2585. A physical body sheet can be an opener, a
divider, a template instance or an intentionally empty page. The
padding reason is needed for navigation and numbering. The
design role decides which decorations appear. The 1.x decision
is visible in `pipeline/pages/pageRoles.ts` and
`design/layout/primitives.ts`. An authored template can supply
a role outside the standard set.

**Decision.** Preserve `Page::role` and `Page::blank_reason`.
Expose a typed design role from the immutable snapshot. Use
the same Rust classifier for the running matter resolver, early
template checks, fixed Word drawing and the native query. Retain
unknown template role names verbatim. Ordinary body updates can
reuse their classification because the re-entry proof excludes
changes to a heading, part, padding or template.

Check the role and physical side before measuring, font validation,
output or content attribution. An element with no filter or `all`
applies generally. Only an explicit `plate` filter can put it on
a plate. Preserve header and footer order and the original element
ordinal even when earlier siblings have been skipped. A semantic
Word section can describe first and subsequent pages, with its own
odd and even variants. Its first-page role is an opener when that
section starts a chapter.

**Compatibility.** Keep Rust's previously tested `hideOnFirstPage`
behavior in the first implementation. It is absent from the 1.x
design schema. Include the difference in the report. Resolving a
template whose author supplied `comic` or `plate` tests the filter
only. A real panel document or a picture placed all the way to
the edge needs its own layout evidence.

## 219 — Read the existing native first-page option in older adapters

**Context.** #2585. After selecting decorations by role, 79 of the
80 pages in the [original comparison](results/composed/role-slots-before.json)
match. On the first page of `legacy-key` both 1.x builders draw
`R 1`. The Rust [streaming tests](../crates/engine/tests/fixed_pages.rs)
already require the JSON member `hideOnFirstPage: true` to suppress
that element and to permit early delivery when it carries a total.
The 1.x design schema never advertised that member.

**Decision.** Preserve Rust's behavior. Treat the boolean as a
compatibility input when resolving an existing header or footer.
Keep the raw authoring schema unchanged. This option concerns
physical sheet zero. It has no effect on a later recto, a chapter
restart with a printed 1, an element outside a running slot or
a string that happens to say "true". The compatibility reader
must preserve the value through slot resolution and avoid
reusing a cached first-page selection on the third sheet.
The native, WASM and session clients share the Rust selector.
The 1.x reader can go away with its legacy slot layout code.

An editable Word section uses a first-page override for the
initial sheet when needed, even for an ordinary first paragraph.
A new chapter with its own first-page override still prints that
element. Identify a heading or divider from the leading block of
the section. A later heading cannot turn earlier prose into a
chapter opening. Physical facsimiles use the composed sheet.

**Verification.** Keep the original hosts and their explicit
single difference with Rust. Record fresh captures for both
adapters and prove their only change is the missing first-page
element on that one case. Compare every page again with Rust
and fail on any remaining difference.

## 220 — Fit a plate in flow and expose its final picture on the sheet

**Context.** #2586. The 1.x builder treats a plate as a dedicated
upright float in `pipeline/floats/floatPlacement.ts`. It sizes the
caption and note with that picture in `floatMeasure.ts` and
`resourceBlock.ts`. Only `pipeline/pages/headerFooter/edgePlates.ts`
knows the final physical edge, background and content foot.
The native builder at f2da83df0 treats all these pictures as
ordinary resources. Giving a template the role `plate` alone
can select a folio but cannot place an illustration.

**Decision.** Resolve one typed plate area from the resource and
its type. Preserve an explicit false, accept true as content, and
exclude inline, vertical and fixed placements. Route horizontal
bitmap, vector and video plates through the existing float and
anchor solver. Reserve the entire sheet across columns including
the grid gap. A plate overrides an ordinary width or rotation.
Measure the caption once. Fit the image into the remaining band
even if that enlarges a small bitmap.

For trim and bleed, cover the actual physical box and compose a
centred fractional crop with the author's source rectangle. Keep
the float's reservation separate from the final image. Keep the
caption and note readable on their authored background or a band
of paper at the foot of the content area. Apply the plate design
filter only for these edge pictures. A content plate retains
ordinary running matter.

Publish the result through the immutable VDT and a borrowed
per-page query. Keep existing public struct literals valid.
Use the final source and destination for painting, resolution
checks and fixed publications. Never repeat the cover operation
in an adapter. Preserve the authored alternative and asset for
reflow and accessibility. An opt-in session projection can
return the area and scale without transferring a book.

**Verification.** Preserve both builder controls and the
[direct baseline](results/composed/plates-before.json).
Check repeated anchors, moves in both directions, physical text
and pictures, design filters, source ranges, printed resolution
and pixels with real asset bytes. Keep independent evidence for
ineligible and adjacent pictures, resource warnings and earlier
float controls. Ordinary inline and vertical geometry differences
are already visible before this change.

## 221 — Keep the full slot around a fitted cross-axis picture

**Context.** #2588. A 192-unit vertical column can contain
a 64 by 84 picture and a 15-unit legend. The slot is 64 by
192. In the native VDT at 3ee08c2da the same painted picture
and legend have a 64 by 99 slot. In a 90-unit tier the legend
is already outside that tier. Shrinking the picture can wrap
the legend, which then consumes more of the available space.
See the [original inputs](composed/plates.py) and the existing
reference algorithm in
`packages/postext/src/pipeline/resources/resourceLayout/resourceBlock/upright.ts`.

**Decision.** Share one bounded fit for upright pictures in
vertical text and quarter turns on a horizontal sheet. Keep
the authored width constraint on its original axis. Lay out
the caption and note including their padding, then scale only
the picture to any remaining cross-axis room. Try narrowing
to the resulting picture width up to four times. If that loses
too much picture or wraps the caption outside the tier, bisect
for at most twelve steps to find the smallest fitting width,
retaining at least three quarters of the first fitted picture.
Keep 1.x's half-pixel tolerance, including for a long caption.
Expose unresolved overflow to the reader.

Keep the slot in `Fragment::bounds` and the visible picture
in `Image::bounds`, both in fragment coordinates before the
single physical transform. Use the actual image, text and
background origins for painting, hits and source carets. A
turned figure's local slot can start above local zero if its
picture stack is shorter than the physical band. The transform
continues to map the artwork to the same edge. Inline grid
air, table row breaking, page templates and the content and
edge plate path remain separate.

**Verification.** Keep the original hosts, projected physical
rectangles, labels, warnings, body text and timing samples.
Compare both turns and vertical tiers, and keep ordinary,
inline and ineligible controls. Re-run the previous plate and
anchor matrices. Exercise typed hits on real caption text and
check that a tier with a second column can use it without
consuming every tier of a new sheet.

## 222 — Select the registration alternate from the PDF output intent

**Context.** #2590 and #452. In a PDF with cut marks the
`/Separation /All` colourant must reach every plate. A reader
without the actual separations needs a preview colour. The
original and native writers give that preview four device
channels even when the file declares sRGB as its archive intent.
With no CMYK profile this fails veraPDF on every archive part
in the [control set](results/registration-before.json). See
the output profile resolution in `publication/pdf/inks.rs`.

**Decision.** Keep full registration tint, the same stroke
and all eight marks. With an sRGB PDF/A intent use `/DeviceRGB`
and a linear tint from white at zero to black at one. Use the
existing four-channel alternate for print, CMYK archives and
ordinary non-archival files, including RGB and gray previews in
the last group. Resolve after conformance conflicts and press
overrides so a caller requesting both PDF/X and PDF/A keeps
the CMYK transform and both intents. Never select an arbitrary
printer profile to match registration. The legacy PDF writer
uses the same decision while it remains in service. No new
setting, colour conversion, dependency or PDF version is needed.

**Verification.** Inspect the colour space actually selected by
the stroking operators. Read the tint endpoints, geometry and
ICC streams and check the archive and accessibility profiles
independently. Compare files with no marks, regular output,
CMYK and combined output against their original bytes for both
Rust sessions. Keep failing files and the original measurements
separate from any later run.

## 223 — Paint the caption background between illustration and text

**Context.** #2591. The native fragment already contains an
optional `caption_background` in the same local coordinate
system as the picture and the text. An edge plate can generate
a paper rectangle. The author can supply another colour and
padding. Both fixed Word and the native IDML projection omit
this information even when the VDT, SVG and PDF contain it.
A frame name in IDML is separate from its export alternative.

**Decision.** Consume the rectangle in the fixed projection
between the object and its caption and note. Use the same
sheet transform as the picture. Keep the existing colour and
opacity path for each format, including editable geometry and
the two drawing planes in Word. A background carries no story,
alt text or duplicate drawing data for the image. Keep the
other two Word designs reflowable. No text or picture changes
are needed to express a rectangle. Retain the current IDML
frame name and report whether an explicit alternative exists.

**Verification.** Before and after the edit, read the actual
ZIPs, locate the drawing and compare frame placement, paragraph
origins, image bytes, transform, crop, background, fill, stacking
order and target page. Retain independent controls with no
background. Inspect both rotated directions separately. Keep
the original reader evidence and desktop application gates.

## 224 — Distinguish the first mention from the displaced object

**Context.** #2589 and #2593. The [source and layout
comparison](results/composed/resource-review-before.json) agrees
on every empty caption but only 696 of 848 complete finding
lists. The first mention can be an inline reference. An
unplaced reference has a source even when it has no page. When
a picture moves the empty space belongs to its previous column.
A page containing the picture cannot supply all three locations.

**Decision.** Derive source checks once in document order per
resource using the exact span of the first embed or reference.
Use available body placement to resolve an optional page. Keep
the identity, label, remaining depth and URL as typed data.
Resolve source offsets against the revision being queried.
Report a displacement only where the current flow left
sufficient unused space. Keep the two-line threshold in layout
units and convert to display units at the document resolution.
An explicit break or an anchored float is not such a move.

Preserve the public caption result and the existing diagnostic
codes. Share a native projection between SDK and adapters to
avoid duplicate messages. A caller can cancel inspection.
Retain existing opt-in content reporting. Host callers need
only the findings. The page graph stays in the session. URL inspection is
local and never loads a player or follows an address.

**Verification.** Revisit both states of every control. Compare
order, identity, payload, UTF-16 range and optional page. Check
UTF-8 slicing directly in Rust, the original revision after an
edit, and a cancelled attempt. Retain all 660 previous geometry
controls and isolate any correction to video flow in #2593
with separate before and after reports. The source and geometry
checks must pass independently.

## 225 — Resolve a video poster as an aspect ratio

**Context.** #2593. The 1.x figure measurement uses the
available width for video. Rust uses a poster's print size in
ordinary flow, with separate overrides on a dedicated sheet
and across the writing direction. Without a poster these paths
also disagree about which dimensions to use. The [first
comparison](results/composed/resource-video-before.json)
finds 80 page-count errors. The narrower inline controls also
show a difference in the outer frame of eight still images.

**Decision.** Resolve the aspect once from the expanded resource.
Use the poster with its crop when available, falling back to
the declared movie dimensions and then a 16 by 9 box if the
pair is incomplete or invalid. Match the original operation
order. A missing poster has no picture crop or bitmap file.
Keep the playback file distinct. Preserve a poster's actual
dimensions for resolution checks. A small or high-resolution
poster still uses the available width. Leave any further fit
to the existing plate, turn and authored-frame rules. Determine
compact movie identity using the same extension rules at
admission and when recovering scale.

For a narrow inline picture in ordinary horizontal flow keep
the column reservation separate from the aligned content. Only
the content and its labels take the reduced measure. Retain the
existing float and fixed-layout boxes. The projection of a
bitmap still uses its natural print size inside that measure.

**Verification.** Use both 1.x hosts with their own bundle
resolver and a direct release build with its own media expansion.
Verify frame and picture separately. Include empty, incomplete,
cropped, ordinary, turned, upright and edge art in both states.
Require all earlier matching geometry to remain unchanged.
Use real bytes for painting, preflight and export. Leave playback
and overlay interactivity outside this placement decision.

## 226 — Separate the picture name from its accessible description

**Context.** #2592. Both IDML importers read authored custom
text from the graphic frame's `ObjectExportOption`. Both
exporters set only `Name`, which can also come from a filename.
The [original captures](results/idml-alternatives-before.json)
contain 64 delivered illustrations with an explicit description.
Neither importer can restore any of them into a book. Adobe's
[reference package](../../packages/postext-idml/src/__fixtures__/reference.idml)
has a direct child option between the properties and the image
on six graphic rectangles. Those use `SourceXMLStructure` and
the default `$ID/`, so they also exercise the distinction
between a custom value and a sentinel.

**Decision.** Preserve the existing frame name, link state and
placement. For an explicit, nonblank author description on a
nondecorative picture write one option on the rectangle after
its path, with `AltTextSourceType="SourceCustom"` and its
`CustomAltText` attribute. Use the same XML attribute encoding
as for names, preserving tabs, newlines and significant spaces.
Ignore the default sentinel. Never derive the description from
the name, caption or filename. Pass the decorative flag through
both picture adapters. A legacy missing-image rectangle can
still carry its description. Keep the native missing-resource
error and the original adapter warning.

**Verification.** Reopen each archive through both readers and
an independent XML parser. Check option ownership, counts,
ordering, values, graphic and frame transforms, media bytes,
companion names and all other expanded members against the
captures. All control packages without a description must stay
byte-identical. Keep #2595 separate for the two tall-picture
transforms. The desktop import and subsequent export in #2471
remain a separate test.

## 227 — Distinguish heading lookahead from text rollback

**Context.** #2596. The [first transition
comparison](results/composed/resource-transitions-before.json)
finds 136 heading differences in 404 states. In the 1.x
[line path](../../packages/postext/src/pipeline/build/pass/lines/lineFit.ts)
the heading looks ahead for room for a minimum number of body
lines. The following text can also roll a heading back when it
cannot split. An [atomic
picture](../../packages/postext/src/pipeline/build/pass/blocks/resourceBlock.ts)
advances independently. Its new column can be different from the
heading's column. The native adapter combines the two decisions
in one flag. A manual separator can also end a native batch
before the heading receives its final lookahead.

**Decision.** Keep the original line kernel. Pass the heading
lookahead for a following picture or authored separator. Limit
the previous heading's rollback request to successors that
actually use that keep. Preserve a new heading's own keep
setting, the handling of consecutive headings, the split rules,
empty columns and the separate chapter boundary rules.

**Verification.** Require the same heading and body line text,
sources, positions and baselines as both 1.x builders. Require
the same physical picture and caption placement, printed sheet,
vacated column and amount of room before and after the edit.
Keep all earlier matching controls intact and freeze the
independent break checks during this change.

## 228 — Separate the source of a float from its first eligible slot

**Context.** #2597. The [original float planner](../../packages/postext/src/pipeline/floats/floatPlacement.ts)
can queue an object on its first citation even when its explicit
declaration comes later. The [slot search](../../packages/postext/src/pipeline/floats/floatSlots.ts)
can use the citing column's foot or the next available head.
At the end of a chapter there may be no regular body after
a break. The [second capture](results/composed/resource-transitions-replay.json)
reproduces 168 differences in 516 break states. All source
notices match, including the four first-use rotation notes.

**Decision.** Refine [ADR 215](#215--separate-a-resource-label-from-its-placed-destination).
Keep the declared resource's semantic owner, numbering, frame
and label. Queue a normal float from the earlier eligible
citation in the same chapter. Keep the explicit placement for
inline content. A standalone illustration retains an actual
separator's destination even when there is no later prose.
Honor the requested end of its frame. A separator can advance
past an already occupied float slot. Native source and target
queries must distinguish each role.

**Verification.** Check one and two columns, empty tails, later
body text, a single and a double page break, column breaks,
both flow directions, four placement policies and the presence
or absence of an earlier reference. Require no change to the
separate heading matches, plate and rotation checks, video
posters and resource destination corpus. Inspect both initial
and retained pages and compare fresh solves.

## 229 — One media review for direct and retained clients

**Context.** #2589. A source warning, the picture and an
earlier vacated column can be in three different locations.
The original native diagnostic slice cannot encode those
three roles, a caption label or a resource key. A client
reconstructing the finding from a page must also know the
previous column, source spelling, placement policy and which
chapter first used the resource. The [baseline](results/composed/media-adapters-before.json)
records 18 of the 744 expected findings in this slice.

**Decision.** Add a revision-checked optional `mediaNotices`
operation to the existing session protocol. Return a resource
key, the discriminant and payload of the typed Rust notice,
both source encodings and a nullable zero-based physical page.
Absence of the capability is distinct from an empty result.
Keep the existing static diagnostic codes for older clients
and align their source and page when present. Use the typed
notices for the command's content report, preserving warning
severity, printed page labels, message spelling and line
references. Emit each event once. A direct Rust consumer can
retain the native notice without encoding a session reply.

**Verification.** Use two 1.x captures as independent oracles,
inspect both revisions and try a stale query. Compare the
CLI clients as processes with the same project bytes. Preserve
unrelated diagnostics. Measure retained query costs separately
from startup, layout and publication. Keep the distinction
between a manifest entry and editor metadata visible in
[#2598](https://github.com/drnachio/postext/issues/2598).

## 230 — Review literal directive lines in retained source

**Context.** #2599. A malformed embed such as `::resource{id=clip}`
prints as text and has no placed resource. A warning inferred from
resource placement will miss it. Inline rewriting can change the
length and spelling of a paragraph. Code, quoted blocks, list items
and headings have different rules from plain paragraphs.

**Decision.** Make this an explicit, cancellable query over a
snapshot. Use the retained parser's block classification, fence
vocabulary and original chapter slices. Keep the two 1.x tests for
a suspicious line separate from parser acceptance. In particular,
a standalone double colon token can deserve a warning even when
its name is known. Report its original trimmed half-open extent in
both UTF-8 bytes and UTF-16 units. Resolve a page through the
current fragments, including split paragraphs. Keep the source
location when no placement exists.

Leave printing, prose shaping and the existing diagnostic slice
unchanged. Do no new review work on the edit path. Share this query
across the Rust API, the command and revision-checked sessions.
Names and source coordinates remain structured until a client
needs a formatted message.

**Verification.** Freeze both public builders and the previous
native result before enabling the query. Require both revisions
to preserve page counts, lines, objects and convergence. Pin clean
negative cases, compare ordered names and coordinates, check stale
requests and retain the independent media tests. Measure the cost
of review separately from editing.

## 231 — Resolve compact bundle media without loading every picture

**Context.** #2598. A 1.x command opens a preset through
[readBundle](../../packages/postext/src/bundle/codec/read.ts)
and [resourceFromSpec](../../packages/postext/src/bundle/manifest/entries.ts).
A bitmap or SVG must exist, even if it is unused. When `kind` is
`video`, a missing playback file or poster is a warning. A missing
poster also changes the composition. The 1.x reader discards
`video.fileId` and `video.poster` in a bundle. An editor can
legitimately supply those same fields in an expanded resource.
The retained project and in-memory importers already rely on
deferred access.

**Decision.** Add an explicit operation on an opened edition
for compact bundle media. Use it for native publication commands
on archives and project folders. Leave raw unpacking and the
existing lazy and expanded input APIs available. Expose the
operation to Rust callers and retained clients that know their
input contract. Keep the saved declaration, locale choice and
unrelated files intact. Apply the operation to the selected,
localized catalog in source order before composition.

Validate names through the same confined path checks as a read.
A provider can answer a presence query from an index. ZIP and
memory maps use exact keys. A directory checks file metadata,
its limits and symlinks. When no metadata method exists, use a
cached read. Propagate invalid paths and budget errors. A missing
required image fails the operation. Diagnose unavailable movie
files and discard unavailable posters from the resolved edition.
A movie file must never substitute for its still image.

**Verification.** Pin the 1.x status, error, ordered warnings and
page count of 29 inputs as both ZIP and folder. Check the original
expanded media corpus separately. Measure indexed, deferred and
in-memory opening with up to 5,000 declared images. Count probes,
payload reads, bytes and allocations. A successful name lookup
does not certify pixels, checksums or colour profiles. Decoding
and verification still happen at the first content read.

## 232 — Retain print artwork and playback metadata separately

**Context.** #2594. A video image stores a poster key and the final
body size. The project can also name a playback file. A fallback
from a missing poster to a generic file takes a movie into an
image decoder and sometimes into a linked publication. The two
1.x references agree on placement, play controls, QR modules,
landing URLs and embed targets. The native path currently shares
only the placement.

**Decision.** Put byte-mode QR encoding in the existing dependency-free
layout crate for use by printed links and video. Preserve version
selection, automatic strength increases, tie breaking, and the 1.x
mask penalty. Keep the matrix separate from scale, colour, quiet zone
and placement. Retain the matrix once per repeated source when useful.
A large address outside the supported range retains its link and
omits the code. The reference is the project's [public encoder](../../packages/postext/src/video/qr.ts),
which credits [Project Nayuki](https://www.nayuki.io/page/qr-code-generator-library).

Resolve the video after body sizing. Keep a typed, shared description
on the native image, with body-relative artwork so moving a fragment
does not rebuild a symbol. Separate the watch target from the player
address, local file, poster key and MIME type. Apply the same service
recognition as the content review. Keep actual playback, host access
and policy enforcement in the consumer.

Paint poster or dark fallback, play mark, quiet plate and module runs
in that order. Reuse the body transform and existing vector paint
operations for complete and clipped display. The geometry is available
without an image decoder. A static exporter may read a poster, never
the movie as a picture. Preserve the semantic target when the format
supports it. Keep independent checks on actual file contents.

**Verification.** Freeze all byte-mode boundaries with both original
backends. Independently compare 51 physical placements, all four
correction levels, the nine positions, both turns, player overrides,
unknown services, timing and privacy options. Trace file access for
each of 60 publication cases. Keep valid poster data and non-video
results fixed. Distinguish an exporter that finishes from a visible,
labelled and operable result.

## 233 — Retain scaled QR modules without expanding a page of rectangles

**Context.** #2594 and #2447. A single physical code can add over
a megabyte of temporary display commands. The matrix and its dimensions
already belong to the immutable VDT. Both a complete list and a clipped
list pay the cost.

**Decision.** Add a borrowed module operation to the non-exhaustive
native display stream. Carry pitch, quiet zone, origin and colour with
the packed symbol. A backend can consume these fields directly or
visit the corresponding rectangle fills without allocating another
list. Preserve expansion order and the floating point arithmetic of
the original positioning. Keep the existing renderers on shared
primitives. Keep groups and tags outside the code. A client reading
raw commands should support the new variant before opting into the
new engine.

**Verification.** Reuse the locked matrix, physical command and file
oracles. Check error propagation mid-symbol. Measure construction and
expansion separately. A smaller in-memory command collection must
produce the same graphics on replay.

## 234 — Measure an ordinary picture before deciding where to fit it

**Context.** #2595. The 1.x [resource
builder](../../packages/postext/src/pipeline/resources/resourceLayout/resourceBlock.ts)
allows pictures to exceed the body. The Rust running-flow path limited
each still to the text area less two body rows, even with fitting off.
That changes both editable IDML placements of the uncut lamp in #2592.
It also loses intentional size and changes paragraph flow. The [first
still comparison](results/composed/stills-before.json) finds 560
different physical layouts in 900 states. 112 original frames extend
past the body, including 16 top edges of bottom floats.

**Decision.** Resolve author, document and file resolution at measurement
time. Keep the original metadata for inspection and print-size review.
Use the crop before limiting a bitmap to its slot. Scale vectors to the
measure. Separate the picture from its description and note. Reserve an
inside caption's band before fitting. A body-width legend can wrap again
after a resize. Reuse the existing legend shaper for each trial.

The optional full-page fit leaves one row of air after accounting for
the legend. Use a valid safe region inside the original crop before
reducing the width. The optional local fit uses the space remaining at
the actual point in flow. Never squeeze the body below the published
inline floor merely to avoid a column break. Keep fit decisions local to
each trial, including balancing and rollback, so a failed placement can
retry at the original size. The VDT records the final visible geometry.
Grid rounding applies to the reservation. Turned objects, full-page
plates and composed frame ladders keep their dedicated fit rules.

Report a naturally oversized placement with its source and page.
A float that cannot fit a text frame must make forward progress
without moving its own anchor back and forth. Preserve the actual
extents in editing, paint and export. The 1.x ordered warning projection
and the native frame diagnostics are separate assertions. An overflow
that matches a reference is still visible to the native consumer.

**Verification.** Keep both original builders and both document
revisions fixed. Check all sheet geometry, paragraph and legend text,
crops, effective PPI, baselines, notes and bars. Exercise real IDML
frames and transforms, individual display commands, repeated edits
and all three existing special picture routes. Track layout, update
and review costs separately.

## 235 — Keep a placed video poster editable in IDML

**Context.** #2600. The [first picture
comparison](results/idml-alternatives-retained.json) preserves
the linked or embedded still. It has no visible controls in Rust.
The [next comparison](results/idml-alternatives-combined.json)
preserves control geometry and activation, but substitutes a 22,656
byte SVG for a PNG. Its raster is correct under the crop. Both
readers now offer the author a different resource, the editable
crop is gone and the writer warns about the synthesized SVG.
[The eight earlier packages](idml/evidence/README.md) pin both
sides of this change.

**Decision.** A frame with a supplied poster owns the original
image, crop, alternate text and optional page item link. A caller
can relink or replace that image. Apply the same playback alias
guard and resource limits as other publications. Keep a shared
reference to the resolved controls and their local transform in
the native projection. Draw them as unassigned page items in
paint order immediately above the graphics frame. No duplicate
image, hyperlink, text alternative or movie asset belongs to
these decorations. Use a single compound polygon for the dark
QR runs. Emit its corners from the packed matrix when writing
the spread to avoid retaining commands for every run. Preserve
play shape, curves, ink, opacity and quiet zone. Use the same
reflection correction as the paint stream. A posterless video
keeps the existing self-contained vector fallback.

**Checks.** Preserve both readers' resource identity, graphic and
frame transforms, links, warnings, authors' unedited bytes and
the reference for every unaffected package. Compare visible
anchors in spread coordinates, including a turned placement.
Time retained and direct publication separately. A packaged
round trip with the two code readers cannot certify Adobe's
desktop importer. Keep that in #2471.

## 236 — Bind comic scripts to existing Markdown blocks (#2587)

**Context.** The current [arena decoder](../crates/engine/src/markup/decode.rs)
recognizes page and strip directives. In the [authored corpus](results/comics-before.json)
it finds all 275 directives. It exposes no panel list, dialogue, art,
split handles or balloon anchors. A document can also have a composed
page with the `comic` design role and no script.

**Decision.** Keep the scanner's existing code, comment, index and
block boundaries. Retain the public directive kind. Associate the
panel script with its block in a sparse, immutable chapter index.
Store offsets relative to the owning block so a preceding text edit can
reuse the script unchanged. Use Rust byte ranges at string boundaries
and expose UTF-16 correspondence for the host, including surrogate
pairs. A local range acquires an absolute position through the chapter
index for that revision. Keep a text panel's Markdown distinct from
speaker lines, captions, notes and sound effects.

A split defines an ordered tree. Parse its sizes once, retaining the
ranges and whether a size was omitted. Resolve each end of a slanted
divider independently. Report invalid sizes, separators, axes and
overflow without discarding recoverable cells. Bound recursion and
reject unrepresentable input with a structured error. A divider edit
rewrites the affected tokens where possible. Splitting or merging
cells may serialize the new tree. No operation changes the previous
source or a retained snapshot.

Keep logical order independent of the physical direction. Compute
gutter cuts and clip against each ancestor with the same polygon
primitives used for hit testing. The same geometry describes a page,
a spread before clipping to the two sheets, and a strip before moving
it to its flow slot. Separate panel authoring and geometry from image
resolution, lettering, page placement, output and input devices.
Resolve fonts, shape text and load artwork with the engine's normal
providers. Never read a file in a split or lettering operation.

**Verification.** Start with [source and grid controls](comics/corpus.mjs)
and [the 1.x public entry](comics/original.mjs). Both original hosts
must agree. Pin the source strings, every projected field, exact split
rewrites and hit answers before implementing a native counterpart.
Keep the inputs and expected results separate from timing samples.
Additional checks must exercise invalid scripts, actual pages, shifts
between revisions, accessibility, warnings, rendering and publication
before switching a host to a native implementation.

## 237 — Keep the full image and the source crop separate (#2587)

**Context.** [The comic frame controls](results/comics-art-before.json)
contain protected art, inset panels, overlays and lettering anchors.
An authored crop is a restriction on the source. A clipping polygon
is a restriction on the physical page. Mirroring and fit can expose a
letterbox as well as remove part of the picture.

**Decision.** Share fractional crop normalization and composition with
ordinary pictures. Keep a separate comic fit policy for protected areas,
focal points, letterbox recovery and reflection. Record both the visible
source in the original, unmirrored image and the physical rectangle
of the full image. Use the latter to project anchors, faces, avoidance
rectangles and tail targets. An overlay follows its underlying picture
when present. Clip the result to the frame at paint time.

Build frames in reading order from the typed script, retaining the
source panel index independently of the physical index. An inset has
its own layer and consumes no split cell. Resolve a viewer leaf before
calculating margins, gutters and frame style dimensions. Position a
strip in its flow slot at the caller's coordinates. The frame builder
accepts prepared metadata and looks up only referenced resources.
It never opens an image or asks a device to measure the page.

**Verification.** Check the crop kernel separately, then the strip
width, aspect, padding and height contracts. Compare complete panel
and frame records, including unpainted source slots, image identifiers,
alternative text, warnings and split handles. Keep these controls
independent of the eventual shaping pass. A spread declaration here
exercises the grid of one frame. It still requires a separate two-sheet
projection and reading order check.

## 238 — Compose a spread once and project its physical sheets (#2587)

**Context.** The [two-host controls](results/comics-sheets-before.json)
contain 112 joined panels. The legacy join inherits all 92 frame
descriptors from the left sheets, including their clipped coordinates.
Seventeen of 34 joins have fewer descriptors than visible panels.
Painting that array would lose part of the book. Recomputing a fit on
either side would also change the picture crop at the seam.

**Decision.** Keep one uncut layout with source identities, reading
order, fitted imagery and a reserved spine band. Derive each physical
sheet from it. Let paint overrun the cut by one pixel, clip divider
handles at trim, and assign each warning once by the original panel
centre. Retain the identity of a crossing panel in both projections.
Translate a strip by the origin of its transformed slot, leaving
image-local and source coordinates unchanged.

Expose the complete geometry to Rust consumers. Reconstruct the
historical join on demand for compatibility, with a separate borrowed
view of its frame descriptors. Keep the asymmetric frame list out of
native hit testing and resource enumeration. A change to the 1.x
interchange contract would require separate review.

Derive clips and borders from physical geometry. Rough borders depend on
the UTF-16 identifier, original index and absolute source position. Keep
that seed independent of the clipped frame's ordinal on its sheet.
The SVG adapter accepts resource addresses from the publisher and
performs no I/O. Backends can consume drawing primitives directly.

**Verification.** Check both halves, warning ownership, continuations,
join, flow placement, the exact rough vertices and each path separately.
Check inline and standalone XML, including accessibility attributes,
broken links, escaping and foreground art. These controls exclude
dialogue and do not establish parity for the lettering pass.

## 239 — Make comic word hints independent of the host (#2601, #2587)

**Context.** In 1.x, the comic breaker consults the current host's
word segmenter for text containing CJK characters. Those interior
word positions increase the line-break penalty and sometimes set the
Chinese in-word flag. The [frozen controls](results/comics-dialogue-before.json)
show that the no-segmenter fallback changes 706 of 3,650 prepared
variants. The [ICU4X dictionary trial](results/comics-icu4x.json) differs
on 70 of 323 inputs at the word-boundary level. The [Rust segmenter](https://docs.rs/icu_segmenter/2.4.0/icu_segmenter/struct.WordSegmenter.html#method.new_dictionary)
has a useful public API but would still require tailoring for this use.

**Decision.** Pin the lexical costs from the [ICU 78.3 CJK dictionary](https://github.com/unicode-org/icu/blob/release-78.3/icu4c/source/data/brkitr/dictionaries/cjdict.txt)
matching the reference host. Use a small native minimum-cost path
over candidate words. Follow the [ICU break engine](https://github.com/unicode-org/icu/blob/release-78.3/icu4c/source/common/dictbe.cpp)
for normalization, unknown characters and Katakana run costs. Reuse
the existing Unicode crates for script, normalization and ordinary
word boundaries. Keep the optional ICU4X trial outside the workspace.
Store the original [license and dictionary notices](https://github.com/unicode-org/icu/blob/release-78.3/LICENSE)
alongside derived data. Require a reproducible packer with exact input
digests. No runtime download, system ICU or locale-dependent initialization.

Use a sorted read-only index of word suffixes grouped by initial
character and length. Measure binary growth explicitly. Avoid building
an in-memory trie on first use. Restrict dictionary effects to comic
word hints. Ordinary CJK typography and the SEA dictionary keep their
own rules. A UTF-16 position in prepared lettering still addresses the
original script after replacement, expansion, direction controls,
vertical grouping or emphasis. Break scoring must respect ruby and
oriented spans before consulting any linguistic hint.

**Verification.** Retain word status separately from candidate scores,
the no-hint controls, all prepared units and their style/source records.
Use the same sequence of tests against direct Rust and compiled WASM.
A passing word dump alone does not establish parity for the lines or
their final balloon placement.

## 240 — Share lettering contours and their numeric policy (#2605, #2587)

**Decision.** Keep one document-space path per body, together with the
hull for clearance and the inner core used by rays, tails and necks.
A burst may substitute a side of its outline when it grows a tail.
Keep this substitution local to that candidate. An unpainted body
still reserves space. Move a trial by translating retained geometry.
No renderer chooses a tail, tessellates a new hull or repositions type.
Use the same `Point`, `Rect` and `PathElement` types as native paint.
Source-derived seeds consume UTF-16 units. The random step is shared
with the panel strokes. Balloon randomness uses [0,1) and accepts a
zero seed. Existing signed noise keeps its own zero-seed rule.

**Numeric evidence.** The [paired probe](results/comics-precision.json)
compares 29,925 operations on the M4 with the same binary64 inputs
on native Rust, bare WASM and Node. Standard sine differed between
Rust targets on 136 of 3,234 samples, cosine on 131 of 3,234, powers on
1,447 of 20,223 and distance on 429 of 3,234. Small errors can change
a minimum-area choice, resampling count, nearest vertex or selected
spike. Use [libm 0.2.16](https://docs.rs/crate/libm/0.2.16)
without [default features](https://docs.rs/crate/libm/0.2.16/features)
for sine, cosine and powers. Use max-scaled two-term distance with
square root, which also agreed with V8 on all tested pairs. These four
choices gave zero native versus WASM differences. Against V8 the pure
Rust sine, cosine and powers still differ on 47, 32 and 1,447 inputs,
respectively. Maximum absolute differences were 1.12e-16 for the first
two and 4.45e-16 for the last. Check exact output topology, path text
and placement decisions in addition to the unrounded coordinates. Keep
the original digests. Report differences even when they are invisible.

**Distribution.** Limit this exact-version dependency to
`postext-engine`. It adds one Rust package with a build script and
no runtime dependencies. The legacy `postext-wasm` kernel retains
the std-backed `core_maths` patch for reproducible builds. The kernel
had zero build scripts before this decision. The standalone engine
already had three (serde_core, serde_json and zmij) in the minimal
WASM graph. Check the real dependency graph after the change, regenerate
the aggregate lockfile source stamp and compare the optimized kernel
bytes. Bitwise equality of a sample computation is independent of
cross-host reproducibility of compiled artifacts. Keep the two gates
separate. No graphics library or system math binding is required.
## 241 — Preserve side selection at a sampled vertex (#2605, #2587)

**Amendment to ADR 240.** Keep the geometric model, the shared generator
and max-scaled distances. Replace the proposed `libm` dependency before
shipping. Reuse [pxfm 0.2.2](https://docs.rs/crate/pxfm/0.2.2) for
positive real powers, with default features disabled. This locks an
existing raster dependency into the minimal graph as well. It is Rust,
has no runtime imports or build script, and needs no GPU. Its use here
is independent of the optional image decoder. Keep a small, bounded
[angle reduction and evaluation](../crates/engine/src/comics/lettering/angle.rs)
in Rust for lettering only. Preserve the operation order of the
[reference trigonometry](https://github.com/nodejs/node/blob/v24.22.1/deps/v8/src/base/ieee754.cc)
on the M4, including explicit fused products and a separately rounded
residual. The largest argument comes from the eight-sample wave at
2^20 vertices. Distribute the
[original notices](../crates/engine/data/CONTOUR_NOTICES.txt)
with the source and with binaries using this component.

**Failure of the original proposal.** All 96 complete body cases agreed
between the first native and bare module builds using `libm`. Against the
frozen 1.x traces only 38 were exact. 15,443 fields differed, including
four SVG strings. Two values near a half-centipixel crossed the rounding
boundary in `electric/0` and `wavy/1`. In `electric/4`, sample 37 of 74
fell on the other side of a core vertex. The chosen outward normal
changed and the y displacement reached 0.6057796172116525 px in the
original and translated contours. Enabling `libm/arch` as in the
standalone SDK had no effect on either target. Using `pxfm` for all
three functions left five SVG differences and moved a sample in
`wavy/10` by 0.5106025163673316 px. A global tolerance on the earlier
power or trig samples would have missed both defects.

**Evidence.** The [extended arithmetic check](results/comics-arithmetic.json)
keeps the [original experiment](results/comics-precision.json) intact.
Node 24.22.1 on this arm64 machine has `--use-std-math-pow` enabled.
Other host math libraries can select a different last bit. On this host
the chosen sine and cosine agree with all 6,468 samples. The 20 recorded
power disagreements in 20,223 samples have magnitude at most 1.12e-16.
Independent decimal evaluations at 65 and 110 digits both round to the
Rust result in those cases. The new policy produced zero native versus
WASM differences on all 29,925 operations. Every geometry comparison
still uses exact numbers and strings, including for the four affected
paths. This is measured agreement on the recorded inputs. Keep testing
the target-specific math paths in `pxfm` on new platforms.
## 242 — Separate dialogue ranking from final line paint (#2606, #2587)

**Decision.** Accept the prepared string, its UTF-16 opportunities
and an in-process fallible advance provider. The provider belongs to
one preparation, face choice and writing mode. Retain the width of
a substring by boundary pair within that search. An aspect change
rescales the score. A different length constraint can require different
breaks. Neither changes the face. Keep only a bounded number of
alternative sets, and release the entire measurement cache at the end
of the operation. Native callers can borrow the ranking or retain
individual immutable line groups for subsequent painting.

A width is meaningful only in context. The first letter of an Arabic
run, kerning over a cut, CJK punctuation, tracking, orientation and
ruby can all make the answer differ from subtracting two prefix
widths. Use an actual measure of the selected substring. A separate
prefix of text **classifications** suffices for punctuation-only and
one-character penalties. Keep Unicode classification, source ranges,
and width measurement separate.

Use a segmented triangular table for legal positions. No entry may
cross an explicit newline. Bound storage and work before a long
utterance can allocate a dense matrix or run an unbounded search.
Retain two rows of running costs plus the chosen predecessor indices.
Visit possible starts and cuts in original order and update only on
strict improvement. Preserve discovery order when scores and line
counts tie. Cancellation discards an unfinished set without publishing
a partial ranking. Invalid cut positions and invalid metrics are
structured errors.

**Independent checks.** The [original line report](results/comics-lines-before.json)
retains host digests for prepared text, intervals, the measured width
table, all ranked choices at three constraints and the top three
actually typeset alternatives. Check ranks with those widths first.
Then check the native measure and line layout using the same font
bytes. The first gate alone does not establish glyph, bidi, annotation
or painting parity. Reuse the CJK classifier with enclosed numbers
disabled for the script test and keep the original forced-line
exception to the lone-line penalty. [ADR 241](#241--preserve-side-selection-at-a-sampled-vertex-2605-2587)
also applies to the oval profile used in the search.

## 243 — Preserve the drawing request and its source when shaping lettering (#2606, #2587)

**Decision.** Set a block once. Place its metric rectangles without
shaping the losing placements again. After placement, expand the
selected blocks into ordered runs of positioned glyphs. Each draw
keeps a face, an affine transform from the horizontal baseline, a
colour, a logical interval and a slice of the glyphs. Keep the text
separate from any cell substitution. For example, a pair of tall
punctuation marks can share a single compressed cell. Its paint text
can differ from the source. Reading glyphs belong to the annotation
and reference its base. Use the same UTF-16 offsets and font IDs as
the rest of the publication.

Use the existing shaper, glyph metrics, bidi permutation, vertical
cell classifier and regional punctuation rules. A positioned glyph
includes the OpenType offsets before applying the run transform.
Keep a quarter turn exact. No dependency on a path backend, the DOM,
Canvas or a glyph atlas. A consumer can query the geometry, reuse its
own cache or ask for outlines. Preserve a missing glyph as ID zero
with a queryable location. Callers need to know about missing coverage
before publication. Substituting a different face after measuring the
block can move the lettering outside its contour. Resolve that change
before line selection, with a matching measurement policy.

**Evidence.** The 1.x interchange has runs and metrics. It does not
specify the actual glyphs selected inside a browser. Capture the
original painter's submitted strings, direction, transform, colour,
spacing and resolved face. Probe its own OpenType implementation
separately on each exact request. Keep the raw cluster, advances
and offsets in the comparison. A zero in this probe is a coverage
result for the pinned file. Browser fallback, hinting and the final
appearance of the raster are independent tests. Compare all calls,
including empty ones, before changing any callers.

The [reference](results/comics-glyphs-before.json) is bound to the
exact [1.x blocks](results/comics-lines-before.json). Preserve both
digests. No original host, projection or serialization is required
to consume the native data.

## 244 — Keep the panel, shape choices and search separate (#2607, #2587)

**Decision.** Build a typed lettering scene once for each panel. Use a
common page coordinate space for panel edges, speaker anchors, faces,
soft and protected zones, overlaps, neighbouring art and previously
placed lettering. Keep the uncut polygon, live polygon, visible inset
and border inset distinct. Reuse the grid's distances and predicates.
A lettering half-plane uses exact inside tests with a point-relative
dot product and retains coincident intersections. The panel divider
uses its own tolerance and merges vertices. Changing either policy can
alter candidate positions.

Retain a typed target. A borrowed head or mouth identifies a specific
anchor. An authored point at the same coordinates is a distinct
request. The original implementation relies on object identity for
the speaker exclusion in the tail cost. Exchange the anchor index
and feature explicitly. The Rust API must not depend on heap addresses,
strings of rounded coordinates or a serialization round trip.

Generate possible origins once per unit and variant in their original
order. Quantize only the deduplication key to half a pixel. Preserve
the first representative's actual coordinates. Bound grid work and
reject invalid scales or a step that cannot advance. The exhaustive
search considers cheap primary shapes first and only requests spare
shapes after the original threshold. Retain separate hard and soft
scores, reasons and fallback levels. Keep tie-breaking deterministic
including UTF-16 ordering of equal-rank identifiers. A diagnostic
observes the chosen layout, never a transient failed attempt.

Keep scoring data separate from text and painted outlines. Select
by indices and render selected options only. Never copy every glyph
array when comparing two positions. A source-only displacement can
share layout and adjust local offsets. A change to a prior panel's
obstacles invalidates dependent later positions. Key any reusable
result on the actual inputs, including faces and measurement policy.
Do not cache based on the panel index alone.

**Proof.** [The geometric probes](results/comics-placement-before.json)
preserve scene derivation, all candidate origins, both border policies,
the original chosen positions and evaluations with named terms.
Check those independently of the complete search. Separately time
the search and the full panel, including a public cache hit and an
uncached panel. Keep display, annotation, publication and whole-page
acceptance in #2587.
## 245 — Keep placement state local to one search (#2607)

**Decision.** Accept a validated immutable contest and an optional
number of primary variants for each unit. Keep the alternative bank
and anchors immutable. An expansion request includes every spare
variant in the second search. Record the request even if there are no
spares or the original layout wins. This distinguishes the retry
threshold from the outcome. A caller generating expensive alternatives
lazily may run the first pass with just the primaries and inspect the
result before creating them.

Use unit and variant indices in trial layouts. Keep each search's
candidate lists local to its panel and the input in reading order
separate from the evolving placements. Check cancellation while
enumerating trials. Limit both retained origins and evaluation work.
An error returns no partial layout. Do not retain obsolete drafts in
a process-wide cache.

Reading order, large-body and speaker order each have specific
conditions for execution. A strict comparison has an absolute
tolerance of 1e-9 for local decisions and 1e-6 for repairs. Preserve
the order of tied candidates, cost additions, and improvement passes
under optimization. The saved per-item score from a trial can differ
from a final score after a later move. Recompute final costs and
diagnostics against the actual placements, preserving the original
ordering of diagnostics before sorting the public result.

**Evidence.** [The pre-port probe](results/comics-placement-before.json)
includes the winning variant, level and position of every unit.
[Independent crossing inputs](results/comics-crossings-before.json)
exercise pair repair without providing the expected positions to
the search. Keep the separate whole-panel timings and body, text,
paint and source checks in #2607 and #2587.
## 246 — Compose lettering from text and retain source-local panels (#2607, #2587)

**Decision.** Accept styled logical text, panel geometry and explicit
measurement policy. Reuse the dialogue worker and the caller's
typefaces. A primary set of shapes for each text is deduplicated
by actual line boundaries. Join compatible adjacent speakers before
forming alternatives. Use the same placement API for primary and
deferred shapes. Fit and score in local coordinates. Translate the
chosen bodies first into the group and then into page space, in that
order. Move the typeset block by the combined displacement. Preserve
this arithmetic for reproducibility. Paint once for the group and
keep a semantic item and logical text per constituent utterance.

Retain a complete typed result by shared ownership. Each result
carries the source base separately. Preserve the correspondence for
both UTF-16 units of a supplementary character. Emit a printed-text
map only when the printed lines agree with the prepared slices after
stripping isolate controls, and every printed position has a source.
Unmapped text still has its declared source range. A uniform change
of source origin may borrow the same composition. A relative map
change, new style, new obstacle, changed policy or different font
inventory requires a fresh result.

Keep the bounded panel cache on the worker. Compare the typed inputs
and the actual font library. A retained copy of the font catalog
detects copy-on-write registration even if the worker has been
replaced with one having the same face count. Keep work budgets,
cancellation and immutable output separate from presentation. Return
a cancelled job without inserting a partial result. Do not retain
the alternative bank in a cached final panel.

**Evidence.** [The full-panel baseline](results/comics-panels-before.json)
starts from styled utterances and registered font data. The separate
[shape inputs](results/comics-solve-before.json) allow checking every
alternative before choosing a placement. Verify a fresh composition,
an exact cache hit, uniform source relocation, real invalidations and
selected paint. Project-level style interpretation, physical panel
order, export and page interaction stay in #2587.

## 247 — Resolve project lettering once per effective page density (#2608, #2587)

**Decision.** Keep project defaults and standalone presets separate.
`Presets` describes the public lettering playground. The document
resolver in [1.x](../../packages/postext/src/defaults/comics.ts)
has different fonts, style names, units and role defaults. Read
the existing document configuration once into typed styles and cast
entries. Resolve dimensions relative to the effective page DPI and
the style's scaled em. A viewer leaf can change that DPI. Apply
individual overrides when reading the script. Keep the existing
`Style`, `LetterItem`, `PanelArea` and solver as the single downstream
path. No font downloads, browser measurements or JSON conversion
belong in that path.

**Precedence.** The first balloon style with a given ID wins.
The last cast declaration with a given speaker ID wins. Choose the
written style if known, then the speaker's style for speech, then
the role and finally speech. A custom style inherits the base
settings independently of author edits to the speech style. Keep
the locale rules for CJK and RTL leading, slant and script-specific
display faces. A zero halo specified by the user suppresses an
automatic halo even though its measured length is zero.

**Page order.** Fit all panel pictures before preparing text.
Earlier protruding lettering and other panels' protected artwork
can affect later positions. Derive a scene in that order. Reuse a
`Lettered` result only after checking its entire effective input.
Use fence-local coordinates even if the script moves in the chapter.
Keep source ranges separate from pixel translations. Split a spread
after lettering the whole, then use the selected body centre for
sheet assignment. Preserve joins, labels and the original warning
order. Keep flow inside text panels and book pagination as distinct
integration steps.

**Verification.** The [catalogue](results/comics-catalogue-before.json)
isolates configuration and cast precedence. The
[illustrated-sheet probe](comics/illustrated.mjs) records arguments
at the original panel boundary, verifies results with observation
disabled and measures fresh and retained calls separately.
[Font preparation](comics/prepare-illustrated.mjs) is a test setup
step. The registered input contains 29 full static files. The earlier #2607 test uses episode
subsets. Use the same files on every host.

## 248 — Preserve the size of fitted text on the JS measurement path (#2609, #2608)

**Context.** The first full run of the illustrated-sheet fixture on
1.x + WASM reported twelve missing shorthands for registered faces.
Three fitted sizes had sixteen fractional places. The file adapter
accepted fifteen. The stand-in canvas then read trailing digits as
a new number. One Arabic glyph at `6.0750223214285715px` measured
375111607142857.5 px instead of 6.840475133928571 px. This is
independent of script selection, missing glyph fallback or cropping.

**Decision.** Preserve the finite pixel value across the CSS boundary.
Share the numeric reading between the file adapter and stand-in
canvas, admit the shortest decimal output including exponent notation
and reject malformed or overlong tokens as a whole. Preserve linear
scans. Do not reproduce an erroneous half-em advance in Rust.
The direct interface already carries the size as a number.

**Evidence.** Pin the original list, independently shaped widths from
the same physical files and original sheet digest [before the
change](results/comics-precision-before.json). Compare both JavaScript
hosts before and after the correction. Report every changed plate,
including later panels affected by earlier placement. Keep the
original stamp and the unmeasured-font guard.

## 249 — Distinguish an ideograph's axis from a file probe (#2608, #2606)

**Observation.** The 48 smaller full-sheet controls expose a vertical
request for Comic Neue. The face lacks 中. The 1.x file adapter lays
out the probe with the font's own glyph zero. Its bounding box runs
from 0 to 681 with 1,000 units per em. At 100 px the upper edge is
68.10000000000001. Taking its midpoint, dividing by 100 and rounding
to thousandths yields 0.341. The native physical-axis API returns its
documented 0.38 default when the character is missing. This difference
moves the first vertical baseline by 0.585 px at a 15 px em.

**Decision.** Keep coverage, fallback selection, public face metrics,
normal paragraph layout and missing-glyph reporting intact. Share the
regular-cut lookup and 100 px conversion. For a file-measured
lettering block, use the actual measured outline of glyph zero when
there is no mapped probe. Keep the existing size threshold and valid
centre limits, including for a replacement outline. Record whether the
metric came from a substitute. This changes neither font membership
nor the characters in the text, VDT or export.

**Verification.** Use the [illustrated replay](comics/illustrated.mjs)
with `--illustrated --smoke --axes` on both original hosts. Each of the
16 regular families gets one vertical script with that same probe.
The initial native and bare-module runs agreed with each other, and
with ten original cases. The six remaining families were Comic Neue,
Comic Relief, Bangers, Playpen Sans Arabic, Noto Kufi Arabic and
Archivo Narrow. These produced twelve different scalar values, the
stored axis and the baseline in each case. The largest displacement
was 1.74 px. The [auditor](comics/audit.py) pins the original inputs
and results for this group and for `--examples`, the 48-sheet-job
subset that first found the defect.

## 250 — Bound repeated geometry tests within a panel search (#2610)

**Context.** Unchanged sheet calls reuse the final lettering of a
panel. A one-character edit invalidates that solution and may affect
later panels. On the [illustrated workload](BENCHMARKS.md#native-illustrated-sheets-2608)
the fresh balloon-kinds page costs 323.570250 ms on the M4. Sampling
a single direct replay at 1 ms for seven seconds found 3,670 top
frames in the pair evaluator, 467 in the art evaluator, 437 in the
polygon predicate and 213 in constructing a footprint. The 1.x
algorithm scans each shape against neighbouring balloons in a number
of different sequences. The ordered scan cache avoids identical
sequences. Changing one neighbour still repeats all the intersections
against the others. A single core can have 96 edges.

**Decision.** Reuse exact geometric results within a single search.
An origin in a search's pool identifies the unit, variant and exact
translation. A fixed neighbour is identified by its unit, variant and
exact translation in the same contest. The concession level affects
scene protection and margins but does not change the body polygons
or connector positions. Keep the two identities separate. Use bounded
scratch space and fall back to direct evaluation when full. Discard
the scratch space with the search. Keep the public individual score
and its term breakdown as an independent uncached path.

Preserve scoring term order, including tangencies, near-edge cases
and every signed weight. Do not aggregate neighbouring costs before
adding them. Do not approximate the boundary predicate or assume
generated convexity for public variant inputs. Every visited candidate
still consumes the existing evaluation budget and observes the same
cancellation checks. The optimization has no effect on a finished
panel's lifetime or invalidation policy.

**Checks.** Use the [actual edit](BENCHMARKS.md#changing-one-utterance-2610)
and the existing unconstrained, crossing, signed-weight, mirrored,
translated and generated cases. Compare all recorded decisions, cost
fields, diagnostics, downstream solver inputs and projected sheets.
Run both targets over the broad set. Retain the twelve existing
coordinate differences with the interpreted hosts and investigate any
additional change separately.

## 251 — Reserve comic leaves before resolving the board (#2611, #2587)

**Context.** A template with the role `comic` controls the design
rules of a normal composed page. A `:::page` script has its own split,
artwork, typography and constraints. The [original book comparison](BENCHMARKS.md#original-book-flow-around-comic-pages-2611)
also shows why measuring such a fence as an ordinary atomic paragraph
is insufficient. A spread opens on an even physical leaf. A leading
parity blank, the binding edge, asymmetric margins and preceding
body columns determine what each side sees. A soft trailing break
must not add an extra body page.

**Decision.** Add a source-addressed control to the existing book
flow. Reserve one or two consecutive physical entries in the fixed
page stream. Use the same break, parity, limit, numbering, running
title and page delivery machinery as the rest of the book. Hold off
on geometry until physical indexes are known. Supply the actual trim,
bleed and mirrored content to the existing frame and lettering APIs.
Solve an uncut spread once, then use its physical left and right
projections in binding order. Do not copy the full board into both
sides. A real parity page has its own folio and ordinary master.

Represent one physical projection with an immutable VDT object inside
a source-bearing fragment. Provide borrowed access on the fragment and
a convenience lookup on a dedicated page. Use the ordinary block index
to relocate a page after source changes. Keep all script-local offsets
relative to the opening fence. The source index, page instance,
physical side and original panel number are distinct. A running
element filter can use the existing `Comic` design role. The switch
for running content on a script page must not change template pages.
Reserve the same object for the later inline strip path, where the
fragment transform locates the fitted rectangle in body flow.

**Consequences.** Keep mutable shaping buffers and bounded lettering
reuse on a worker. The immutable object can share a solved board and
its positioned glyphs. No dependency on a renderer, JSON projection
or host font registration callback enters pagination. Reading a page
or hit-testing a panel must not reshape its text. A text frame, image
or export path that cannot yet consume part of the object needs an
explicit diagnostic. Check both kinds of page independently, including
ordinary prose, a following heading, a relocated fence, right binding
and a missing picture. Test cancellation before publishing either half
and retain the old snapshot on failure.
## 252 — Resolve design text in its book context (#2611)

**Context.** Measurements from the standalone sheet interface matched
the corresponding captures. Feeding the same data through the first
book implementation exposed 143 scalar differences across three
asymmetric-margin controls. The maximum difference was about
4.55e-13 px. Three chapter projections also differed. The displacement
in a Japanese chapter exceeded 200 px despite identical panel geometry.

**Decision.** Reflect the resolved rectangle with the same subtraction
as `mirrorContentArea` in the original book. Resolve the shaping
language and punctuation policy from the actual publication. Reuse
the paragraph composer's CJK settings and pass them to the lettering
worker. Reserve full punctuation cells, without hanging, compression
or additional Han–Latin spacing, during width search. Apply the
resolved punctuation settings to the selected lines. The lettering
locale can change the vertical metric region independently of the
document's region. Include the settings in panel equality and cache
identity. A standalone catalogue retains the prior defaults.

**Verification.** Replaying the 47 original captures with these changes
preserves the visible lines, positions and widths in all twelve
translations and the original right-binding geometry. The standalone
sheet comparison remains separate. Making the shared CJK settings
comparable changes the embedded source stamp. Rebuilding the shipped
line-breaking module from the pinned inputs produces the same 1,368,433
binary bytes.
## 253 — Draw comic sheets through native paint commands (#2612, #2447)

**Context.** The [original command capture](BENCHMARKS.md#original-graphic-commands-for-comic-books-2612)
shows that a panel's clip, ground and picture belong together. Its
border is outside the clip. Pop-outs come after the last panel.
Joined dialogue can share a single stroked and filled outline. A
sound effect can lean, rotate and have two passes of contrasting ink.
Projecting everything as independent rectangular images discards the
shape and the source of the text. The original page-faithful display
items simplify some of these operations.

**Decision.** Keep pictures, paths and glyphs addressable through
the shared display list. Include a scoped contour clip, dashed
stroke and glyph halo. The ordinary glyph pass carries logical text
and the outline pass is decorative. Identify panels and lettering
groups for assistive readers and tools. Use the same affine mapping
for ink and interactive geometry. Preserve a whole picture at its
actual destination under the clip. A mirror is a local transform.
Clip the ground and panel art, restore, stroke the border, then paint
all cut-outs, dialogue groups and effects in their established order.

The immutable VDT may prepare and share derived panel geometry lazily.
Do not reshape or re-run the placement search during playback. A rough
stroke includes its original UTF-16 position in its seed. A page
relocated by an edit must account for that seed when comparing pages,
even if the underlying script and geometry are unchanged. Keep image
bytes deferred to the consumer. Paths and dimensions retain native
precision. Only interchange probes should round to match serialized
1.x outlines.

**Verification.** Capture the native stream before backend-specific
encoding. Check state restoration, picture positions, text and effect
transforms, all stroke passes, article order, regions and actual
clipping in publication outputs. Prevent an unsupported operation
from making a consumer silently omit an authored picture or line.
Check accessible text and image descriptions separately from pixels.

## 254 — Reserve a strip in the ordinary flow (#2613, #2444)

**Context.** The [original flow controls](BENCHMARKS.md#original-in-flow-strip-books-2613)
show an atomic resource in an ordinary column, spanning band or float.
The entire block occupies the measure. Art may occupy less, with a
caption above or below. In vertical and mirrored flows the block's
advance and the directions in the artwork are distinct. A caption
can participate in resource numbering even when there is no image
identifier for the strip itself.

**Decision.** Reuse the native atomic display reservation, reference
counters, caption composer and existing strip sizing. Derive the
artwork from the original comic fence and compose the local grid and
balloons once at the measured size. Retain the local placement inside
the slot. Move it onto the sheet with the actual placed block.
Expose the artwork from the fragment and distinguish in-flow strips
from dedicated comic pages. A strip must not suppress ordinary
running furniture, reserve a parity page or acquire the role of a
whole-page comic. Its lettering follows the same paint and reading
contracts as a full board. Retain caption text separately from the
placeholder used by 1.x to carry an inline height.

A known type with nonempty caption participates at the script's
logical position. An earlier reference cannot advance the counter
for that strip. Preserve resource precedence and the first named
strip when identifiers collide. Keep anonymous numbering separate
from user identifiers. Check transitions with and without a title,
body text, a caption, floats, neighbouring strips and page breaks.
Compare actual placed geometry and source fields. Do not copy
expected positions or solved art into the input.

## 255 — Track column cuts and spacing at their point of origin (#2613)

**Context.** The [column probe](BENCHMARKS.md#column-capacities-around-strips-2613-2615)
found a discrepancy in the usable area of 122 columns even with
identical content positions. A single cut per page cannot represent
the columns before and after a spanning item. Replaying a heading
keep in the VDT builder would duplicate the kernel's decisions about
minimum lines, heading groups and available height.

**Decision.** Address cuts by page and band. Consume head reservations
against the same cut in every column. Keep logical row positions in
pagination until the VDT builder resolves a physical frame. Retain the
flow depth of a span separately from the extent of its transformed
rectangle. After a successful strip placement the grid snap determines
the remaining height afresh.

Have the kernel report an optional `HeadingRewind` as it returns the
boxes of a trailing heading group. The connecting spaces still count
against the old column in the current layout contract. Store only
nonzero events from the selected trial. Keep them outside both the
packed slices and the fragments. The existing public pagination entry
points keep their signatures, flag meanings and buffer sizes. A caller
that records trial events must discard the observations of rejected
cuts.

**Consequences.** A cursor can report occupied depth beyond the last
visible glyph or paragraph. No synthetic text, extra heading fragment
or JSON round trip is needed. A single physical page may now contain
several disjoint sets of balanced columns. The print and interactive
clients share the same rectangles. Picture resizing is a separate
decision and has its own source-window controls in #2615.

## 256 — Offer a float the spare whole rows in its own column (#2615)

**Context.** For a cited picture with a protected area, the 1.x
[gap scan](../../packages/postext/src/pipeline/columns/columnBalancing/columnGaps.ts)
and [proposal](../../packages/postext/src/pipeline/columns/columnBalancing/proposal.ts)
use different information from the first measurement. Only a settled
page reveals the free rows, the text that must stay with the anchor,
the other column bottoms and whether a forced break closed the page.
The [original controls](BENCHMARKS.md#protected-floats-before-growth-2615)
also include two unsettled 1.x inputs.

**Decision.** Keep the natural display available during pagination.
Reuse the existing source-window and picture measurement code, including
the intersection with an author's crop. Keep protected regions in
source coordinates. Use the actual placed body width, the protection
limit, the page fit limit and the current frame to compute the
candidate. Claim only complete lines at the body pitch. Resolve the
claim before loosening ordinary paragraphs. Reuse the float reservation
and placement paths for any retry. Keep an opportunity to cancel before
committing the changed placement. Discard a trial that displaces the
text the proposed gap was measured against.

Check travel of the picture separately from its source, captions, notes,
neighboring paragraphs, column capacities and convergence. Keep the
display at the same position in reading order. Never mutate the
published snapshot, scale a legend with its picture, or teach a
binding to reinterpret the source window.

**Consequences.** A taller destination at constant width can reveal
less of the sides. The crop has to reach the native display list
and publication backends, even when the file and intrinsic dimensions
have not changed. The host can return an unsettled layout. Preserve that
observation separately from a usable native result.

## 257 — Keep the designed heading attached to its source block (#2614, #2617)

**Context.** In chapter 10 of the guide, a heading occupies 1,495 px of
a two-column sheet. The original title still has two ordinary lines.
The subsequent paragraph moves by 1,170 px when only those lines and
the usual title spacing contribute to the reservation. A comparison
restricted to the composed frames on later pages misses this error.
The [archive survey](CONFORMANCE.md#advanced-heading-use-in-projects-2617)
also finds several inline designs on the same sheet. A single optional
page opener would lose these uses.

**Decision.** Resolve the level and named style on the authored
heading. Measure its slot in the logical writing frame before the
page cut, using the same lengths, fonts, substitution and placement
primitives as final drawing. Preserve the separate observations made
by the [measurement pass](../../packages/postext/src/pipeline/pages/headerFooter/designMeasure.ts)
and [page pass](../../packages/postext/src/pipeline/pages/headerFooter/pageOpener.ts).
The former uses provisional page values and distinguishes intrinsic
depth, explicit minimum, moving text and decorations excluded from
the reservation. The latter resolves final page and resource values
against the assigned rectangle. Honor the page grid once. Keep the
column that owns the heading and limit the columns around it.

Retain one logical heading and one source identity through pagination,
outline, running title, hit testing and accessible publication.
Expose ordered artwork and positioned lines by reference. Do not send
the covered title to the display list a second time. Reuse the native
drawing operations and the same resolved assets in each output.
Preserve diagnostics for elements that cannot be laid out. Bindings
must not calculate a band or reconstruct one from a painted bitmap.

**Consequences.** A retained revision must check the actual heading
context, including attributes, resources and page assignment.
Changing a lead can move the rest of a chapter even when the outline
has the same title. Keep independent comparisons of the reservation,
placed artwork, ordinary body and composed pages. A match for one
does not clear the others. Retain the distinct part-page and hidden
heading paths, with regression cases for each.

## 258 — Resolve physical sheet sizes after edition selection (#2620)

**Context.** A named trim defines the physical size on each axis
that the selected edition leaves implicit. After copying the global
factory values into a configuration it is impossible to distinguish
a missing dimension from an explicit 17 cm width or 24 cm height.
The same problem arises when a template replaces a book's trim.

**Decision.** Share a [typed catalogue](../crates/engine/src/style/trim.rs)
between template validation, normalization, edition defaults and
physical template placement. Preserve each declared unit through
pixel conversion. Resolve an axis from its explicit value, then
the selected preset, then the surrounding default. A custom sheet
contributes no implicit dimensions. Read margin mirroring from the
template when supplied. Apply defaults only to resolved styles.
Leave the authored manifest, Markdown, selected edition and other
templates unchanged.

**Consequences.** A new trim changes line breaking and pagination
before it reaches a writer. Every consumer reads the resulting sheet
geometry. Check the original hosts and both direct paths, and also
inspect actual SVG view boxes and PDF media boxes. Exercise a
deliberate factory dimension on each axis and an inherited value
surviving a localized preset change. Keep geometry differences
after pagination separate from the sheet configuration test.

## 259 — Place flow rows in the physical column's order (#2621)

**Context.** The break solver exposes consumed height. The 1.x
[block placement](../../packages/postext/src/pipeline/blocks/placement.ts)
subtracts leading space and then block height from the remaining
column budget. A grid-aligned heading owns space up to a specific
grid line. A [foot figure](../../packages/postext/src/pipeline/build/pass/floats/floatPlace.ts)
can be released after text has already spent some of that budget.
Reordering the arithmetic changes the low bits of the VDT, even
when line and page breaks are identical.

**Decision.** Preserve the kernel's break and grid flags, exact
leading debit and full logical coordinates. Replay the physical
reservations in [Bands](../crates/engine/src/layout/flow/bands.rs).
Charge a balance cut when it takes effect, a figure below a
citation after its release and the remainder of a snapped row from
the current cursor. Only columns with a deferred debit need a list
of previous foot depths. Keep the reservation history local to
pagination. Use the same placement on fresh pages, at a resumed
column and when reflowing a retained page.

Translate a horizontal paragraph's local baseline once. Store its
correction with [PlacedLine](../crates/engine/src/vdt/model.rs),
so the same shaped line can serve multiple physical origins. Paint,
glyph queries and exchange use the placed baseline. A composed
frame keeps its independent transforms and final upright line
origin. Vertical lines retain their central axis.

**Consequences.** A slice retains one extra scalar of spacing.
A placed line retains one scalar for baseline translation. No
glyph buffer needs to be copied for this correction. The 0.1
preview now constructs independent lines using `PlacedLine::new`.
The pre-existing Rust CLI wrapper, serialized VDT and binding
protocols keep their signatures. Check physical coordinates
exactly on fractional trims and verify the moment of each debit
in [the figure test](../crates/engine/tests/picture_growth.rs).
No reference or tolerance changes.

## 260 — Let a later title open a band without losing the previous foot (#2626)

**Context.** A title set across the page can either request the next
sheet or open on this one. The second case closes the preceding
columns. The last occupied point of those columns, the top of the
new band and its first ordinary text position can all differ. In the
two-column example in [the controls](openers/cases.mjs), prose ends
at 36 px. The level's top margin is 27 px. On a 12 px grid the new
band starts at 72 px, leaving a 36 px gap between two distinct
frames. Charging the margin to the first band extends its selection
and float area into the gap. Charging it to the title makes the title
itself taller.

**Decision.** Keep the original text flow and each accepted cut in
the engine. Resolve the last occupied point across the current band
and align it to the page grid. Collapse pending space and top
margin at that cut. Advance the new head to a grid line and check
the measured heading, its trailing margin and the required body
lines against the remaining depth. Only a successful opening may
close the preceding band. A heading can still move away from an
already accepted cut when its keep rules are evaluated. Preserve
that empty band in this case. Keep the two physical bounds separate
through VDT publication. Give the first column the heading and use
the same body minimum and retry rule as at the page top. Resolve
subsequent elements from the new origin. Retain the grid anchor in
the page's writing coordinates, including for a single column.

**Consequences.** A direct consumer finds the later design on the
existing heading fragment, with an overlay and a column in the new
band. The reading order has one heading. Painting has one set of
labels. The old snapshot remains valid when an edit alters the
number of bands. Cut proposals, heading rollbacks, actual page
breaks, side columns and float reservations need separate regression
cases. An exact opening does not guarantee that the book as a whole
has converged.

## 261 — Retain heading semantics where the ink is placed (#2627, #2628)

A line can be the source title, generated text or another authored field.
The physical heading can also contain a picture that has no separate
paragraph. Deriving semantics from a list of words loses the picture.
Walking both ordinary and painted rows repeats the heading. The two
exported PDFs in the [baseline](results/heading-publication-before.json)
pass independent validation even with both annotations and the content
figure missing on the opening page.

Keep a single text owner for the authored heading. Use the already
resolved heading band and the ordinals of its placed elements to attach
navigation, alternatives and additional authored fields. Expose that
ownership inside the existing paint stream, in local coordinates, with
the same containing transformation as the ink. Apply the publication
link policy after substitution and resolve local targets against the
book. Press modes and decorative content retain their current rules.
Tag the link around its actual content. A non-decorative illustration
gets a distinct Figure with alternative text. Never claim an empty
heading annotation through an invisible duplicate title.

Fixed readers must expose the same actions and accessible pictures
even when all ink is in an aria-hidden layer. Reflow starts with the
source title, adds printed metadata and content illustrations once and
omits furniture. Exchange targets need an explicit decision about
editability, placement and loss for each item. Raster and page-only
representations keep their existing capabilities. Bindings do not
interpret heading templates.

Gate each change with the actual produced files, logical structure,
resolved destinations, geometric probes and accessibility validation.
Retain all prior bytes as independent digests. Cross-target tests use
the same face, artwork, epochs and source. No PDF, XML, ZIP or image
reader is required by the production engine for these comparisons.

## 262 — Protect a heading with conflicting Word source claims (#2629)

The [saved facsimile](openers/preview/facsimile.docx) is the unmodified
output of the direct preview for both spans of the publication control
at `da714a8e4`. Its digest is recorded in the previous publication runs.
The first bookmark says that *First light* and *Cape Verde* both start
at offset 42. A second bookmark in the same block places the generated
*Navigation* there too. A per-character test can retain coincidental
matches. Applying the surviving fragments can corrupt the book even
when no edit to the source heading was intended.

In a numbered heading of a page-anchored file, different projected
lines or consecutive boxes claiming overlapping source units cannot be
safely assigned to independent editorial fields. Inspect the original
projection before attempting the edit diff. Keep the affected heading
read-only and return explicit rejections for edits. Never derive new
source positions by looking for matching words elsewhere. Preserve
ordinary paragraphs, distinct source ranges across lines, and the
separate opener maps of the original writer. Keep existing structural
validation. Run the same archive mutations through the native and bare
Rust implementation and the existing public JS reader. The latter is a
compatibility boundary for files already in circulation.

This policy deliberately rejects a title-only change to the ambiguous
legacy group, even when that change happened to work in isolation.
Users should regenerate an affected file from its original Markdown
with corrected mappings and transfer the edits deliberately. A fresh
export needs an independent owner for each writable field and no
writable range for generated artwork. Do not repair a review by
rewriting its embedded source or deleting the recorded bookmarks.
## 263 — Give each editable heading field its own projection (#2628)

The eight [baseline interchange files](results/heading-exchange-before.json)
present three different contracts for Word and one for IDML. The same
words can belong to a page object, a source attribute, a generated
label or an independent story. A run's relative text coordinates
cannot identify which one owns the edit. The [baseline review](results/heading-review-exchange-before.json)
includes missing cases where no corresponding Word run exists.

* For facsimiles and IDML, walk the placed heading elements in VDT order.
  Keep separate text shapes or stories for each label and preserve
  page geometry, transforms, drawing order, image alternatives and rule
  strokes. Reuse existing image, font and shape writers. Distinguish a
  page-wide opener from a heading inside a column.
* Give a writable Word range only to a source-backed field. Derive
  UTF-16 offsets from that field's retained source mapping, including
  markup, layout divisions and unprinted characters. Keep generated or
  ambiguous content read-only. Retain the reader guard from decision
  262 for older archives. An invariant for the writer is that editing
  one label cannot replace text in another.
* Both flow modes must work without measuring or composing a page.
  Share the source resolver with composition. The manuscript carries
  the structured title and authored fields. The styled book can add
  generated labels, paragraph styles and content pictures. A style
  name alone conveys no right to edit a source field.
* Check the actual ZIP members, relationships, story owners and source
  projections. Change only returned text nodes and compare saved source
  against an independently specified result. Require original controls
  to retain their digests. Audit reference and new outputs separately
  if a consumer splits runs, represents a link differently, or emits a
  typed diagnostic instead of a source-less edit. Keep the unfiltered
  differences available for inspection.

Do not convert the opener to a bitmap. Preserve the existing internal
page destination in IDML. A text hyperlink to a page and a URL whose
value happens to begin with a hash behave differently in InDesign.
External application import remains an independent gate.
## 264 — Separate Word fields using the exported heading syntax (#2630)

Two disjoint bookmarks in a released 1.149.1 facsimile can be parts
of the same numbered heading or opener. Joining them for the diff
places an insertion at the start of the second field at the end of the
first. Treating a removed lead as an ordinary deleted paragraph in a
flow document can remove the closing quote, other attributes and the
end of the line.

Read the original heading line of the export snapshot at the mapped
offset, using the existing attribute grammar and its UTF-16 value
ranges. Keep boxes in a shared diff only when they belong to the same
field. Continue to handle overlaps before any such separation. Keep
the title, its marker, attribute delimiters, and unrelated properties
separate. Limit changes to the addressed field and never infer identity
from visible text or the current revision. Preserve normal conflict
translation. Avoid joining a Word paragraph across these boundaries.

Use the current JS typographic substitution policy for a straight
delimiter typed within its own quoted value. The word before the edit
can affect the opening or closing choice. Reject an unrepresentable
attribute edit as a unit, including a new physical line or braces in
the trailing attribute blob. The heading grammar cannot preserve nested
braces. Preserve other edits in the return and explain the rejection
in both reader APIs. Test new and existing writers independently.

## 265 — Keep the designed measure available to office readers (#2631)

The first corrected facsimile writer reproduces a fault of 1.149.1.
When the recipient substitutes a wider face, editable text can be
present in OOXML and absent from the printed page. The control in
LibreOffice 26.8.2.2 prints *First* for *First light* in both writers.
Embedding the actual approved EB Garamond face restores the full line.
Requiring embedding is incompatible with private faces and manuscripts
intended for environments that already have a copy of the typeface.

* Preserve the left indent, baseline, review projection, stacking,
  existing overhang allowance and paragraph breaks. For a horizontal
  label pinned to the left of its allocated slot, allow the ragged
  right side to occupy unused space up to the slot edge. Never borrow
  space occupied by another control on the same row. Apply the same
  rule in the compatibility writer. Keep alignment, vertical, RTL,
  justified and rotated layouts outside the change.
* The fallback pitch for a single design line follows the display
  list's 1.2 em convention. A measured embedded face takes precedence.
  The gap to the next overlapping shape still limits vertical growth.
* Keep review mapping independent of the visible width. Splitting a
  run to adjust character spacing must leave a field editable. Retain
  the narrow and joined controls. Test embedded and substituted faces
  with an independent renderer as well as package inspection. Treat
  arbitrary replacement metrics, Microsoft Word and Google Docs as
  separate compatibility questions.

## 266 — Project the same heading into a logical story (#2628)

A flowing publication must accept a manuscript without a measured
paragraph, VDT or font installation. The page proof may use the
positioned glyphs of decision 263. A flow writer cannot derive its
source map from those glyphs. Derive a common heading context from
the source, parsed chapters, styles and outline. Reuse its substitute
values, identity of the title, literal handling, field boundaries,
face resolution and anchor graph. Bind physical folios only in the
page pipeline.

* Keep the ordinary heading as a structured paragraph, including its
  destination and inline marks. A preceding or following label in
  the same template is generated text with an independent identity.
  Keep hidden source addressable and out of the outline. Never move
  the heading's target to an arbitrary picture.
* Use a source-only estimate of the design boxes to determine reading
  order. The plain manuscript retains authored fields, omits decoration
  and can display an image selected in Markdown. The styled book may
  print other labels, illustrations and rules. Represent a rule as a
  paragraph border. Keep style identifiers unique across different
  designs, including hostile or colliding user-provided names.
* Expand explicit escaped line breaks into separate paragraphs in the
  styled story. In a plain manuscript a break atom covers the original
  separator, including multiple empty lines. Map only actual source
  intervals. A composite design, generated prefix or mirrored field
  cannot change an unrelated span. Keep the existing guard for older
  files and preserve evidence for any deliberate departure from 1.x.
* Verify whole stories and emitted ZIPs in addition to round trips.
  Treat visual fidelity of a renderer that repaginates a document as
  a distinct question from reading order and safe source recovery.

## 267 — Resolve conflicting projections before merging Word revisions (#2632)

The same property of the same heading can appear in more than one
logical paragraph. Each is a view of one exported value. Paragraph
identity, text equality and the absence of a hunk overlap are all
insufficient to decide ownership. Two insertions at the same offset
can silently concatenate. Two changes to opposite ends of a value can
silently construct a third one.

Use the validated source chapter and exact UTF-16 interval of a typed
heading attribute. Restrict arbitration to edited copies. Unchanged
copies carry no proposal. Coalesce equal returned text once, retaining
the ordinary syntax and local-source checks. When distinct new readings
compete, emit one `heading-copies` conflict per distinct reading in
projection order. Keep the current source, even if a reading is invalid
or happens to match a local edit. Preserve edits to other fields and
body text. Comments retain their own bookmark mappings.

This decision covers repeated text values in logical Word stories.
Do not collapse different portions of a wrapped label, equally named
fields in other chapters, or equal strings in independent properties.
The separate overlapping facsimile guard of decision 262 remains in
effect. Reuse the 1.x map. Old importers still need the reader fix
when more than one copy is changed. Publishing every copy as a generated
label would take away the existing edit path.

## 268 — Separate Word visibility from source ownership (#2633)

An editor can keep a heading in its original bookmark while hiding
its text in the printed document. This happens in a styled title page,
a hidden structural heading or a neutral manuscript. Suppressing that
text in a three-way merge turns an untouched chapter into a deletion.
Conversely, an invisible run outside any mapped bookmark is insufficient
evidence of an addition to the adjacent source paragraph.

* Visible conversion excludes vanished runs. Inspection can describe
  their presence. A revision reads their characters and formatting at
  the active source address, preserving UTF-16 offsets, tracked text
  and annotations. This is separate from changing hidden paragraph
  properties in the source.
* A surviving bookmark containing a deliberately cleared value carries
  a deletion. When the bookmark of an explicitly hidden heading is
  missing, preserve its original text. The direct reader also reports
  missing bookmarks. A file without an export map needs its existing
  conversion or reconstruction path.
* Some editors start the next bookmark immediately before closing the
  previous one at the same text position. Accept this order only for
  distinct ids with the previous end as the next sibling element.
  Keep refusing duplicate identities, actual overlaps, incomplete
  bookmarks or truncated fields. This is a read-side compatibility
  rule. Writers still close a fragment before opening the next one.
* Check each writer against the complete revision operation and an
  independent office save. A byte-stable output with a correct XML
  projection can still be unsafe to reimport.

## 269 — Keep heading artwork separate from the InDesign body story (#2628)

An advanced heading has one semantic owner and several visible objects.
Treating every line as a body paragraph allows InDesign to move a
label into the previous column and loses the objects without text.
The [control packages](results/heading-exchange-flow.json) show the
effect for both a page opener and an in-column design.

* Use the already positioned elements in paint order. Each label
  becomes an editable story in its own frame. Keep the assigned
  rectangle, not just the ink width. A frame's physical position and
  an inset for the line's first glyph are different quantities.
  Preserve the heading level for a column overlay and the opener
  role for a page band. Do not send a design frame through the
  body threading or callout grouping pass.
* Share the native picture and vector writers. Keep an image's crop,
  bytes, real alternative and optional linked companion. Paint a
  text panel before the text. Place rules on the centre of their
  inking rectangle and preserve its shorter dimension as the weight.
  Title coordinates are already in physical page space.
* Keep the expanded destinations of the actual elements. Emit text
  sources for label links and page-item sources for linked art.
  Resolve local destinations to InDesign pages using the same index
  as body links. Retain the component's real external address. The
  original JS package omits the design links and writes the body's
  fragment as a URL. Require the precise original and native
  projections separately. A link to another leaf of this publication
  must stay in the document.
* The ordinary heading remains available on the VDT. It must not be
  emitted a second time. Check both package targets, import the
  resulting stories and retain the independent desktop application
  gate. An XML inspection cannot predict overset in a recipient's
  installation.

## 270 — Keep a title, its followers and the preceding cut together (#2493, #2626, #2637)

**Scope.** The 1.x [pass history](results/heading-passes.json)
shows that a title can retract after opening a new band. A box can
cross a column, keep that title with it and still close on a later
sheet. A cap, the trial height of a set of columns, belongs to its
opening block, continuation and visit. A page number alone cannot
identify it after a preceding band changes.

* Keep the visible foot of the previous band, the title origin and
  any remaining reservation distinct. Ask the contiguous flow solver
  whether the next heading group would rewind across the boundary.
  Probe the same admissible cuts as the body when the successor is
  a box. Charge only spacing that survived the rewind.
* Retain the natural depth of a band alongside a successful cut.
  When a prior cut shortens the preceding band, advance the earlier
  and current inset cursors one sheet at a time. Match a continuation
  by its place in the sequence. A failed trial must leave the accepted
  geometry intact. The same three retries and one attempt to reclaim
  spare lines apply to the delivered cut.
* Treat the minimum for the whole fragment separately from the
  minimum on each side inside a text child. Count a continuation
  from its first remaining line. Store row prefixes and indices of
  indivisible objects once. A cut probe needs neither a second copy
  of the text nor another VDT. Margin and grid padding can stop at
  the frame foot while real overflow remains visible to preflight.
* The first visible heading below a design sets the top for headings
  in adjacent columns. A balancing adjustment above it belongs only
  to that column. Pass the original position and any fractional space
  needed for lookahead at the edges of the run as optional native
  inputs. Keep the existing packed ABI and unchanged callers.
* Limit any additional heading spacing to whole grid lines and the
  configured budget. Prefer the earlier level, then source order.
  Check the earlier keep again when adding spacing could change its
  refund. Preserve the existing flow if the change moves content.

The checks compare visible column frames, actual rows, breaks, text,
ranges, diagnostics and the edited result. The host trace explains
the placement. An implementation can reach it without repeating all
the host's full-document passes. The recorded controls do not establish
general parity for wrapped floats, recursive frames or vertical grids.

## 271 — Distinguish authored boundaries from physical space (#2635, #2636)

**Context.** A space in the manuscript can serve two different
purposes. A typesetter must fit the measured space on the present
sheet. A reflowable book must preserve the author's intent at a new
font size. A physical column break cannot say whether the author
wrote a directive. The [shaped verse controls](results/heading-directives-before.json)
show both dropped stanza spacing and new forced breaks in the native
reader.

* Use one numeric interpretation, including localized digits,
  fractions and invalid input, for physical and reading flow. Charge
  physical gaps separately from the collapse of adjacent paragraph
  margins. Use the current flow's leading, including the leading in
  a nested box. Bound the charge at the foot of the current frame.
  Keep a first visible line at the top of an otherwise empty column.
  A box can also contain space as its only content.
* Record authored line counts and explicit page breaks at their
  next logical owner, with source block IDs. Query offsets from the
  current snapshot so that an earlier edit cannot invalidate cached
  absolute offsets. Keep this sparse. Continuations and callout titles
  must not duplicate the boundary of a paragraph.
* Preserve source order and the actual page anchors for navigation.
  Reflowable HTML and EPUB may move a child's presentation class to
  the enclosing callout when it starts the group. Apply the same
  bounded spacing tiers as the original EPUB writer. Generate
  break-before CSS from an explicit break. Never infer it from a
  printed folio or the location of a navigation marker.
* The physical measurements used for editing, fixed output and
  preflight stay in page coordinates. An inserted directive can
  change pagination even where the reflowable tier stays the same.
  A navigation marker can move even if the boundary stays unchanged.

The old EPUB writer drops a boundary on a list item even when the
VDT records it. Check this case independently. Compare the source,
the actual package and the visible text before treating any proposed
change of that behaviour as compatible.
## 272 — Keep source level, reading rank and navigation separate (#2639)

The [break controls](CONFORMANCE.md#a-physical-page-anchor-and-an-authored-break-2636)
expose a different outline even when every word agrees. A chapter
can begin with an author level five. It must still be possible to
address the same source, cite the same title, export the print size
and select the same contents depth. A reading system traversing the
chapter's XHTML needs a first heading at rank one.

* Keep the original level and style in the source and VDT. Do not
  renumber headings or replace the print style when writing a flow
  edition. Leave fixed pages, PDF and the exchange data unchanged.
* Start with rank zero in each reading chapter. Use the smaller of
  the author's level and the last emitted rank plus one. Repeated
  high levels can therefore climb, e.g. 5, 5, 5 becomes 1, 2, 3.
  Keep a sparse index of the changed ranks for that edition and a
  six-entry mask for the corresponding visual classes. Count headings
  after filtering the selected content. Link IDs remain independent
  of both the rank and the style name.
* Write the level declarations once and reuse them for `.pt-hl-N`.
  Restore the author level before applying the named style. Keep
  authored space and page-break rules more specific. Preserve
  tracking and ligatures and choose visible ink if the printed
  background is removed. Use only validated numbers, known property
  values and encoded names in CSS.
* Generate one list of destinations for the EPUB navigation and NCX.
  Read the original level and named style's `toc` flag for inclusion.
  Use at least three levels and honor a deeper configured contents
  list. A part can span several chapters. Use the original level to
  construct that tree across files. The body outline starts afresh
  in each chapter even if the previous heading is still a parent
  in the list. When every title is filtered out, provide a link to
  the beginning of the publication.

Across implementations compare the actual anchors, label text and
nesting. The two writers already use different stable
IDs. Against each writer's own earlier output, require unchanged
destination IDs. Keep differences in the underlying heading content,
link text, navigation, CSS and page anchors independently visible.

## 273 — Retain the column that accepted a float (#2615, #2626, #2640)

In [the picture comparison](CONFORMANCE.md#picture-ownership-beside-a-spanning-title-2626-2640),
a late declaration can occupy the foot of a column. Then a spanning
heading closes that group of columns. Once all the text is set we
publish the pictures and notes in paint order. The latest column
at that point may have opened a full band later.

* Identify the releasing body slice before appending the out-of-flow
  slices. Use the actual page and column that accepted the float. A
  citation and a later declaration can have different positions.
  A delayed picture on the next sheet need not have an anchor there.
  Resolve the band from the accepted run, never from a rejected cut.
* Store a single page fragment. Its `column` and the reverse list
  `Column::fragments` must agree. Keep the existing paint order, the
  source block and the caption's relative geometry. Preserve logical
  reading order separately. Keep the extra work sparse on pages with
  no interaction between a spanning block and a float.
* Distinguish the page origin, the top consumed by a head reservation
  in one column, and the common origin after the title. A column head
  above a spanning title has already spent that height. A foot still
  limits text that can reach it. Check the first band and the new
  frames separately, even in an empty receiving column.
* A proposed cut can move the anchor and remove the very slot that
  justified the cut. Retain the previous feasible arrangement when
  those trials fail. Never hide a convergence warning or change the
  accepted position by editing a serialized projection.

Compare the same controls with and without balancing, before and after
an edit and in fresh sessions. Include the older protected picture
window tests, two-column groups, late inline resources, explicit
paragraph placement and the original unknown-position control.

## 274 — Give a cited paragraph picture one insertion site (#2641)

Accepted for the native preview. The [first-citation controls](CONFORMANCE.md#the-first-reference-to-a-paragraph-picture-2640-2641)
distinguish the three locations a picture may have. Its reference
belongs to the citing run. Its caption may come from the catalog or
a separate authored field. The picture itself can follow the text
the reader perceives as a unit. In 1.x the last of these appears as
an extra resource block with an empty source range. Replacing the
source chapter with those blocks would change the identifiers used
by edits, contributors, comic fences, boundary indexes and returns
from word processors.

* Keep the parsed chapter and the original source ranges. Plan the
  affected insertions once in the outline, in first-mention order.
  Link an inserted object to the final block in its group. Reuse
  the existing per-block location list and select the destination
  by resource key. An editor can still reach a later declaration
  through the source chapter.
* Match exact keys before aliases. Read placement through the same
  resource and type defaults used for measurement. Early explicit
  placements stay authored. After a qualifying body citation, later
  directives for that placement do not generate additional ink.
  Ordinary floats keep the release and ownership rules of decision
  273. A placement at `here` still needs its authored directive.
* Step outside enclosing boxes and column or paragraph groups. Follow
  heading chains into their opening text, keep list items together,
  and follow a display into its continuation. References in footnote
  definitions cannot place a figure. Attach the note-only warning to
  the first reference, independently of the visible note number.
* Give pagination and the uncomposed Word writer the same insertion
  order. Preserve the resource destination, the order of two objects
  sharing one anchor and the source of each authored caption. Resolve
  the zero-width placement from the current revision in UTF-8 and
  UTF-16. A prefix edit must never leave the old absolute offset in
  a retained fragment.

Require the published 1.x input and layout hashes to stay fixed.
Check source ownership, preflight, reference locations, fresh and
retained output, output from a re-opened project, and the cost of
branches with and without paragraph resources. A match on locations
alone is insufficient evidence for the layout of a formula or a
multicolumn box.

## 275 — Keep exchange order in a sparse chapter index (#2641, #2642)

A paragraph, two inserted pictures and a generated list can share
one authored block. In an editable manuscript they must keep the
source addresses that existed before layout. A consumer of the
1.x expanded block stream expects distinct indices. The paragraph
after a footnote definition illustrates the inverse problem. Its
authored index counts the definition, while the body stream has
already removed that definition. Adding two for each synthetic
wrapper cannot represent both changes.

Compute ordinals from the same ordered walk used by measurement
and logical Word export. Store a new base only when the ordinal
stops following the source index by the previous difference. For
example, after omitting a declaration, a new base can restore the
original numbering. No signed offset or entry per later paragraph
is needed. Resolve a source block from the nearest preceding base.
Give inserted objects, generated bibliography entries, the inner
content of wrappers and note calls their own lookups. Preserve
first-reference order for objects sharing a block. Count both
boundaries of a main-flow column wrapper independently of its
internal breaks.

Keep this index with each immutable chapter. Reuse it for edits
that preserve the authored structure, references and wrapping.
A plain chapter has no extra allocation. Rebuilding the index on
a structural change must leave earlier snapshots usable. Keep
the compatibility calculation independent of CSL availability,
with the list provider compiled only when citation support is
enabled. Native hit testing, reading order, edits and references
continue to use `BlockId` and the placed fragment.

Test the actual content indices of the 1.x VDT on both original
hosts. Include the following text in each comparison so an
accidental double increment cannot hide behind a correct picture
number. Recheck the Word map, lists and notes with and without
features. A match on indices says nothing about the height of a
column group or about a different expansion, such as a score.
Those require separate evidence.

## 276 — Keep each Word figure field with its author (#2643)

The source of the picture, where it is printed and who supplied
its caption are three separate facts. The exchange map can already
express a chapter and a UTF-16 range, a resource and a field, or
generated text. Retain the version 1 representation. Changing a
catalog caption affects other editions of the same book.

* In a logical manuscript preserve each explicit figure's own
  caption, note and alternative. A plain resource directive reads
  the catalog. For insertion after the first mention of a paragraph
  resource, keep the words of the declaration that supplies the
  inserted picture. The insertion itself has no editable letters.
* The facsimile writes what is on the page. A chapter can use
  the first figure's words for multiple occurrences. Carry that
  owner's verified source range through every occurrence. Keep
  a generated label outside the mapped range. An explicit empty
  word clears a field. An omitted word inherits one.
* Check the chapter address against the export snapshot. Preserve
  inline markup, offsets on either side of astral characters,
  attributes and the brackets of a word line. When the displayed
  value has no reliable address, protect it. A search for the first
  matching string could choose another word or a different figure.
* The older facsimile can say `resource` even if its visible text
  actually came from Markdown. Check the figure declarations in
  the exported chapters before applying resource offsets for that
  caption or note. With an ambiguous owner, leave both sources
  intact, reject the proposed change as `ambiguous-figure-map`
  and allow unrelated edits to proceed. The original resource
  target lacks a chapter. Matching values and in-range offsets
  still cannot disambiguate it. A new export is the recovery path.
  Preserve genuine catalog fields on other resources and separately
  proven values of the same resource. An optional `figureChapter`
  on a facsimile fragment can identify the chapter displaying a
  catalog value in a book with several chapters. Check it against
  that chapter's declarations. Keep it outside `target` so that
  the same catalog field still has a single identity.
* Group proposals for the same source field and span before merging.
  Apply the same reading once. For competing readings, report
  `figure-copies` and leave the disputed interval intact. Equal
  displayed text in two different authored ranges remains
  independently editable. Preserve the existing checks for edits
  since export.

Exercise both writers and readers on old and fresh packages with
real embedded media. Read the Word text, picture alternative,
bold runs, bookmark ranges and targets independently of the
importer. Compare both the current manuscript and the entire set
of catalog words after every return. Retain the original harmful
outcomes as evidence. Run the existing chapter, heading and
resource controls too.

## 277 — Validate the enclosing figure before merging a Word change (#2645)

The original 1.x readers and the native reader after #2643 can
apply a syntactically destructive edit even with a correct source
address. A local property rename can also leave every visible
letter untouched while changing its meaning.

* Identify the owning figure through the existing chapter parser.
  Retain its resource id, the word kind, its boundaries and the
  kind of delimiter. Resolve the original **and** the current
  field when the current chapter has changed. A prefix edit is
  compatible. A different resource, property or delimiter is a
  `changed-since-export` conflict.
* Use the same quotation convention as a Word heading when typing
  a straight quote inside a value with that delimiter. Disallow
  physical newlines, a broken attribute or an unbalanced word
  line. Allow a balanced pair of brackets inside the line.
  Check the complete value, including any markup next to the edit.
* Protect the affected field with `figure-syntax` when a proposed
  value would end it early or consume neighboring source.
  Continue merging independent fields and paragraphs. Use the same
  rules for body flow and page facsimiles. Catalog strings do not
  have Markdown figure delimiters.
* Reopen the returned manuscript and inspect the parsed fields.
  Include both a valid local revision and a stale target with
  unchanged letters. Preserve complete package hashes as inputs
  to both readers.

## 278 — Preserve the structure of a Word callout (#2644, #2646, #2647)

Use the existing manuscript projection to find the balanced callout
and its extent. Enter the same control and single-cell table as a
flowing 1.x export. Keep the alias attributes, nested controls,
numbering and resources in document order. Use the actual available
width at the current depth, honor print and plain designs separately
and permit a long row to split. Do not treat a literal listing as
a container. Leave the existing recovery path in place for genuinely
unsupported material.

A source title or tab label belongs to its property. Locate its
UTF-16 interval through the surrounding grammar, including after a
local edit. Check the container, key, type and quote on both sides.
Use the same delimiter validation and quote conversion as [ADR
277](#277--validate-the-enclosing-figure-before-merging-a-word-change-2645).
An empty value can preserve the property. A body paragraph cannot
be consumed by it. Mark an invalid proposal `callout-syntax` and
a stale target `changed-since-export`. Preserve other changes. On
old or malformed maps a property without a verified owner has no
safe destination. Avoid guessing an offset from the displayed words.

On a page, retain the position of each actually printed title and
label independently of its source range. A generated style title,
continuation mark or number is furniture. Use authored intervals
for editing and preserve generated runs as such. Keep the flowing
writer independent of pagination. Test OOXML controls, measured ink,
source geometry and edits separately. A title printed without a
bookmark cannot be recovered automatically from the old package.

## 279 — Treat code listings as literal text on return (#2648)

A monospace face is evidence of inline code only in markup-bearing
prose. An explicit listing role already identifies a different
grammar, on a page or in a flowing file. A style change inside it
cannot create inline markup. Preserve punctuation and real line
breaks in the edited source. Leave ordinary inline code detection
and style recovery on other fragments intact. Reapply the same
return to the updated chapter to catch a spurious second edit.

Inspect the unchanged raw manuscript, fields, disposition and
generated runs. Re-exporting the result and comparing appearance
alone can hide newly inserted delimiters.

## 280 — Write Word sections from the source story (#2649)

A section's properties are written at its end. The decision to
start it belongs to its first piece. Track its start, leading
block, running chapter, width and trailing table while emitting
the story. Resolve a heading using the same full-width and design
selection as the page composer. For editable Word, an advanced
design requests the page band even when the ordinary title is set
in a column. Preserve the chapter start on the first piece. An
explicit start on a later heading takes precedence over a simple
width change. Map the supported odd parity to `oddPage`. Follow
the 1.x writer for verso and unqualified starts with `nextPage`.
Leave the neutral manuscript in one section per chapter.

A control inside a cell cannot introduce a section. Keep page
and column breaks as pending story items until a following piece
or chapter end proves whether they are redundant. Avoid a second
page break at a section start. Before a new page or at the end of
the chapter, balance trailing columns only when requested. A
trailing unsplittable table needs no empty balancing section.

Keep running text and first-sheet suppression separate. The first
physical page of the book is unique. Later openers may change
the header without repeating that suppression. Carry a nondecimal
folio format into each section and keep an explicit chapter start
on its first section. A continuous width change cannot restart
chapter footnotes.

Compare actual section boundaries, text, column counts,
running parts, folio format and note settings independent of the
Word producer and reader. Include the separate neutral and
facsimile controls, and replay edits against the original text.
A page writer owns its own fixed pagination. A missing designed
title inside a positioned box needs a separate layout check.

## 281 — Separate a painted statement from a Word correction (#2650)

A run-in number and its parenthetical note are generated from
settings and a declaration. A proof mark can share the last
source position with the paragraph, even the second UTF-16
unit of a scalar. These are useful proximity hints for a
compositor. They confer no right to change the adjacent text.

Preserve the visible text and the logical navigation anchors.
Carry the lengths of generated edges through placement and omit
their addresses and atoms from the editable projection. Use the
existing generated marker in the exchange. A detached label
needs no paragraph source. Protect both outside edges, including
an insertion before a counter or after a proof mark. An insertion
against the authored text can still belong to that text.

Read old maps against the exported snapshot before applying the
diff against the current chapter. In a callout, a repeated first
address can retain its final occurrence only when the leading
body unit agrees with the source. Keep the corresponding first
occurrence at the trailing edge. A synthetic tab at that edge
owns no character. Check this pattern before validating its
legacy atom, then validate all surviving ranges and complete
Unicode scalars as usual. Preserve real atoms. Keep ambiguous
addresses protected and never search for an alternative string
elsewhere in the chapter.

Report protected changes independently of a successful
correction. Keep literal lookalikes, lists, emphasis, wrapping
and concurrent edits in the regression suite. Freeze the old
archives independently from the post-change writer trials.

## 282 — Place callout text once and retain its origin (#2647)

Use the shaped lines in the native frame for drawing, hit testing,
selection and exchange. Keep child paragraphs as distinct page
fragments. Use the existing fragment line indices for ordinary
runs, followed by title lines and a label, if present. Expose a
borrowed lookup to walk that address space without concatenating
or serializing the lines. A new role on a line identifies which
field to ask for. The role alone can never grant write access.

Record the attribute's UTF-16 interval relative to the opener
through the parser. Translate it through the current snapshot,
including on an unchanged page reused after an earlier edit.
A numbered heading may identify the declaration of its note
without providing a one-to-one mapping for the number or the
resulting line. A continued heading or a style-supplied title
has no editable origin. Apply the same length-preserving letter
transform as the paragraph shaper. Keep a label independently
addressable in Rust, even when the exchange only paints it.

Keep the occupied rectangle distinct from the filled box. The
first piece reserves the positive protrusion of its label exactly
once, even at the bottom of a split box. Keep the actual backing
rectangle, tab, baseline, text advance and rule in the VDT. Include
overhanging ink in culling. Placement, paint and fixed publication
must share those bounds. Retain the existing separate text fields
of editable Word. Only an unambiguous original title gets a
facsimile bookmark. A projected case change is reversible only
where each displayed unit still maps to the same source unit.

The added frame members are part of the pre-1.0 Rust API. Match
the struct with `..` when inspecting it. Preserve the existing
serialized layout contracts and the old body line indices.

## 283 — Review a case transform against its source (#2651)

Use the original typed attribute and the complete printed title to
identify a reversible rendering. Accept offset translation through
the same length-preserving uppercase operation that paints the
field. Check every mapped unit in order. A line break added for
Word layout has no address. A repeated title, style default, label
in a fixed box, number or ordinary paragraph does not gain a
source mapping by comparing similar-looking strings.

Keep grouping adjacent differences in a word into one correction.
For a transformed title, restrict that correction to its first
and last changed characters, respecting scalar boundaries. This
retains source spelling on both sides. A full replacement such as
COAST to BAY still writes the complete replacement including the A
between its changed ends. A single substitution of x for ß in
STRAßE touches only one letter of Straße. Do not infer the case
of a newly typed letter or apply a default lowercase transform.

Preserve the existing typed field, syntax and concurrent edit
checks. Treat an unverified projection conservatively. Do not use
the current live Markdown as evidence of what was exported.

## 284 — Order a callout's reading fields before its children (#2652)

Resolve the order once from the first placed frame. Its title
precedes its label, then the nested blocks. Their vertical positions
and the order of the paint commands can differ. The first tab may
be physically higher than its title. A continuation can paint the
heading again without adding it to the logical outline or granting
it another source address.

Reserve the paragraph that owns a PDF heading's marked content
when constructing the logical group. Add its children afterwards.
A late marked-content id on a Div with existing children makes a
reader encounter the label after the body. The file may still pass
a validator. Check the reachable structure in child order and map
each marked-content reference back to one page and one id. Measure
physical glyph origins and rendered pages separately.

Use the resolved spelling of both fields in a reflowable reader.
Retain real list items. Preserve painted wraps and hyphens in the
artwork. Keep discretionary breaks out of a selectable word. For
IDML, check the declared stories in the design map. An independent
text frame can preserve its physical location and still be out of
order. Keep story boundaries visible in the report.

An absent character in the supplied font is an independent failure.
Report font diagnostics and validation failures as such. A Unicode
value recovered through an extraction map does not prove that the
font contains the corresponding glyph.

## 285 — Detach an owed run-in at the first child boundary (#2653)

Resolve attachment during numbering. A paragraph or quote may host
a run-in. For any other first child, including the closing delimiter
of an empty group, put the same lead on a generated body paragraph
inside the frame. It owns the counter, optional note and suffix.
Its position in the expanded stream precedes the child. Explicit
title placement retains the separate title style.

Keep the child as the source anchor. Every line of the detached
paragraph has an empty interval at that boundary, even when the
heading wraps. The first list marker, its task state and the
first editable character belong to the following item. A consumer
can query the paragraph and export it in reading order. An import
can identify a change to it and refuse that edit. Never manufacture
a character range by extending the empty interval into the child.

Keep paragraph generation in the shared plan. Numbering, text
style, frame geometry, navigation and publication must agree on
the same position. Verify a switch in either direction during an
edit and check the whole retained result against a fresh run.

## 286 — Resolve emphasis against the paragraph face before shaping (#2654)

Retain the semantic emphasis bit in the source span. Resolve a
paragraph's emphasis mode once. By default emphasis switches the
slant with respect to the base face. A publication in Arabic script
uses bold by default. An explicit bold, color or overline choice
keeps the base slant. Bold selects the strong weight and ink.
Strong ink also wins when the text carries both marks.

Use the same resolution for the face stack used by line breaking
and for the requested weight and slant on a positioned run. Retain
the selected font id separately, since a registered family may lack
a requested variant. Audit the selected font against the registry.
Keep independent settings for captions, cells and contents. Preserve
the source semantics for reflowable output and for review.

Record emphasis rules on the line. Resolve their extents after
visual ordering and positioning, including the actual ink of
vocalized text, gaps between emphasized words and line breaks.
Keep them out of source, caret and selection maps. Deliver them
through the same backend-independent commands as other marks.
Do not require a canvas or an external rasterizer for measurement.

## 287 — Keep exact dimensions through unit reflections (#2656)

Treat a signed permutation of page axes as a change of origin
and possibly an exchange of width and height. For a rectangle
with non-negative dimensions, choose the leading edges using
the transformed corners and copy the dimensions directly.
Preserve the translation shortcut and the existing four-corner
path for scales, shears and general rotations. Do not quantize
coordinates, widen equality tolerances or infer an angle from
approximate coefficients.

## 288 — Give generated statement edges insertion points (#2657)

A generated closing mark and the gap before it attach to the
exclusive end of the authored block. The preceding character
may be part of a surrogate pair, a grapheme, an escape or a
longer Markdown construct. Repeating its last code unit as an
anchor gives the extra ink a piece of authored source. Keep
the source map monotone, including a possible run of equal end
offsets. Retain the independent lead and tail counts. A paragraph
made only of generated material covers a single insertion point.

Clamp the selected plain interval to the authored part of a
statement. Its ink excludes the generated edges even if the
selection covers the whole paragraph. Keep Word permissions
separate. Generated units continue to have −1 in its text map.
Pin the old and corrected host controls independently.

## 289 — Set proof marks with ordinary line breaking (#2655)

Resolve a close in the numbering pass against the last child
of that box. Attach a breakable space and a mark to eligible
nonempty prose, lists and quotes. For an empty box whose lead is
still owed, finish the generated lead paragraph. A display can
take a square as an unnumbered tag if it has no tag. Other
children require a generated paragraph anchored to the closing
delimiter. Reserve a place in the exchange sequence even when
the new row carries no editable text.

Measure the mark with its actual face or inline mathematical
outline before breaking the paragraph. On an eligible final
line, give remaining measure to the gap before the single
closing segment. Keep the segment's own width, bidi order,
natural breaks, and the paragraph's existing source boundary.
A mark alone may need an initial gap of zero source length.
The result must be shared by paint, hit testing, queries and
fixed-page writers. Keep semantic objects and the evidence
for repeated edits independent of the stretched gap.

## 290 — Interpret TeX proof symbols once (#2658)

TeX square commands are identifiers with the geometric shape
as their value. An authored Unicode symbol can have a different
MathML role. Distinguish the two when reading commands. Use
the same command lookup for a formula inside a side label.
Keep the original TeX in the annotation and the visible Unicode
label in the parsed formula. Unrelated tag text continues to
use the ordinary text path.

Use the bundled mathematical outlines and the existing label
positioning. Keep total height stable when deriving depth for a
tagged equation. Translate a shape in Nemeth with its shape
indicator, observing adjacency to signs, fences and other
shapes. Keep side labels out of the expression being transcribed,
as in the original host. Geometry, MathML and Braille require
separate assertions.

## 291 — Resolve object spacing in its enclosing text style (#2659)

Pass the innermost box style to the existing resource measurement
path. Use its typography for cells and legends, and its leading as
the optional minimum gap. Apply the same two layout switches as
a fixed frame. An explicit paragraph margin remains valid even when
the extra resource gap is disabled. A box can occur inside a live
frame. The nearer box supplies the local type and margins.

Let the existing box placement collapse neighbouring margins,
suppress the first and last outside gaps and add authored blank
space. Reserve explicit resource bounds separately from the line
grid used for subsequent running text. Normal figures, plates
and full-flow margin handling must stay stable. Exercise both
manual and generated children on open and after editing.

Keep the placement and content warning streams separate in the
evidence. The combined code comparison in #2660 must verify both
and retain the original locations and payloads.

## 292 — Report the last indivisible callout fragment once (#2660)

A line cut has to satisfy the child and frame minima on both
sides. On an occupied column a box with no cut moves on. The
same applies to the bounded retries of a short column. When an
empty column still offers no legal cut, keep the remaining frame
intact, record its excess over the available room and resume
with the next block. This matches the placement rule of
`pipeline/build/pass/callouts/calloutInline.ts`. An oversized
first child can therefore keep later text in the overflow area.
Retain all rows and warn explicitly, even in this case.

Use the same 0.01 px fit tolerance as `Frame::cut`. Measure the
excess at placement, before the baseline grid rounds the cursor,
and retain it only for the chosen pass. Map the source to the
entire callout, including its closing fence. Keep the extra
column and distance data in a sparse index alongside the current
findings. The existing diagnostic API and its inexpensive count
stay available. An indexed query exposes the typed geometry.
One excess gets one code, `calloutOverflow`. Preserve the existing
`frame-overflow` code for unrelated objects and composed frames.

Keep the separately requested content inventory. It includes
GFM conversions and empty captions, and the media inventory
already includes the latter. Never add duplicate messages to
the composition diagnostic index. Expose both channels to
session clients with capability discovery and revision checks.

## 293 — Address a cut inside an inset without copying its rows (#2662)

Keep the cumulative height and line minima of each frame in
its own coordinates. At a direct boundary its parent counts a
nested frame as one atomic child. A cut inside that child
instead uses the child's minima, as in `splitCalloutFragment`.
Offer it only if the child allows a split or its remaining
height exceeds a full column by more than 0.01 px. Check this
again on continuation. Reserve the closing and opening material
of every frame crossed. A column's remaining room and its full
height have different roles here.

Use consecutive positions for the visible slices passed through
pagination. Map positions to local rows and offsets in a child
using a sparse list of nested spans. Keep the original prefix
search for flat boxes. Do not duplicate paragraph lines or
construct a vector of every possible cut in each trial of the
column balancer. Compute positions and charged height from the
same range when building fragments, footnote anchors and
nested descendants. The full measured tree remains immutable.
This is internal layout state. Keep source positions, public
fragment links and interchange formats independent of its row
numbering. A truly unsplittable tail keeps the outer diagnostic
and source from decision 292.

## 294 — Separate direct emphasis from the visible face in Word returns (#2663, #2661)

The facsimile records a Markdown italic even when the physical
face is upright. For example `*Inside.*` in an italic box
switches to roman. Color and overline can also represent
authored emphasis. A reader comparing only `formats.flags`
with the presence of `w:i` can delete the stars from an untouched
document. Protect older Word packages and preserve independent
text edits. The embedded source has the Markdown but a legacy
facsimile does not record enough style information to infer the
original slant in every case.

Keep the version 1 map extensible. For new fixed text log what
the writer emits as direct emphasis. Include an optional
`sourceItalic` on affected format ranges. True identifies a
source italic. False identifies a slant supplied only by the
face. A true value together with a direct `i` records evidence
that the file originally had that explicit property. When
only the source had italic, or only the face supplied it,
preserve the existing markup across a return. Keep character
style flattening distinct from user emphasis. Retain the
existing engine id. A reader ignoring the extension must still
see a direct flag consistent with the XML.

For a legacy fixed range the absence of `w:i` alone is
ambiguous. Preserve its authored italic unless there is
positive evidence of removal, such as an explicit off value.
An old deletion of the tag alone can thus require a manual
correction. Keep a rebuilt map's independent comparison of
original and returned looks. Respect changes to ordinary
bold and italic on mapped text while keeping generated edges,
links, listings, field punctuation and equations protected.
Preserve existing semantic Word behavior. Use a separate test
for an office reader that flattens an inherited face into a
direct link property on save.

## 295 — Derive Word proof positions from the actual line (#2661)

A large space and a closing sign may share a Word run. That
run loses the wide gap in an independent reader. Use the same
geometry rule as `word/formatted/tabs.ts`. An eligible
flush-left line can use a tab with a stop relative to its
box. The last run needs a right stop. Other runs can use a
left stop. Avoid conflicting stops, including the paragraph
indent. Leave narrow justified lines to the paragraph's
alignment and terminal break when appropriate. Keep the
fallback for directions and alignments where a tab would
change position. Record the actual control in the map.
Reserving a tab or break never grants source ownership.
An authored `x` before the same generated sign stays editable.

Select physical emphasis from the composed run. Keep author
marks separate from the character style used for a font
variant. Check actual files with and without a save. Measure
individual printed origins, the style of the letters and
the mapping back to Markdown separately. Keep the independent
office reader outside the engine and its dependency tree.

## 296 — Preserve empty advances before a detached proof sign (#2664)

Both fixed Word writers drop a leading run with width but no
characters. This can move a closing sign to the opposite side
of its line. For example, the figure of 342.27 pt in `code`
is a real advance. The x starts at 387.02 pt in both layouts.
An independent reader puts it at 44.85 pt in both packages.

When the entire visible content of a horizontal, left-to-right
line is a generated closing sign at the measured end, align
that paragraph to its right edge. Use the actual measure and
the text box's right inset. Keep a following or preceding
authored paragraph independent. An inline equation's separate
drawing retains its measured position. Leave other lines and
the page model unchanged. In particular, avoid creating a tab
or an editable character to represent an empty advance.
Preserve the complete source map byte for byte.

Measure alignment separately from selection and substitution.
The visible glyph can have a different advance in an office
reader without the requested fonts. Compare the printed right
edge against a sign set with the same substitute face. Keep
the earlier DOCX controls and check every expanded part of
each new package. A publisher that requires the measured font
must supply a licensed face or use the placed page output.

## 297 — Preserve the free side of a Word callout title (#2665, #2666)

A composed line and its allotted title area have different
widths. LibreOffice substitutes available fonts when the
document lacks the requested face. A Word text box that hugs
the measured word can clip a longer substitute even with a
wide area available. Retain the logical start of a ragged
title. Allow the other edge to use empty room within the
title's own slot. Limit that room by the next overlapping
object. A right-to-left title keeps its physical right edge.
A vertical title grows downwards on the sheet. Do not expand
an inset label inside a colored tab, an arbitrary turn, a
justified line, or a box beyond its own allocation.

The native writer already uses the full callout measure.
Pass the title's actual `Start` alignment through the Word
adapter. In a bidi paragraph, Word interprets the left
indent as the start indent. The body and its independent
first-line displacement are measured separately in #2666.

A justified line that already fills its measure cannot get
the same extension. In a print experiment, adding 8 pt of
width restored the words but moved the following sign by 8 pt.
An extra line of height put text below the callout. Retain
the placed dimensions. Warn when a generated prefix shares
a hyphenated first line with authored text and its font cannot
be fitted. Carry source and page where available. Recommend
the actual font files and an independent print check. Keep
the caller's font licensing and embedding decisions intact.

## 298 — Make the inline measure authoritative for a bidi paragraph (#2666)

Place the horizontal text box around the physical union of
the measures assigned to its lines. The enclosing frame can
extend beyond a line by a first-line indent, list gutter or
hanging indent. Keep the two-point allowance for an italic
or substituted face. Encode start and end logically in
Word. In a right-to-left paragraph, the difference between
the **right** edges of the second and first lines supplies
the first-line indent. The first line of a continuation
uses its own measure. A physical left-aligned line in an
RTL paragraph pins the logical end. Equal slack can be
removed from both indents of a centred paragraph without
moving its axis.

Preserve a list marker's physical right edge when changing
its width to the Word marker allowance. Carry the direction
of a right-to-left marker on its text, as in the original
writer. Leave the following item's paragraph independent.
Keep the document coordinates, VDT, run order and bookmark
targets. Test printed positions independently of recovery
from the XML. Substituted fonts can still cause overflow
even in an accurately positioned box.

## 299 — Separate a generated closing break from a source join (#2667)

A fixed writer can append a generated line break so the
last visible line remains justified when a paragraph
continues in another box. A reader can lose this final
break on save. Concatenating the returned fragments
immediately then suggests that a user deleted the space
between the words. Both readers applied that edit in the
independent save experiment.

Recover a virtual line separator between consecutive,
present parts of one fixed Markdown block when the old
part ends in an unowned newline and the returned part
has lost it. Use the original map and each part's own
boundaries. Exclude authored breaks, fields without a
matching target, missing parts, whole deleted fragments
and ordinary joins within a box. Keep maps and XML intact.
Include the virtual separator in the **returned** offsets
used for later changes, formatting runs and comments.
The same rule applies to old files. Removing a generated
closing break alone in a separate text box cannot express
an intent to concatenate the last and first words. Make
such joins in the source or edit the words together.

## 300 — Use the visual sequence for a proof ending (#2655, #2666)

A paragraph direction describes the surrounding layout. A
right-to-left page can contain a Latin line whose runs are
already in reading order. An isolated Arabic sign can also
occupy a line with no reordered runs. Conversely, a left-to-right
paragraph can contain a run sequence that reverses. A test of
the paragraph flag or of a single embedding level misses these
cases.

Use the final line's actual run order, before reflecting the
page, when deciding whether to stretch a generated separator.
Keep a trailing mark on the ordinary line-breaking path. Widen
the separator only if the visual sequence still matches the
logical one and there is room. For an isolated sign reserve the
equivalent initial space. Create no new source position. Keep
the existing order on mixed lines and let every output use
the resulting native layout. Compare logical and physical
coordinates separately. A difference in flow coordinates may
have a different sign after mirroring.

## 301 — Signal a Word reflow risk before delivering a fixed document (#2668)

A positioned Word paragraph has an explicit height, a line
pitch and breaks from composition. A reader substituting
a wider face can insert more breaks and conceal the bottom
of the paragraph. Saving such a file still preserves all its
text. Expanding the shape can place ink outside the column
or across the bottom of a page. Forcing a different scale or
shrinking the text changes typography. We cannot predict the
metrics of an arbitrary reader's substitute.

Report `unfitted-body-lines` once per fixed document when
a horizontal multiline body, list or quote has a line with
words separated by a space and unavailable face advances.
Prefer the existing, more specific `unfitted-line-prefix`
for a generated lead on a hyphenated first line. Preserve
each XML part, the intended measure and all review data.
Include the first affected page and source in native diagnostics
and use the existing warning callback in the JS writer.
This is a risk report. It neither asserts clipping on every
system nor rules it out in other types of content.

Keep embedding under caller control. Supply the actual faces
where embedding is permitted, then check the target print.
Fixed-layout PDF is also available for reviewing placement.
A proof of the text alone cannot replace that check.

## 302 — Measure a column group at its own width (#2622)

A body `:::columns` fence changes the measure **before**
shaping, line breaking and pagination. The reference wraps
a top-level group in a frameless callout and leaves groups
inside boxes in their enclosing style. The native exchange
index already reserves the two synthetic boundaries. The
old native measurement path discards both fences, so even
perfectly matched indices can point at the wrong geometry.

Represent the group as a measured flow item in the existing
inset and band machinery. Keep the parsed chapter unchanged.
Keep the original children, styles, block IDs, line sources
and note references. The visible container for a top-level
group has no ink of its own except optional gutter rules.
Within an authored box the enclosing box owns the group.
Respect `layout.flowColumns=false` outside the box and keep
the historical nested layout. Fixed template frames continue
through their separate constraint solver.

For flowing text, use a galley of measured children with
legal line and block cuts. The following column drops the
leading margin. Respect the heading keep and paragraph
minimums while finding the lowest height that accepts the
whole range. On a continued page take the largest legal
prefix for the room offered and balance that fragment.
For explicit child starts, preserve the declared streams
in their original slots even when one runs out ahead of
the others. Store continuation positions for the affected
group. A single consumed-line count cannot by itself locate
each parallel stream. Keep the common paragraph path free
of per-line allocations for unused streams.

Build the VDT once from the chosen cuts. Use its positioned
children for editing, notes, painting and publication. Keep
the forward source order and the physical reading positions
separately available. Preserve warnings on the original
source and compare retained edits with fresh composition,
including an edit that shifts explicit child starts.

## 303 — Separate page capacity from local column compatibility (#2669)

`layout.flowColumns` controls wrapping `:::columns` in the
body and permits cuts within local groups in a box. The
historical false pin leaves those body fences inert. The
ordinary page's text capacity is independent. Use the actual
text frames for pagination, reservations and incremental
restarts. Keep `PageStyle::flow` as the resolved compatibility
setting for local passages and the expanded content index.
Correct its public description. The role and geometry of
a side frame are separate layout inputs (#2670).

## 304 — Keep citation order separate from the page that accepts a note (#2671)

A note belongs to its first visible citation. Several
paragraphs of a box may reserve notes together. A vertical
spread can deliver the notes on a later page. Use the
original citing block for the note's exchange ordinal,
including when a later paragraph pays the cost. The note's
own text, source, reserved area and physical page stay at
the delivered position.

Keep the per-note origin across pass retries and deferred
placement. Use the reservation's ordinal only when no
mapped caller exists. The native exchange already keeps
the first citation. Check original hosts against an
independent transformation that changes **only** the
affected indices. Keep the prior recordings. Do not equate
an entry in the page's floats with an ordinary body block.

## 305 — Resolve spread notes before measuring calls (#2672)

Resolve note placement and numbering on the edition, before
the first page. Keep the written settings intact in the
document. A horizontal book requesting spread notes uses
column placement with default per-page numbering. Report
the original value and fallback once as a configuration
notice. Explicit valid numbering wins. In vertical writing
keep the facing-page reservation and its spread numbering.
The interoperable vertical direction is `vertical-rl`.
Keep the native `vertical-lr` extension on the same vertical
path and test it separately.

Use the resolved setting for reservations, later passes and
publication. A misplaced reservation changes the remaining
column height. A wrong numbering scope can also change the
width of the call and its definition. Retain the source of
the definition independently of the caller (#2671).

A call has its own formatted number. In vertical text a short
decimal call occupies one upright cell of its own type size,
including when it follows sideways Latin letters. Use the
existing digit classifier and the same cell plan for breaking,
painting and navigation. Keep ordinary text, explicit orientation,
non-numeric labels and disabled digit grouping distinct. Resolve
the allowed digit counts (0, 2, 3 or 4) once, including numeric
strings. The default is two. A value of one is an important
control because it affects the first two-digit note.

## 306 — Keep placed inset text clear of pending definitions (#2622, #2673)

Ordinary text can pay for a note as part of testing the line
that cites it. An inset has already selected its legal cuts
when its first calls become visible. Keep those cuts. A
collection of pending calls may stay at the foot of the
column of origin if the whole collection fits under the
placed text. Account for the separator, gaps, any earlier
notes, the true column bottom under a band cap and the
actual measure of the destination. Otherwise carry the
pending calls to the point where body flow resumes.

When there is no more body, test the actual space before
placing notes. Prefer the next usable body column, skipping
float-only side slots, then an additional page. Keep vertical
spread reservations together and in citation order. Never
reserve a terminal collection over the existing text. Treat
a definition taller than an entire empty column as a separate
splitting problem. Avoid a loop creating identical empty
pages. Preserve the existing continuation machinery for
long notes in Rust.

The 1.x terminal case needs a correction. Record the original
output and measure overlap directly before using any new
reference. Keep #1369 controls for a box with enough room.
Retain first-caller ordinals and authored definition ranges
through each move. Recheck both the earlier inset projection
and the note surface, including note-only pages.

## 307 — Continue definitions in source order within printable frames (#2674)

The same group that exhausts its body frame can also cite a set
larger than a fresh column. The old 1.x reservation takes the full
height from a single bottom edge. Clamping remaining body height
at zero leaves the note above the top edge of the sheet. Two
[publication controls](openers/note-publications.json) lose visible
words while still passing structural validation.

Count whole lines against the actual remaining depth. Include the
separator once per occupied frame and the gap only between
definitions in that frame. Use the same fit tolerance and line
budget in the native solver and in the layout bridge. Keep a
compatibility path for consumers that have no loaded kernel.
A receiving body row needs its own space. A free terminal frame
does not. Stop with a layout error if even a fresh frame cannot
hold the separator and one line. Avoid retrying identical frames.

Every piece keeps the first caller and its own line range. Move
the placed lines as a unit without reintroducing a prefix at
the start of a continuation. A note remains one logical target,
including when two notes share a caller. The first piece controls
the number for page, column and spread scopes. A later piece
does not consume another number. Maintain distinct physical block
identifiers and a single logical target in fixed documents.

Check actual printed words, link destinations and accessible
structure together. Reading outside the trim, counting ZIP
entries or passing a PDF validator alone cannot establish
that the printed note is complete. Compare both hosts within
each generation before making claims across implementations.

## 308 — Fit the last inset with its preceding text (#2622, #2637)

A group that can split is handled separately from a run of
ordinary paragraphs. Solving each part independently loses
the last opportunity to move a paragraph to the next column,
carry the group intact, or split it across the chosen cut.
The first note in the two-column publication in #2674 then
lands in a different column, changing page count.

Offer the ordinary solver the last inset as a provisional
continuation of its band. For a proposed depth, use the same
body solver for the prefix, then use the measured inset's
existing row cursors for the space left in that column and
the later ones. Keep margins at occupied heads, drop them at
fresh heads, and charge the grid after a fragment. Test
whether actual rows arrive at the trial depth before
committing it. Reuse existing retry limits and the original
uncapped placement when a candidate fails.

Limit trials to the closing sheet. Never copy a book, rebuild
the inset's content or flatten a parallel group to fit a trial.
Preserve existing reservations, manual breaks and keep rules.
Attach pending notes to the actual children after the final
cuts are known. Compare the available and occupied depth of
each column, the caller, the line order within each stream,
and the printed note targets separately. Include controls with
balancing disabled.

## 309 — Carry the measured column cursor between adjacent insets (#2622, #2637)

The second set in ADR 308 exposes four kinds of prefix
information missing at an inset boundary. Keep the existing
body solver responsible for line decisions. A heading has
a next item even when the next item belongs to the inset
solver. Use its normal minimum-line test. Track the bottom
of the last line separately from the space charged after a
list. A final list gap may consume the remaining frame and
more. Always require the line itself to fit. Retain the full
debit in the VDT so a following item cannot use that space.

A note on the preceding text can leave one column shorter.
Only try a common cut when it fits above the actual note
and float reservations. A caller held back by a previous
pass keeps its prior limit. Preserve the separate rule for
the last inset's own notes, placed after the cuts.

For more than one group, pass a borrowed slice of measured
items. Track completed columns and the active column, using
the same collapsed margins, grid rounding, minimum cuts and
parallel stream cursors as final placement. Try consecutive
groups only at the end of the band. Stop at a span, a forced
break, a non-inset or the existing 4,096-item work limit.
Advance only the trial cursor during a proposal. Commit one
cap on success and let the normal placement path construct
the visible fragments, continuations and source maps once.
Failure leaves the uncapped pagination available.

## 310 — Separate a side frame's physical slot from text flow (#2670)

A one-and-a-half layout always has two physical rectangles.
The principal frame has logical index zero, even when the
other frame is on its left. Give the side frame index one
in that band. If the role is `text` it also participates
in pagination. If the role is `floats` it remains visible
to placement, paint and hit testing, but cannot take a
paragraph, count towards text capacity or consume a body
line. Keep both meanings separate in the API.

Calculate the side share on the complete logical measure.
Subtract this width and one gutter to obtain the principal
width. Convert character-grid overrides to the same basis.
For a physical left or right side, keep that side across
pages. Resolve inner and outer positions on each sheet using
the same binding and mirrored-margin rules as the compositor.
Measure from the logical inline edge before conversion to
physical coordinates in vertical flow.

A line break uses the measure of the column that actually
receives the line. Moving an entire paragraph may change
its tracking and opener. When a paragraph continues at a new
width, preserve its committed lines, source map, markers and
first indent and break only its outstanding text. Retain the
single-measure fast path for equal columns. Reject cycles
and respect cancellation when testing candidate cuts.

## 311 — Reserve direct footnotes at the line that calls them (#2676)

A reservation starts at a caller. The column before that
caller can have unused space smaller than the combined
cost of one more line and its definition. Retain the text
the flow has already accepted. If a call cannot stay, use
its cut as the effective limit of the previous frame. Do
not charge that frame for a definition it no longer holds.

Resolve the source offset against the delivered line slice.
For a first line on an otherwise empty column, pass the
cost to the continuation solver to guarantee progress.
For successive calls on one line, keep their combined cost.
Use the physical room after earlier notes, top and bottom
reservations. Retain the distinction between ordinary calls,
deferred groups, continuations and spread placement. Verify
the earlier prefix independently of the already placed note
and preserve the existing bounds on passes and pages.

## 312 — Rebreak a paragraph where the text measure changes (#2670)

The body paginator owns the actual page, column and first
unplaced line. Shaping owns the character boundaries and the
breaks. Let the paginator request a new total line count on
entry to a column. Keep the existing fixed-measure entry point
and the 1.x packed block representation. A caller that has no
variable measures needs no font access, shaping callback or
additional arrays. Abort the trial if the caller cannot make
progress. Keep that failure out of published snapshots.

A whole block can move before its first line is placed. At a
different width, remeasure the block including its first indent
and opening. After any accepted lines, keep those line objects,
their break positions, spans and glyphs. Break only the remaining
text for the next physical measure, restoring offsets to the
original paragraph. Use the existing continuation code for text
in linked frames. Follow the half-pixel tolerance in
[the original line loop](../../packages/postext/src/pipeline/build/pass/lines/lineColumn.ts).
Stay in logical column order even on a mirrored sheet. A
float-only slot can never request a body measure.

A balancing trial may choose another cut. A reservation pass
may move an entire paragraph. Keep their changes private until
the corresponding trial wins. Earlier snapshots retain their
own measurements. Mark width-dependent results for edit
invalidation. Check the retained result against a fresh run.
Include reserved slots, equal widths and same-width continuations
as controls. Compare direct Rust with bare WASM and both 1.x
hosts using real fonts. Check the complete text and source
intervals even where the hosts have different line breaks.

## 313 — Preserve tracking at a column turn (#2677)

A placement can choose less tracking to avoid a short final
line before placing the first line. Once any line is on a
sheet, that decision is part of the accepted paragraph. A
new width can change the number of unplaced lines. Keep the
chosen tracking, including zero, through the change. Use
ordinary looseness for the unplaced text. Do not retry the
whole paragraph at tighter spacing to save a new final line.

The 1.x guard requires the accepted prefix and tracking to
match before it adopts a new measure. A failed trial silently
kept a 398 px measure for a 90 px slot. Preserve the guard.
Fix the trial input so it cannot change the spacing or switch
measurement paths on behalf of already placed lines. Test
both a narrower and a wider receiving column with actual
font data. Check visible print independently of structural
validation. Retain the original receipt even when the new
output has a different number of sheets.

## 314 — Snap and short-line rules follow the block, not its last piece (#2670, #2678)

A list tail that fits whole takes its bottom margin to the next
grid line. Once an item has been split, its last piece charges
only the printed lines and leaves the margin pending, as the 1.x
line loop does when `partIndex` is not zero. Apply this in the
shared kernel. A run that resumes inside a block sees that block
as a first part, so its caller clears the snap flag.

Protect a short last line in paragraphs, and in list items when
`avoidRuntsInLists` is on. Leave a quotation as it breaks. Decide
it where the style is resolved, so that flow, insets, frames and
retained edits share one answer.

Rebreaking the remaining text of a tightened paragraph keeps the
tracking of its accepted lines (ADR 313). Store that value on the
result. A third column needs it as much as the second.

## 315 — Balance columns in rounds over whole placements (#2679)

A column that ends short takes whole grid lines where a reader
expects space: a box that closes it, headings, the end of a list,
under a formula, box or float. Paragraphs run a line long only
after that. `layout/flow/stretch` proposes these levers for every
short column at once, places the document again and compares each
run of pages between two forced breaks. It keeps the share of a
run that leaves fewer empty lines and refuses the others. At most
ten rounds change a run and thirty change a document, first with
the closing bands uncut, then after their cuts.

The kernel knows nothing of editorial order. It accepts space
above a block or at the head of a column, and only when its caller
asks through `FlowEdges` or a block flag. 1.x embeds the same
kernel, passes neither and places what it placed before.

Trials do not mutate the measured chapter. Each paragraph record
keeps its longer and shorter setting, with the limits and width
that produced them. An edit elsewhere reads them again. A block
that a round could have moved is marked as sensitive, so an edit
to it takes the complete path and has to equal a fresh composition.

The space after a paragraph container follows its last block. The
grid snap covers what it can of the bottom margin and the next
block receives only the rest. Keep both quantities separate in
the kernel instead of adding a rounded sum in the engine.

## 316 — Set an exercise as parts of the story (#2679)

An exercise is written as one fence and printed as a box, columns,
paragraphs, ruled areas and grids. Expand it into those parts while
the chapter is measured, and let the flow place them like authored
blocks. The authored tree stays as it was read, so a caret, an edit
and a reader still address the source.

A paragraph made for an exercise carries the block that owns it.
Its lines keep the offsets of the authored words where a line
comes from one block, and the address of the fence where it joins
several. 1.x gives every such paragraph the offset of the opening
fence and counts printed characters from there, which in a shuffled
item can run past the item. Comparisons accept either address when
both lie inside the same exercise and accept nothing else.

A drawn area reserves whole thousandths of a point, as a design of
1.x does.

## 317 — A paragraph style takes the text of its box (#2679)

Inside a box, the type fields a paragraph style leaves unset come
from the body of the box. With `paragraphStylesInBoxes: document`
they come from the body text of the document. Resolve the style
for the box and keep the result with the paragraph. The spacing of
the paragraphs around a box does not reach into it.

The left and right settings of a box name the sides where lines
start and end in the document. On a page read from the right the
whole box turns over. `start` and `end` follow the box itself.

## 318 — Measure text in the words of a canvas (#2679)

A browser shapes a string in words cut at spaces and at each CJK
character, so a face kerns a kana with the mark after it but not
with the next kana. 1.x measures and paints that way. Cut a run
that is not right to left at the same places (`paragraph/canvas.rs`)
before it reaches the shaper. In a paragraph with tab stops, CJK
text is measured one cell at a time and has no kerning between cells.

## 319 — Start a run of pages where the sheet changes (#2679)

A chapter can take a style of the book, and a styled heading can change
the margins, columns, text and colours of its section. Resolve each
combination once (`layout/scopes.rs`) as three styles: the sheets, the
designs of the pages and the text. The section ends at a heading of the
same level or higher, at a heading that ends sections and at a part.

A new geometry starts a run of pages of its own. Each run is placed with
one geometry, and the book is published after the last run is placed, so
that running heads know the number of pages. A book in one style is one
run and costs what it did.

A palette recolours by link. Text takes the colour an entry had, designs
and running heads take the entry they name.

A `:::space` between boxes counts lines of the page grid, also in a
section whose text has another line height.

A section that changes the margins but starts in the middle of a page
differs from 1.x. There, the next page takes the new margins. Here, the
next page that a break starts takes them.

## 320 — Place the side column after each pass over the text (#2679)

A layout with a side column for floats sets notes, figures and captions
beside the text. 1.x places them while it places the text. Here each pass
paginates the text first, and then one walk over the placed blocks fills
the side column (`flow/floats/side.rs`) in the order of 1.x: captions of
the figures of a page, boxes that wait, figures. The next pass reads what
it needs from that walk: where a page-wide block may cut the band, the
pages that only side objects fill and the captions that have to go back
under their figures. A caption that goes back stays there from the fourth
pass on, so that the passes settle.

A caption beside its figure is measured once for each place
(`objects/margin.rs`). Choosing between them does not measure text again.

A page-wide box closes its band on the grid of the page. It needs the
least number of lines that may stand alone under it, or moves to the
next page. A box that may be cut can also stand flush with the foot. The
page it leaves counts as finished for the balancing of its columns.

The label of a reference is never divided by the hyphenation patterns.

## 321 — Set a poem as one object and place its lines apart (#2679, #2680)

A line of verse stands where the longest line of its poem puts it, so a
poem is measured whole (`paragraph/verse.rs`): each written line, the part
that turns over, the mark that opens it and, in paired verse, the two
hemistichs. Every stanza is still a paragraph of the flow with its own
source range, and all of them keep the poem they were set with. A change
in one stanza sets the poem again.

A written line carries its own place. The breaker, the stretching of
justified lines and the balancing by looser paragraphs leave it alone.
A stanza to be kept whole marks its lines as joined, and no column ends
between joined lines unless it would stay empty.

A paragraph before a poem, or one that ends in a colon before a list,
gives up its last line rather than close a column. The flow kernel takes
that rule as a lead (`FlowLead`), and it moves the whole paragraph when
too few lines would stay.

`:::space` belongs to the block below it. It used to end a run of text,
and the text above it was levelled alone. The kernel adds it after the
margins collapse and before the grid line. The head of a column drops it.

At the foot of a closing column a poem, like a list, ends at its text.
The space to the next grid line does not count against the cut.

## 322 — Put floated boxes in the queue of the figures (#2680)

A box with `placement: top`, `bottom` or `auto` leaves the text and waits
in the same queue as the figures, in the order of the source. Its placed
slices cover all its rows, where a figure has one, and the band it takes
keeps the margin of the box when that is wider than a line.

Three rules are its own. A box taller than the column stays in the text,
where it can be cut. A box asked for the head of a page waits for the next
page and never takes a foot. A box at the foot of a closing page does not
rise to meet the text, and nothing below it does either.

## 323 — Fasten boxes to the page before the text gives way (#2680)

A box with `placement: fixed` waits in the queue of the figures too, but
its place comes from the page: an edge of the text area, of the trim or of
the bleed, and a distance from it. `flow/floats/pins.rs` works out the
lines it covers and takes them from the foot or the head of the columns
under it. The placed slice keeps its own start and width, and the band
that draws the page reads them from `Space::pinned`.

Text set before the box never moves for it. When the box would cover that
text, or another object, it goes to the next page and the text after it
goes along. A page refused once stays refused, so the passes settle. The
exception is a box that closes its section: the columns are cut level
above it, and the ones beside it can take the lines it displaces.

The lever that opens space under a figure at the head of a column does not
act under a fastened box, as in 1.x.

A box with `width: auto` is drawn round its title and prints nothing else.
A titled box with no content ends at its title, without the gap below it.

## 324 — Set note calls, labels and note customs by language (#2680)

Raised figures, note calls and reference labels are neither Han nor Latin
for the characters beside them. The CJK kernel receives their ranges
(`Prepared::apart`), adds no quarter em around them, keeps each one with
the character before it and opens no justified space after a label. The
column of a bibliography label reaches the kernel the same way.

`style/regional.rs` fills in the note settings that a document leaves out.
Books in Russian and the languages that share its custom count notes by
page and use an asterisk. Japanese books gather the notes after the
chapter when the text runs down the page, and set the call to the right of
the line. Settings written by the author are never replaced.

A call has a size of its own when `markerSize` or its position asks for
one. The position `side` is still printed as a superscript.

The records compared with 1.x now include the rows of a contents list and
the notes gathered at the end of a chapter.

## 325 — Place figures while the text runs (#2680)

Figures used to be placed by repeating a page until its reservations and
its text agreed. Several figures waiting together could settle on places
that no forward reading gives, or on none. A run is now set once, forward.

The kernel (`paginate.rs`) tells a listener about every line it places
(`ColumnEvents`). `flow/events.rs` turns that into the moments that matter
to a figure, and `flow/floats/seats.rs` keeps the queue. A figure is asked
for at its citation or its fence, takes the first place with room for it,
and takes that room from the column that is still open. A figure of the
same type never overtakes one that waits. A new page serves the queue
before its text. When the kernel goes back to an earlier line, the
listener goes back too (`rewind`).

The rules that follow from it, all as in 1.x:

- Figures at the foot of the same columns stack in reading order, the
  last one lowest.
- Figures offered at the first block of a band are placed before the
  columns are cut level. The cut needs two columns still open. It is tried
  again up to three lines lower and then given up.
- A section that ends level is cut level whatever closes it, except after
  a column break set by hand. Columns of different widths count by area.
- A forced page break leaves the waiting figures a page of their own.
- `placement.shrink`, `minScale` and `layout.floatShrink` reduce a picture
  to the place it is offered or to a page. The caption is set again.

A picture that is still taller than its page keeps its height, as in 1.x.
This engine reports `frame-overflow` and 1.x says nothing. The two stored
cases declare it in `nativeOnly`, and the test fails if it stops appearing.

A template that follows a full-page plate now opens after the plate. The
earlier test expected the opposite, which 1.x does not do.

Not done in this pass: tables divided inside a figure place, figures with
a side caption that shrink, `footFloatRow`, `openerFloats`, and notes at
the foot, which still settle by repetition.

## 326 — Cut a band level by setting it again (#2680)

Three mechanisms chose where the columns of a band end: one inside a run
of the kernel, one for divided boxes and one for a title across the page.
None of them saw a band made of several runs. `flow/cuts.rs` replaces them
for every band that something closes. The flow remembers the start of the
open band. When a box, a title or the end of a section closes it, the
band is measured, and set again from its start under one cut.

The rules are those of 1.x:

- A box across the page needs level columns with room under them. Uneven
  columns are cut for it even when balancing is off. A box that divides
  also follows columns that differ by one line.
- The first cut is the mean depth, or the head of a column that holds only
  a figure. It moves down up to three lines, and is then dropped.
- The end of a section or a title cuts the band only when balancing is on.
  Figures at the foot count as text. A cut that holds is tried once more,
  higher by the lines that every column leaves empty.
- When the box leaves for the next page, the band it leaves is levelled as
  the end of a section is (`beforeSpan`).
- The last column of a page that ends there keeps its natural end above a
  box. The empty lines are not shared out inside it.
- Comic strips across the page follow the rules of a box.

A cut now belongs to the band where it was measured. 1.x measures all the
bands in one pass and cuts them in the next. If an earlier cut moves the
text, the later one no longer fits its band and is dropped, or keeps its
old depth. A box that continues on the second page then ends in one long
column. This engine levels it. The difference is deliberate, and
`a_continued_box_ends_level_where_the_cuts_before_it_leave_it` holds it.

Not done: a box kept whole that leaves the last column does not ask for a
cut, and a band set on a leading of its own is still cut on the grid.

## 327 — Fill text fields, names and printed addresses in the engine (#2680)

The engine reads the front matter of an article and fills its placeholders,
spells counters out in words, cuts long author lists, formats the
references of every bundled citation style and prints link addresses in the
text or as notes. Before, a host had to do each of these first.

A thematic break with an ornament is read as three blocks: the start of a
paragraph group, the ornament and the end of the group. The style of the
group is internal and is added to the resolved settings, so every output
finds it. Braille writes a blank line and the scholarly XML leaves the
ornament out, as in 1.x.

Fixed spaces stay in the face of their text when that face has a word
space (`FontSpec::covers`). The old route of the measuring kernel, which
1.x uses, keeps its behaviour. The cost of ending a line at a space reaches
the line breaker as a glue cost (`paragraph/spaces.rs`).

Results of 1.x that are not copied:

- `:ltr[…]{lang=bg}` is measured there with the letter forms of the
  document and painted with its own. This engine measures what it paints.
- A bibliography entry with no text prints its label twice there.
- The date 2026-02-30 becomes March 2 there. Here it stays as written.
- Lists of names cut with "and others" are sorted there by the
  placeholder name.

The stored cases now run with the citation engine of 1.x registered.
Notices that only this engine gives are declared case by case.

## 328 — Set folded notes, reading marks and figure forms in the kernel (#2680)

Folded notes (warichu), the marks of a Chinese text read in Japanese and
the brackets of book titles reach the CJK composer as optional inputs of
`Prepared`. A Latin line that holds any of them goes to the same composer.
A document without them does no extra work, and 1.x callers keep their
results.

The forms of figures stay in the family name while the settings are read
(`Lora@onum+tnum`) and become OpenType features of the text style. The
measuring, the painting and the readers share that one source.

Languages whose words the dictionary divides are measured by whole words,
and again on both sides of a cut that is used. Greedy lines now do so too.

A character missing from the chosen font keeps the width of the face that
draws it. The stored references give it the width of the missing glyph,
because their harness has no fallback faces. The difference is deliberate.

Results of 1.x that are not copied: a title inside a folded note divides
the note there, a citation inside a title breaks the title there, and
`:underline[…]{…}` prints the braces there.

Not done: the wavy title line, emphasis dots, name lines and side lines
have their measure and their line breaks, but no backend paints them yet.

## 329 — Set the marks and designs of boxes, symbols and scores (#2680)

The icon or marker of a box, its rule and the design of its frame are
measured with the box (`layout/inset/marks.rs`). A box design uses the
machinery of heading designs. Symbols in the text are inline boxes beside
chips. In the tagged PDF a symbol is a figure with its description, and an
empty description makes it an ornament.

The engine does not engrave music. The session lists the scores of a
document and the host returns one SVG for each system. A score without an
engraving keeps its place and gives `score-engraving`. This keeps the
music library out of the core.

Line numbers are drawn on the finished page. A document that uses them is
not resumed from a kept state, so an edit there sets more pages.

A blank in an exercise keeps the space that its answer would take beside
a Han character. It stores the kind of each letter, never the letter, so
no export can reveal the answer.

A picture beside a box on a vertical page stays upright. 1.x turns its
frame and stretches the picture.

Not done: links from a callout number to its line in the list, and the
options `tint`, `repeat` and `dotted` of symbol pictures. Scores of
several systems have not been compared with real engravings.

## 330 — Build the index, the glossary and the lists of figures (#2680)

`:::index`, `:::glossary`, the abbreviations and `:::toc{of=…}` are set as
generated rows, like the contents. Their page numbers come from the
finished layout, and the book is set again until they stop changing.
A definition printed in the margin is set on the finished pages. One that
finds no room becomes a footnote, and the document is then composed at most
once more. Local edits are off while margin definitions are on.

Rows that belong together reach the page kernel as `FlowGroup`. An index
entry leaves at least two rows on each side of a column break, and a block
of the contents asks for room where it begins.

Alphabetical order comes from `data/collation.txt`, made from the CLDR data
of ICU by `migration/collation.mjs`. The engine needs neither at run time.
Against ICU, 4,000 pairs in each of 45 languages give the same order except
for rare sequences in Arabic, Bengali, Hindi, Danish and Norwegian. The
reading order of Korean hanja and the accents of Canadian French are not
covered.

A closing band set on a leading of its own is cut in lines of that leading
(`trailingStep`), so an index ends level without a hole under it.

Differences with 1.x that are kept: page numbers in a glossary are links,
unclosed ranges and unknown targets are reported, and formulas in an index
term are set instead of printing their source.

Known limit: a link from a list goes to the paragraph that holds the mark.
When that paragraph runs over a page break, the link can reach the page
before the one printed.

The features of ADRs 326 to 330 cost 3 to 5 % in the benchmark of long
balanced books. An edit in a book of 320 pages takes 45 ms (p50) against
43 ms before. The target of 16 ms is still open.

## 331 — Compare what is drawn, not only the text (#2680)

The replays compared pages, columns, headings and lines of text. A caption
that broke in another place, a table with other column widths or a figure
set lower went unseen. They now also compare the place, size and text of
every picture, table, cell, caption, box, formula, score, code line, note,
comic panel and balloon. `drawn` in `migration/openers/projection.mjs`
reads them from 1.x, and `drawn` in `examples/support/placed.rs` from a
snapshot. The 1,084 stored cases check the same.

Both engines need the real fonts for that. `faces.mjs` registers the public
families the samples use, the comic faces and the figure styles, each file
pinned by its hash in `public-faces.json` and `comic-faces.json`. Before,
both sides measured such text in different stand-ins. `scores.mjs` gives
the native engine the systems that the music engine of 1.x draws.

The comparison found these faults in the native engine, now corrected:

- References and formula numbers in captions, notes and table cells were
  not written.
- Captions and cells broke lines by the rules of running text.
- Table headers ignored `headerTextTransform` and the weights of the book.
- A closing figure narrower than the page was lifted under the text.
- The comment that hides the number of a callout was the same in every
  language, and `callouts="1-2-3"` marked nothing instead of being a flag.
- Code on a vertical page was measured as upright letters.
- The QR code of a printed link stood on the wrong side in a page that runs
  right to left.
- A web address in the note of a citation broke as an ordinary word.

A stored case declares a place of its own in `drawnElsewhere`, with the
reason. The test fails if 1.x agrees with it again. Two cases do:

- 1.x counts a parenthesis of its internal marks in the width of a glossary
  term, which widens that column of a table. Rust measures the words.
- With a gap wider than the note, 1.x sets the text of a printed link off
  the page. Rust leaves it half of the measure.

## 332 — Lists that give space, and lines measured as they are drawn (#2680)

`headings.balancing.shrinkListSpacing` takes back the space of a list when
its last item lacks a fraction of a line at the foot of a column. The rule
is in the column packer that 1.x embeds (`postext-layout`), behind three
block flags that only the native engine sets, so the result of 1.x is the
same with the rebuilt kernel. The margin above the list gives first and the
gaps between the items share the rest.

A closing band had two rules: the balancing driver, and an older pass
(`balance_tails`) that levelled the last page after it. The second one cut
a line short under a box that the first had already stretched. Only the
driver remains.

Smaller rules corrected against 1.x:

- Greedy text shaped by its language keeps the kerning across a hyphen or
  a dash where the line does not end there. The pieces were added one by
  one, so a heading with "multi-edition" was measured about a pixel narrow.
- A word wider than its table cell is divided as in formatted text.
- A box ends at the cut of its column. Text can end below it.
- The first paragraph of a `:::columns` group that no box holds is flush.
- A heading design that is on and names no slot has the elements of the
  factory running head.
- The balancing driver can set a paragraph with an initial a line looser
  or tighter.

Rust also reports the words it divides inside table cells
(`wordDividedBySyllable`). 1.x says nothing about them. The stored cases
declare it in `nativeOnly`. There are 1,105 cases now.

## 333 — Tables cut between their rows (#2680)

A table that its place does not hold is cut between two rows, and the rest
goes on in the next column or page under the same header. It applies to
floating tables and to tables in the text, with `tableStyle.overflow`
(`split`, `clip`, `hide`), `splitInline`, the continued caption and the line
that sends the reader on.

In the document tree each place has a table of its own. Its `part` gives the
rows that stand there and whether the table goes on, and holds the whole
table. Cells keep the row numbers of the whole table everywhere. Each
output reads what it needs:

- Formats without pages (reflowable HTML and EPUB, semantic Word, CSV) write
  the whole table once.
- A tagged PDF has one `Table` with every row that is printed. Repeated
  headers, continued captions and the line that sends on are artifacts.
- Fixed HTML and EPUB, facsimile Word and InDesign write a table for each
  place, with its header, because each page is read or edited by itself.

In a layout of a column and a half, an object is measured for the width of
each column where it can stand. A float of two columns spans the page there,
as in 1.x.

A trial cut of a closing band used to look like a page of that height, so
the packer forced lines out of paragraphs that may not be divided there: five
lines could end as one line in each of five columns. A cut now makes the
columns short, as in 1.x, and the widow and orphan minimums hold.

Rust and 1.x differ on purpose here:

- 1.x offers a line of space at the end of a list to level the columns, and
  never applies it before a table. Rust applies it.
- 1.x records as column height the cut of a band whose first block is a
  table that passes it. Nothing is drawn with that height.
- With `overflow: clip`, 1.x can drop rows only to level the columns of the
  last page. Rust drops the rows that no place holds.
- With `overflow: hide`, 1.x can leave the empty page where the table did
  not fit. Rust does not.

Of 645 generated chapters with tables, 602 have the same lines in both
engines. The rest are the differences above, places where Rust ends a page
sooner or more evenly, and two gaps that stay open in #2680: boxes in the
text of a column and a half, and the cut of a band that a box leaves.

## 334 — Word ties, stacks and the head of a column (#2680)

A search for settings that no native code reads found several rules missing.
These now follow 1.x:

- `bodyText.wordTies` keeps together the short words and pairs that Polish,
  Czech, Slovak, Slovenian, Croatian, Hungarian and the languages in Cyrillic
  do not part. It is on by default in those languages, and a passage or run
  that names its language takes the ties of that language.
- `bodyText.stacks` weighs two lines in a row that end or start alike. The
  measuring kernel asks its host for the edges of each possible line through
  the `Edges` trait, so 1.x pays nothing for it.
- `bodyText.hyphenateAcrossColumns` sets again a paragraph whose last line in
  a column would end on a hyphen. The packing kernel offers each split to its
  host before it takes it (`ColumnEvents::split`).
- `bodyText.tashkil` takes the vowel marks out as the chapter is read, so the
  contents and the running heads agree with the text.
- `headings.columnHeadSpace: 'remainder'` keeps the part of a space above that
  is no whole grid line. `headings.keepWithNextSpread` lets a heading close
  the last column of an even page.
- `lang` on a passage changes its hyphenation, letterforms and ties. Only
  `dir` changes its direction.

The dash that opens a line of dialogue is followed by a fixed space in the
languages with word ties, also as the chapter is read.

Line numbers in `Measures::avoid_hyphens` count from one, as in the line
breaker. They were passed as if they counted from zero.

Of 334 generated chapters for these settings, 323 have the same lines in both
engines. The other 11 also differ with the settings off.

## 335 — Diagrams in their own crate (#2680)

`crates/diagrams` reads Mermaid, DOT and D2, lays the graph out and draws it
as SVG. It does not depend on the engine. The host gives it the settings, the
themes, the book's faces and a function that measures words, so the same code
serves a chapter and a drawing on its own.

- The patterns of the 1.x readers run on a small backtracking matcher
  (`pattern.rs`). A crate for regular expressions would add a dependency and
  would not repeat the JavaScript rules for lookahead and back references.
- The themes are data (`themes.json`), with the values of 1.x.
- `migration/diagrams/cases.mjs` writes the reference from 1.x. The repository
  keeps 419 sources with what is read from them, and the hashes of 415
  drawings. A larger set adds 5,021 sources broken at random and 2,903
  drawings in different widths, themes and languages.
- Six of the 2,903 drawings differ and are listed in `tests.rs`. In five
  journeys 1.x breaks the longest name at its own width because of a rounding
  difference. The sixth is a source that opens a group again inside another.
- A graph of 200 nodes is laid out in 2 ms, against 41 to 45 ms in 1.x.

In a chapter a diagram is a picture. The engine keeps each drawing by its
source, theme, width and faces, so an edit elsewhere does not draw it again.
A drawing keeps its own size, also when it is wider than the column, and only
`layout.fitFiguresToPage` makes it smaller in the text. Warnings about small
letters and thin lines use the size at which the drawing is placed.

Four rules around it were also missing:

- `bodyText.justifyHardBreaks` justifies the line before a forced break when
  its spaces allow it, and tries the paragraph a line shorter if not.
- `crossRefs.breakLabels` lets a label made of words break at its spaces. By
  default the label stays whole.
- A reference to a figure that the text itself makes numbers it at the first
  citation.
- Balancing counts the gap after a list or a box as a place for an empty line
  also when a figure or a table follows, but such a block does not move. The
  line was added above it here. Twenty-nine chapters of the corpora agree now
  that did not before.

## 336 — One ink for figures (#2680)

`diagramStyle.singleInk` recolours SVG figures as 1.x does. The new colours
are computed when an export reads the picture (`publication/single.rs`). The
session keeps the author's file, so the setting changes no measure and no
cached page.

- PDF puts the tints on the plate of a spot ink. In 1.x they were process
  colours. A gradient in a spot ink still goes to the process plates.
- References such as `url(#a)` and `href="#a"` keep their value. 1.x read
  some of them as short hexadecimal colours and broke the reference.
- IDML and JATS keep the original file, as in 1.x. A host that paints the raw
  file itself also shows the original.
- Symbols in the text are recoloured in every export. In 1.x only the PDF did.

`single_cases.txt` holds 1.x results for the recolouring.

## 337 — Marks that go with the letters (#2680)

The highlighter styles, underlines, strikes, emphasis marks, name and title
lines and side lines are drawn from the placed runs of a line. They never
change its measure or its breaks. A line makes its drawings the first time they
are asked for (`Line::highlights` below the letters, `Line::marks` above them),
so composing and editing do not pay for them.

`links.style` belongs to an output, not to the layout. `Snapshot::paint_for`
takes a `Medium` and gives the letters of a link their colour
(`Letters::color`) and the link its line. `Snapshot::paint` paints for a
screen. The reflowable readers write one CSS rule for the authored links and
leave references, citations and glossary links alone.

Differences from 1.x, all accepted:

- 1.x centres an emphasis mark on the width that a letter has alone. Here it is
  centred on the placed letter. In Latin text they are up to 0.4 px apart.
- An underline ends where its last placed letter ends, kerning included.
- 1.x loses the second of two highlights that touch, and joins the lines of two
  neighbouring links with one address across the text between them.
- In a style that slices its bands, only the true ends of the phrase have the
  padding and the corners. 1.x also gave them to the other end of a piece made
  of one word, and to both parts of a divided word.
- A completed task is struck with the line of its face. 1.x used a fixed height
  and thickness for it.
- The uneven edges of a `rough` band depend on its position in the line. In 1.x
  they depend on its position on the page, so they changed when it moved.

## 338 — Boxes that leave a page, barriers and the back of a part (#2680)

A box that finds no room in the last column goes to the next page and leaves
that column short. As in 1.x, the levers try to fill the column first, and only
if it is still uneven is its band cut level (`End::Exit`). The band then counts
as a closing one: no line goes under the float over one of its columns. The
headings over the box count for the cut and go on with the box. A cut remembers
the box that asked for it, because another boundary can cut the same band.

Headings before a box that breaks now go on with it when its first part finds
no room. They used to stay alone at the foot of the column.

`calloutStyles[].floatBarrier` stops the flow before the box until every float
asked for has a place. In one column the box follows on the same page. A box
across the page goes under the band, which is cut level unless the floats that
wait need pages of their own.

The rest of a box that is kept together but is taller than a column stays whole
once a column can hold it.

`parts.versoDesign` is drawn on the blank page after a part page. It adds no
fragment, so the page stays blank for the text and for page counts.

Known differences from 1.x:

- After floats that took pages of their own, the empty columns of the band have
  another height. No text moves.
- A lever at the head of a column under a float keeps its place when the band is
  cut again. In 1.x it belongs to the paragraph that was there, so a band that
  1.x cuts can stay whole here.

## 339 — Prices in table cells, and chapters compared in their own faces (#2680)

A cell of a price list such as `$4 · $5` holds two prices. 1.x reads table cells
and figure captions with the rule of Pandoc: the opening dollar has no space
after it, the closing one no space before it and no digit after it. The
paragraph parser is more permissive, and the native engine used that rule
everywhere. `Options::prices` selects the strict rule for cells and snippets.

The chapters of the Cookbook used to be compared with EB Garamond in place of
about 150 families that the pinned set does not hold. Both engines measured the
same wrong face, but a book set for a display face often falls apart in a text
face, and the differences found were not the ones a reader would see.
`openers/recipe-faces.json` pins the published faces of the recipes by hash.
Set `POSTEXT_RECIPE_FACES` to add them to a replay. 365 of the 431 chapters
agree in their own faces.

## 340 — Footnotes are set while the text is placed (#2680)

Notes used to be placed after a pass over the pages, and the pass was repeated
until the feet of the columns stopped moving. A note that took its citing line
to the next page could leave the page it had shortened, so some chapters needed
many rounds and some did not settle on the pages of 1.x.

The paginator now asks how much of a column's foot the lines it is about to
accept will need (`ColumnEvents::owed`). The lines that first call a note and
the note share the column, and nothing that stands already moves for it. Notes
called in a box wait for the text after the box, or stay under it when the text
goes on in another column and there is room. A note deeper than its column goes
on in the next one. With `placement: "spread"` the notes of the first page wait
for the second. Notes no longer cause rounds of their own.

Where the columns of a page have different widths, a note is broken at the
width of the column that receives it. A note that goes on keeps the lines of
its first column.

A column too shallow for a note separator and one line is an error
(`Error::Layout`), as in 1.x, instead of a run of empty pages.

Known differences from 1.x:

- 1.x prints the call of a note in a heading as literal text. Here the heading
  shows the number and the note is set.
- When a carried note fills one column of the last page, 1.x tries to level the
  band, gives up after three attempts and leaves the other column open under its
  text. Here that column ends at its last line. Text and notes are the same.

## 341 — Objects take the measure of the column that receives them (#2680)

In a column-and-a-half layout the text goes through columns of two widths. A
paragraph was already broken again for the column it reached. Boxes, pictures,
tables, formulas and stanzas were measured once, for the narrow column.

A document that sets such objects in unequal columns is now measured twice, for
the narrow column and for the main one (`flow/others.rs`). The paginator asks
for the lines and the height of an item in the column that is about to take it
(`ColumnEvents::height`, `lines`, `joins`), so a move to the next column changes
the measure in the same pass. Floats of one column take the same measurements.
Documents with equal columns, or without objects, are measured once as before.

A box cut between two columns goes on at the new measure (`Frame::resumed`):
the rows already placed keep their numbers, the paragraph at the cut is broken
again from its next line, and the rest comes from the second measurement.

Known differences from 1.x:

- 1.x keeps the first measurement when an object, a list entry or an index line
  moves to the next column, and its lines or its table stick out of a narrow
  column. Here they are measured again.
- A `:::columns` group cut between two unequal columns keeps the width of the
  first one. 1.x divides the second one again.
- With notes at the foot, 1.x can set the end of a long box past the foot of
  its column. Here the box is cut.

## 342 — Cells hold lists, and tables, groups and citations follow the direction of the page (#2680)

The public chapters were laid out again in their own faces. This decision
covers the causes found in that comparison.

- **Lists in cells** (`paragraph/cell.rs`). A line of a table cell that starts
  with a bullet, or with one to three digits and a point or a parenthesis, is
  an item with a hanging indent. Two spaces before it add a level, up to five.
- **Direction of a table**. `table.direction` decides on which side the first
  column stands. Without it the table follows the text of the page. The first
  column of a `:::columns` group also stands at the right when the text reads
  from right to left. Both stood at the left before.
- **Citations**. A citation or a bibliography entry that reads against its
  surroundings is isolated, so its punctuation stays at its own side
  (`postext/isolate`, also set by `:ltr[]` and `:rtl[]`).
- **Notes**. Notes set ragged break and divide words by the rules of ragged
  text, even when the body is justified.
- **Plates**. With `captionMeasure: "body"`, the caption of a full-page plate
  takes the width of the picture after the picture has been reduced to leave
  room for that caption.

Known differences from 1.x:

- 1.x measures the runs of a line one by one. Here a pair of letters is kerned
  across the edge of a run when both sides use the same face, so some lines
  and highlights are between 0.05 and 2.6 px narrower. The breaks are the same.
- In 1.x the source of a heading ends before its closing marks. Here it ends
  after the last authored word.
- 1.x keeps lines of no height for a hidden heading. Here a hidden heading has
  its place in the outline and no lines. Decision 440 replaced this point: the
  lines are kept in a list of their own.
- On a narrow line, a word with several hard hyphens can move whole to the next
  line where 1.x divides it at one of them. Three widths of a code such as
  `SK-C-251` show it. The cause is still open.

The comparison treats the second and third points as equal. It compares the
text, the place and the start of every heading as before.

## 343 — Text beside pictures, tables and boxes (#2680)

A picture, a table or a box with `wrap` takes its place as any other object,
with the whole band of its column. When the next text can run beside it, the
column gets that band back and the lines that meet it are broken at their own
measure (`layout/beside.rs`, `layout/flow/floats/seats/beside.rs`). The other
blocks go on under the object. For an object at the foot, they end above it.

- **The kernel** asks the host for the lines of a text once its place is known
  (`ColumnEvents::beside`). The answer can be `AGAIN`: the text then goes under
  the object, and the kernel asks for the room of the column once more.
- **A paragraph that continues beside an object** goes under it when its rest
  would need other letter spacing than the lines already placed. In a column
  without objects, the rest is set at the whole measure without that spacing.
- **Columns with text beside an object** are not levelled at the end of a
  section and take no space from the balancing passes. A list there gives back
  no space. A box holds its column even if no text comes beside it.
- **Labels**. A box of `width: "auto"` takes the share that it asked for, and
  its frame is as wide as its title.
- **A line without room**, as one between two objects, keeps its words whole
  (`Measures::whole_words`). Frames of a composed page keep the rule they had.
- **Pages from right to left**. A narrow picture or box now stands on the side
  that its `align` or `wrap` names. It stood on the opposite side before, also
  without text beside it.

In reduced chapters, 318 of 324 with pictures and 248 of 260 with boxes agree
with 1.x. Known differences:

- With a box at the foot and text beside it, 1.x moves the next block down by
  the depth of the box when another box or a heading follows. This leaves an
  empty space in the text. Here the text goes on without it.
- Two objects side by side at the foot, with no room between them, give another
  column height in three chapters.
- An object taller than its page takes another number of pages.
- 1.x does not lower the closing columns of one chapter with a picture and a
  heading. The lines stand at the same places.
- One chapter with a box taller than half its column has a paragraph that is a
  line shorter.
- When a box in the text is too short for lines beside it, 1.x sets it at the
  whole width. Here it keeps the width that it asked for.

Decision 455 has the rest: text beside the holes of a die-cut page, the
notices of `wrap`, and objects with `wrap` on composed pages.

## 344 — Columns of different width, headings under a box and codes in captions (#2680)

**Columns of different width.** In a `oneAndHalf` layout each object has one
measurement for the main column and one for the narrow column, and lines may run
beside it in either. The kernel now asks the host for the space around an object
once it knows the column (`ColumnEvents::margins`), as it already did for the
height. The column that receives the object decides whether text runs beside it.

**Paragraphs set a line longer or shorter.** Balancing measured these at the
main column. A paragraph in the narrow column could therefore never fill it.
They now take the measure of the column they stand in, and are broken again when
they move to a column of another width.

1.x does not break such a paragraph again. If it was measured at the end of the
main column and moved to the narrow one, its lines run past the edge of the
narrow column. A paragraph that was tried and refused also keeps those lines,
and the trial is then judged on them. This is a defect and is not reproduced. Of
120 chapters written for this layout, 99 agree with 1.x. With that one rule
corrected in a copy of 1.x, 119 agree.

**A box beside no text.** ADR 343 said that such a box holds its column. That
was too broad: the column is levelled and balanced as any other. The box itself
is not a block of the text, so balancing neither moves it nor adds space under
it.

**A heading under a page-wide box.** When the columns are the rest of a page, a
heading looks at the depth of the whole page to know if it is in a short column,
and it no longer stays alone at the foot. A page-wide box right under another
one leaves room for the least text under it, or goes to the next page.

**Codes in captions and notes.** A code such as `AF-B4EUK6-F1` can be divided
after a hyphen between two letters. This closes the open point of ADR 342. In 25
of 544 test captions, codes such as `USSR–2` still break at another place.

**Sections.** The entries of a bibliography keep the body size of the document
in a section with its own text style. A page keeps its own writing direction
(`Page::writing`), so a horizontal section in a vertical book is read and
exported with the right axes.

Marks of proper names in a section with its own CJK font are 0.5 px away from
1.x. 1.x places them from a fixed glyph centre. Here the centre of the font is
used.

## 345 — Openers, side columns, repeated titles and doubled marks (#2680)

These rules come from chapters of the public recipes that still differed.

**Under a page-wide opener.** Text under a float at the head of a column is not
levelled with the text that stands right under the opener
(`ColumnEvents::headed`). A picture under a page-wide title fills its column
even if the text goes on in the next one. The exact space above a heading or a
box holds only if nothing but the end of a container stands before it.

**Order of objects.** Floats of the columns and objects of the side column are
listed in the order of the text that calls for them.

**Heading designs beside the side column.** The boxes that a heading design
draws in the side column keep their place, and side figures move clear of them.

**Words of a divided object.** The English defaults for "(cont.)" and
"Continued" are no longer in the stored defaults, where they hid the words of
the document language. Tables, boxes and contents now read
`data/continuations.tsv`.

**Labelled listings.** If `codeStyle.label` is set, the title of a listing goes
to the label. A `label` on the fence comes before the title. Until now the
title was set as a row inside the box.

**Doubled marks.** `……`, `——` and `――` take the forms of Han text in a Chinese
or Japanese document. They are measured apart from the marks around them, as a
browser canvas does. A paragraph that is only a row of dashes is set in cells.

Three differences from 1.x are kept:

- A list whose items are separated by ruled answer lines keeps one width for
  its numbers. 1.x measures "1." and "2." apart.
- Thai text divides at the end of a word. In one declaration 1.x divides inside
  a word.
- An address inside a broken reference is that of the reference as written.

Of 431 public chapters, 398 agree with 1.x (389 before).

## 346 — "Continued" at the foot of a divided box (#2680)

`continuesMarkerEnabled` now works in the ordinary flow, for boxes and
listings. The marker takes the body face of the box and its words come from the
style or from the document language. Its height is part of the room a cut needs.

`Callout::onward` keeps the lines, and the page prints them among its
decorations (`DecorationSource::Onward`). Readers and exports already treat
decorations as furniture: PDF marks them as artifacts, and the HTML reader,
EPUB and Word in reading order leave them out.

Positions agree with 1.x in both directions of writing, in nested boxes, in
columns inside a box and beside an icon. One result differs. When a paragraph
follows a group of columns in a box and does not fit, 1.x finds no cut and runs
the box past the foot of the page. Here the paragraph moves on.

## 347 — A section's own text stays in its text (#2680)

A section can set its body in another size and leading. Its boxes, listings,
floats and the gaps between columns keep those of the document, as in 1.x.
`Plan` holds both sets: `styles` is the text in effect and `main` leaves out
what the section changes.

**Balanced ends.** The cut that levels the columns before a wide object counts
in lines of the text in the band when all of it shares one leading.

**Heads without text.** A wide block starts under the head figures of every
column that has no text above it.

**Boxes at the foot.** The depth a column reports for a box ends with the
column.

**Entries of a bibliography.** They can be set a line longer to fill a short
column, as paragraphs are.

**Marks in footnotes.** An index mark or a glossary term inside a footnote
takes the page that prints the note. If a note is defined twice, the first
definition counts.

Kept differences from 1.x:

- In a heading design, a slot of generated text points at the first character
  of the heading's words. 1.x points at the `#`.
- Emphasis marks stand from the measured centre of the face. 1.x uses 0.38 em
  for every face.
- A highlight band that ends before a comma includes the kern between the two.
- In one of 60 random bibliographies 1.x runs out of passes and leaves the last
  page uneven. Here it is level.

Of 431 public chapters, 403 agree with 1.x (398 before). Five more differ only
because the test harness has no music engraver, and two need die-cut holes,
which the engine does not have yet.

## 348 — Holes through the leaves (#2688)

`Page::die_cut` holds the holes of a page and the outline of its leaf, and
`Page::paper` the stock of a `:::paper` run. A hole belongs to a leaf, so both
sides carry it, mirrored on the back. Pages can only be stamped once each one
has its place in the book. A book with dies or paper runs therefore lays out
whole and does not stream its first pages, and an edit does not resume in the
middle of it.

**Text.** A hole with a clearance is one more object that text runs beside,
kept where it is. Every turn of a paragraph asks for it, because a hole can
also stand at the head of the next column or page.

**Output.** Each format shows the cut in its own way:

- PDF never erases anything. The die line has a separation of its own, set to
  overprint, in a layer that a reader can hide. Relief dies have the plates
  `Emboss` and `Deboss`. PDF 1.4 has no layers, so PDF/X-1a and PDF/A-1 leave
  them out. A PDF/A file for the screen gives the plate an RGB alternate,
  because it has no output intent for a CMYK one.
- SVG and raster pages are transparent where they are cut.
  `ExportOptions::beneath` draws the pages below in the holes, down to the
  board. Fixed-page HTML and EPUB always draw them.
- InDesign gets a locked layer with editable shapes. Each one is labelled with
  the id of its die, and an import reads it back.

The shadow at the edge of a hole is six strokes clipped to the hole, not a
blur, so SVG and raster agree without a filter.

**Checks.** `dieCutText`, `dieCutTrim`, `dieCutGutter` and `dieCutUnknown` are
in the preflight. `dieCutUnknown` and `paperAttributeInvalid` are also layout
diagnostics.

Kept differences from 1.x:

- After a page turn 1.x can print a heading over a hole, and it loses the wrap
  after a box or on the back of the first leaf of a run. Here the text keeps
  clear.
- Between two holes a line can be narrower than a word. The word is divided by
  letter, with the diagnostic `wordDividedByCharacter`.
- A closing band with a hole can be levelled to another depth.
- A blank page with a hole reports a used depth of 0.
- 1.x does not finish one long justified chapter with a list and two holes.

In both engines an object that starts above a hole and reaches into it stays
where it is. The front of a leaf that was already set when a run opens on its
back does not wrap either. Mirrored pages, vertical text and composed sheets
do not wrap around holes yet.

A template cannot cut a shape yet: the engine does not draw the decoration of
page templates.

Of 431 public chapters, 404 agree with 1.x (403 before).

## 349 — One core for every design slot (#2689)

A design slot is a list of texts, rules, boxes and pictures placed against
each other. The designs of headings and the running heads had two
implementations, and the second one knew only part of the rules. Both now use
`layout/design`: `geometry` places the elements and `art` draws them. The slot
says where its values come from through the `Source` trait.

Running heads gain by it: `start` and `end` edges, anchors to other elements,
sizes that follow a frame, boxes behind texts, initials, `when` and `unless`,
`{attr.x}`, `{chapterTitleAtTop}`, `{chapterNumberAtTop}` and the guide words
`{firstMark.k}` and `{lastMark.k}`.

**Guide words.** They depend on the paragraphs of a page, so a book that uses
them does not resume in the middle of an edit. The edit of one paragraph still
stays local when its headword is the same.

**Links.** The `link` of a running element reaches PDF, SVG and the fixed pages
of HTML and EPUB, and `Snapshot::running_link_at` finds it. In an accessible
PDF 1.x leaves these annotations out of the structure, which PDF/UA-1 does not
allow. Here each one has a `Link` element of its own and the words stay an
artifact. On a section opener that has content, the reflowable formats do not
print the link of the whole element.

The drawn rows of running heads, feet and templates are compared with 1.x as
well. 409 of 431 public chapters agree. The others need the decoration of page
templates or a `path` in a header, which are the next steps of #2689.

## 350 — Paths, gradients and compositing of design elements (#2689)

A `path` or a `pathGroup` of a design slot becomes a list of `paint::Shape`:
an outline with a solid or graded ink and an optional pen. The same value goes
to the PDF, SVG, raster, Word and IDML writers, and no writer reads the design
again. `paint::Effect` holds the opacity, blend mode, turn, clip and mask of
any element.

**Boxes.** A lone path is turned round the centre of its ink, and its gradient
and mask span that ink: the outline and half of its pen. A group uses the box
of its element. A clip always uses the box of the element. These are the rules
of 1.x.

**Word and IDML.** Neither format has all of the effects. A path is turned
there and its opacity goes into its inks, so nothing is lost for the usual
designs. A text, picture or box with an opacity, a turn, a clip or a mask is
written without it, as in 1.x.

**Contrast.** Words over a filled path have a ground of unknown colour, so the
check leaves them out and does not report a false pair.

## 351 — The decoration of page templates (#2689)

A composed page keeps a `Backdrop`: the boxes of its frames as declared and as
laid, the headings and pictures in them, and the sheet in the case of a spread.
The decoration is a third slot of the page furniture, after the header and the
footer, and reads its places from there. The furniture can then be set again,
for a new page number or a new palette, without composing the page.

**Order.** The decoration is painted under the frames, and an element with
`over` goes on top of them. PDF, SVG, raster, Word and IDML keep that order. On
a spread each page draws the elements that reach its bleed.

**Connectors.** They join frames, groups, elements, the instances of a repeated
frame and points of a picture. An end that takes no room on the page is left
out in silence, because 1.x only writes it to its layout log.

**Ruled frames.** The lines of `frame.rules` go on the box of a frame that has
content and with the decoration when it is empty, as in 1.x. The box of a
styled frame is no longer drawn when no text names the frame.

**Checks.** 430 of the 431 public chapters draw the same furniture as 1.x. The
last one is a piano score read from MusicXML, which fails before it reaches the
furniture. Twelve reduced chapters fix the rules of this decision; there are
1,536 cases now. The elements that cut the paper and the checks for missing
folios and covered text are still to come.

## 352 — Elements that cut the paper (#2689, #2688)

A `cut` element of a page template takes its place with the rest of the
decoration and is then lifted out of it. A hole goes to `Page::die_cut` and a
relief die to `Page::plates`, which the PDF, SVG, raster, Word and IDML writers
already read.

**Delivery.** A hole shows on both sides of its leaf and can go through the
leaves behind. When a template of the book can cut, a page is delivered once
the other side of its leaf is laid. Books without such a template are streamed
page by page as before.

**Edits.** The quick path for the text of one sheet kept the decoration of the
page before the edit. It now gives way to the whole layout when a frame moves
and the decoration refers to a frame or to another element, so that a band or a
hole that hangs from a text follows it.

**Placement.** An edge such as `right` says nothing of a place beside another
element. As in 1.x, the element is set on the top left of the other one.

The stored rows of a page now include its holes, the outline of its leaf and
its relief dies. Six more reduced chapters bring the total to 1,542.

## 353 — Boxes drawn with their own shape (#2692, #2689)

`BoxPaint` holds the ink of any box: a callout and its stripe, a tab, a frame
of a composed page, a designed box, a running head and a listing. A box with
one radius, one border and one colour is still a rounded rectangle. Any other
is a list of shapes made once, when it is laid, and every output draws them.

**Outline.** `paint/boxes.rs` is the one place that makes an outline from the
corners, the tab and the fillets. The border goes inside it, as in 1.x. A side
with a colour or a width of its own is a path that is split at its corners.
Word gets custom shapes and IDML polygons.

**Sides.** The settings name sides of the flow. A page from right to left turns
the outline over, and a vertical one turns it a quarter.

**Tables.** A table with a radius has a `TableFrame` with two outlines: its
fills are cut at the middle of its line and its inner rules at the outer edge.
A part of a cut table is square where it goes on. Word draws the fills and the
frame as shapes. IDML keeps the table square and says so, as 1.x does.

**Pictures cut in nine.** The pieces are pictures of their own inside
`Image::slices`, placed from the corner of the box, so that the painters need
nothing new. Word and IDML place each piece while there are 64 or fewer. In
1.x they stretch the whole picture there, which deforms the corners. The first
piece has the description of the picture and the others are decorative.
`Snapshot::slice_notices` reports the insets that do not fit, and the session
answers `sliceNotices`.

**Frames of composed pages in Word and IDML.** Both writers follow
`Page::layers`, which gives the frames, the decoration of the template and the
fragments from the bottom up. The box, tab and title of a frame were missing
there. Boxes follow the turn of their fragment in Word as well.

**Looks.** `Dress` is the box style of a frame with its own look and the one
that its fence names. Two frames share measured text only when it is the same.

**Palettes.** `style/palette.rs` reads every linked colour through the palette
before the settings are resolved, tints included, so a colour written with an
old value follows its entry. The defaults follow it too: a stripe or a tab
without a colour takes the main colour of the book. The palette of a part, a
section or a page is the same step with other entries.

The palette of a composed page reaches the backgrounds, sides and gradient
stops of its boxes. A story that goes on in another template finds its frames
in the colours of that page. Its text keeps the colours of the page where it is
written, while 1.x takes those of the page where it lands.

**Checks.** The stored rows of a page include its painted boxes, its round
tables and the pieces of its pictures. 211 new cases bring the total to 1,753.

**Characters outside a face.** The furniture of ten synthetic chapters names a
face without Chinese or Arabic. 1.x gives such a character the width of the
empty box of the face, and the engine gives it the width that the script has in
a fallback face, as it does in the text. The same chapters in their own faces
are equal, so the difference stays.

## 354. The icon of a label tab is a drawing of its box, and a tint is a color of the picture

A label tab can carry a picture, a character or a drawn ring (#2693).

**Icon.** It is one more element of `CalloutArt`, with the id `label-icon`, so
that every painter, exporter and check that knows the drawings of a box has it.
Inside the tab it stands before the words, on the right when they read from
right to left, and widens the tab. Beside the tab the rule starts after it.

**Tint.** `Image::tint` says the one color of a picture. `Asset::read` applies
it, so no output can forget it: a drawing gets the color in each of its paints
with their opacity, except in masks, whose shades are coverage. A bitmap keeps
its transparency alone. In PDF it is a one-bit stencil at half opacity, as in
1.x, painted in the ink of the color and valid in every profile. The cache keys
include the tint. A symbol in the text uses the same field for the color it
names.

**Differences from 1.x.** Word shows the tint, which 1.x leaves out with a
notice.

**Vertical text.** The words of a tab stand on their alphabetic baseline. They
were 0.38 em off the middle in vertical text, which no comparison showed. The
stored rows now have the words of each tab and the icons of each box. 95 new
cases bring the total to 1,848.

## 355. A reflowable publication writes the rules of the boxes that it uses

The HTML page and the EPUB that reflow showed every box as plain text between
its neighbours. Now each style in use is a class with the rules that 1.x gives
its EPUB: background or gradient, borders, stripe, corners, padding, margins,
text, title, tab and icon (#2694). Styles that no box has are left out.

**One source.** The rules read the same resolved settings as the layout:
`Look::passage`, `callout_configuration`, `callout_body` and `callout_label`.
The box that prints an exercise is in no setting, so its declaration comes from
the looks of the exercise.

**Units.** Lengths are ems of the text of the box. Borders and the stripe are
CSS pixels. What the letters of a box share with the text around it is not
written.

**Evidence.** `migration/reflow-cases.py` writes 179 requests, also in vertical
and right-to-left books. `reflow_styles` and `reflow-styles.mjs` answer them,
and `reflow-styles.py` compares the declarations. These differences stay:

- 1.x puts the sides and corners of a vertical box, and the gradients of
  vertical and mirrored boxes, on the sides of the page. Here they follow the
  text, as both layouts do.
- 1.x has one class for the title and the words of the tab, with the look of
  the tab. Here each has its own class and look.
- Letter spacing of the body does not reach the title or the icon.
- A light ink is darkened when its box has no background, as headings are.
- The color that a box gives its lists reaches the numbers, as in the layout.
- The colors of bold and italic words are written whenever they differ from
  the color of the box. 1.x compares them with those of its body text, for
  which the native sheet has no rule yet.
- A box that its design draws stays text. 1.x makes one picture of it.

## 356. Rules of the text, tables, captions and code in reflowable publications

The style sheet of a reflowable publication takes the look of its text from
the configuration, as the boxes (355) and the headings do.

**Text.** The body, bold and italic words, quotations, lists and the paragraph
styles in use have rules in ems of their own text. A paragraph that print
starts at the edge has the class `pt-flush`, from the measured paragraph and
not from a list of selectors. The marker of an item is text of the page, in
the face of its level, so it reads the same as in print.

**Passages.** A `:::paragraphs` fence prints nothing, so no block on the pages
names it. `publication::passages` finds the innermost fence of each paragraph
once. The class `ps-…` of a paragraph and its style in IDML come from there.
The alignment and the indents of the fence itself are an inline style, as they
hold for that passage alone.

**Tables, captions and code.** Each style is complete under its own class, so
none has to undo another. A listing is a figure with its title and language.
Its marked lines are `mark` and its line numbers are hidden from assistive
technology. A wide table scrolls in its own frame.

**Links.** Internal links, citations, terms and note calls have a class each.
A link to the web keeps its line.

**Settings that follow another.** References take the ink of bold words, and
the rules of a table the ink of the text, when they have none of their own.
Both were missing in print too. `migration/follow-settings.mjs` changes each
setting of 1.x alone and lists what follows it. The example `settings_probe`
does the same here. The other settings that follow one are read where they are
used: contents, index, scores and list separators.

**Evidence.** `reflow-cases.py` writes 389 requests. The comparison also tests
the text of 1.x, so that a class that is missing here shows as a difference. It
finds 308 equal. These differences stay:

- Bold and italic words in a paragraph style or a box without inks of its own
  take those of the body, as both layouts do. 1.x gives them the ink of the
  passage here.
- The margins of a paragraph style in a box are ems of the size it has there.
  1.x scales the font but leaves margins above and at the sides unscaled.
- Paragraphs with space between them keep the first-line indent that print
  gives them.
- The markers of a list keep the size that the configuration gives them.
- The space between items is a rule of the list and not of each item.
- Reference words that the author wrote are not made bold. Print does not.
- A cell keeps its own background, which 1.x drops, and header rows are a
  `thead` with scopes.
- The rule for small capitals has another name for the same effect.

## 357. Notes, generated lists and marks in the text keep their structure in reflowable books

**Passages.** A highlight, a named style, a title or a line beside characters
can hold several runs. `publication/reader/nest.rs` gives each passage one
element, from the outermost in, so its band or its line does not start again at
every bold word. The characters of one word share a `ruby`. Brackets of titles
and notes, kanbun marks, first uses of a term (`dfn`) and short forms
(`abbr` with the long one) are written as print resolves them. Short numbers
and pairs of marks of vertical text share an upright cell, by the same rules as
IDML (`publication/cells.rs`). A link is never cut, so a note has one call.

**Lists.** `lists.rs` writes a glossary as `dl` with its terms, an index with a
paragraph for each head and each term, a bibliography and definitions beside
the text with their classes, and contents without the page numbers of print. A
citation leads to its own entry. It led to the heading of the list, in PDF too:
`reference_location` now finds the row of any generated list.

**Style sheet.** `apparatus.rs` and `marks.rs` write only the rules of what the
text uses. The type of each list comes from the function that the layout calls,
so the settings are read in one place.

**Exercises.** A printed chip names its answer, and the reader writes the
control there. The frame around a word bank is a decoration and not an item of
the reading order. A block with several fragments on a fixed page has one id.

**Evidence.** The comparison has 42 more requests, for notes, contents,
glossary, index, highlights, named styles, marks beside characters, kanbun and
vertical cells. It finds 326 of 431 equal: 311 of the 389 of decision 356 and
15 of the new ones. EPUBCheck has no error or warning in 141 of the books. The new differences:

- A row of the contents has a plain number. 1.x gives it the bold ink of the
  markers of a list.
- Italics and weight of the paragraph style of a glossary apply. 1.x leaves
  them out.
- The space above a glossary is that of print.
- The head of an index group has the line height of the index.
- Emphasis marks of 1.x also have a general rule, which the rule of their shape
  always replaces.
- Bold and italic words in a named style or an index keep its ink, as in print.
- An unknown highlight has the class of the first style, whose look it takes.
- The notes of a chapter stand at its end, and only the first has a rule above.

## 358. Word and IDML place a composed frame as its page does

**A scale is a unit.** Word has no scale for a text box, and the sizes, the leading, the tracking, the tab stops and the
inline objects of a box all pass through the resolution of the page. The Word writer therefore writes a frame whose text
was made smaller to fit in a finer unit: `PageWriter::sized` divides the resolution by the factor of the map and leaves a
map that only moves and turns. No measure has a rule of its own for a fitted frame.

**A frame is a text frame.** The native IDML writer now tells the frames of a composed page to the shared writer, which
already knew how to scale and to thread them from the display traces of 1.x. Each column of a frame is a text frame and
the parts of a story are linked within the page. Before, the frames were taken for the columns of the book's own thread.
As in 1.x, a paragraph style takes the name of the frame or of its style. Boxes, objects and headings with a design keep
frames of their own, where 1.x puts all the text of a frame in its one story.

**The other half of a spread.** The page that owns a frame has its fragments, and the facing page only a view of them.
In InDesign two pages side by side are one spread, so the frame itself reaches across the spine and nothing is copied.
What lies below the frames of both pages (paper and template decoration) is written before any frame of the spread, for the
second page would otherwise cover it. In Word, and in IDML with one page a spread, the facing page gets a copy: its box as a
shape, its pictures as pictures without a description, and its words as one drawing. The words can be found, edited and
read aloud once. 1.x writes them twice in IDML, as a second set of text frames.

**Continuation marks.** The lines that say where a story goes on were missing from both formats and are now labels.

**Evidence.** `tests/composed_export.rs` compares the first baseline, the start of the line, the size, the leading and the
turn with the native page in both formats, for a fitted frame that is upright, turned 90° and turned 30°, for its tab and
its title, for words and pictures across a spread, for a story in two frames and for the four pairs of writing modes. A
table with an SVG in a cell that crosses the spine is left out of the copy with a warning, since the formats refuse an SVG
inside another.

## 359. A page that lost its folio is compared with its siblings

**What is asked.** `Snapshot::furniture_notices` is `folioMissing` of 1.x. The composed pages of one template and one side
are compared with each other, and a page without a folio, a running head or a running foot is reported when at least two
pages and more than half of the others draw it. Both ends come from the composition: what a page draws from its placed
running elements, and what it means to draw from the same rules that the layout uses to choose them (role, side, `when`,
`unless`, and an element left out taking with it what hangs on it). `furniture::wanted` stops before the last of them, an
empty text, which is the fault being looked for. An empty `label` on the fence takes a page number away on purpose. The
session answers `furnitureNotices`, with a capability of the same name.

**Masters in InDesign have page furniture only.** The decoration of a template was also offered to the plan of masters.
A band under a running foot then took the foot for its own, and the variable page number became a fixed one. The header
and the footer now give the path of the element that was placed, which is right for the footer of a template too, and
the decoration stays on its page as in 1.x.

**Evidence.** `tests/furniture_notices.rs` has the cases of 1.x, the source of the notice and the empty label.
`tests/composed_export.rs` sets a band under a running foot and reads the masters.

## 360. Overlaps on composed pages are read from the pages

**Four warnings, one pass over the page.** `Snapshot::overlap_notices` has `frameCovered`, `frameOutsideArea`,
`decorationOverlap` and `decorationPairOverlap` of 1.x. 1.x finds the first two while it lays a page out and keeps them
with the document. Here they are read from the retained pages when someone asks, so composition and edits do nothing for
them. The ink of a frame is a list of boxes made from the same placed objects that the painters read: surfaces, words,
pictures, tables and the elements of designs, each through its own transform. A picture with an outline covers by its rows.

**The axes of the template.** The boxes are compared in the reading axes of the sheet, with the two halves of a spread
side by side, since offsets, sides and heights are written in those axes. A page keeps for this its resolved template, the
final boxes of the groups, and one map per half (`Laid`). The template was already shared, and the groups are few.

**Changes.** The proposals are those of 1.x: layer, exclusion, heights, continuation, and the shortest move that takes one
frame off another without landing on a third or leaving its host. They are data, not text.

**Differences from 1.x.** A justified line is measured as it is painted, where 1.x takes its width before justification.
On a vertical page 1.x reads the box of a picture with its sides exchanged, and native uses its place on the page. Pictures
cover by their outline in vertical writing too. A turned element of a design or a decoration is read where it is painted.
A drawing of a design covers nothing, since its box is not its shape.

**Evidence.** `migration/composed/overlaps.mjs` and `inspectOverlaps` in the replay compare both engines on the 80
replays of public chapters with composed pages and on the fixture of 1.x in six forms: as it is, right to left, vertical, as a spread, with
turned frames and with an outline. 24 of the 27 findings of 1.x are equal, changes included, and the other three have the
first two causes above. `tests/overlap_notices.rs` ports the 1.x cases, and applies every offered change to see that it
clears its notice and makes no other.

## 361. A letter in balanced columns stays in its paragraph

**What balancing reads.** Balancing moves whole lines, and the number and the height of the lines of a paragraph are all
it takes from most of them. Only a paragraph offered a line more or fewer is read letter by letter, when it is set again
with other tracking. Until now every paragraph beside a short column was held for either reason, so in a book with two
balanced columns almost any letter laid the whole chapter out again.

**Three degrees.** An entry of the index says what the rest of the layout owes to the letters of its block. `Free` owes
nothing. `Offered` was within reach of a lever, and its measurement keeps what each trial gave. `Pinned` had its lines
broken for the place where they stand, or was tried without a record. An edit of an offered paragraph repeats the same
trials with the new text. If the lines are as many and as high as before, and each trial has the same answer, every round
of balancing would decide the same, and only that paragraph is published. A paragraph that stands a line longer takes the
new setting of that trial. Where words are kept whole at the foot of a column, a paragraph with a divided word goes the
long way, because the break could be mended again.

**Pages compared by identity.** `Arc` compares addresses before contents only for types that are `Eq`, and geometry in
floating point does not derive it. The retained types now say so by hand, since a placed coordinate is always finite. A
page that kept its lines is compared without reading its glyphs.

**Work done once.** The settings that pagination asks for each block are read once for each run. A measured paragraph
remembers that it has every glyph and no formula. The composer keeps the marks of lists, which repeat across a book, and
forgets them when fonts or languages change.

**Two rounding rules.** A line that replaces another takes its row, because a box adds the same distances in another
order. One letter outside ASCII is always measured by the shaper: the shared table answered for it only when it had met
it alone, so the last bit of a width depended on what had been typed before.

**A reading half written.** A tone without its syllable stopped the layout with an error while someone was typing it. It
now takes no room.

**Evidence.** `inspectEdits` in the replay writes letters and words all over a chapter and compares each revision with
the same text composed from nothing. 9,043 edits in the 431 public chapters are identical, positions and findings
included. `tests/edits/balanced.rs` does the same in balanced columns, with short columns filled and with words kept whole.
Issue #2701.

## 362. Words beside a reference stay in their block

**The case.** The local path read an edited paragraph again on its own, so it only took paragraphs whose reading needs
nothing else. A list item, or a paragraph with a reference, a citation or a note, laid the chapter out again for one
letter.

**Structure and words.** What the rest of a publication reads from such a block is its structure: the marker, the
references in their order, the notes it calls. The block is read alone before and after the edit. Both readings must have
the same spans, with the same roles, marks and attributes, and the first must equal the block that the chapter holds. The
printed numbers are then taken from the retained measurement. The edit itself can only write letters, digits, spaces and
the stops of a sentence, and must stay clear of the signs already there, since any other sign can open or close markup.

**The same line.** A note goes to the foot of the column that calls it, and a figure after its citation. The result is
published alone only if every reference stays on its line. An item keeps its marker, and nested items are read with their
indentation.

**Evidence.** `tests/edits/structured.rs` writes beside references, in nested items and in links, and then writes and
removes signs that change the structure. In the public chapters 380 of 715 letters written in list items are now local,
where none were. All 9,043 edits of the replay equal a clean composition.

## 363. An edit composes its chapter, not the book

**The case.** A sentence that adds a line moves the text after it. Unless the change stopped inside a run of plain
paragraphs, every chapter was measured, placed and published again: 130 ms in a book of 2,400 pages, almost all of it to
reach the same pages.

**One solver.** The new path does not place anything in its own way. Measuring, floats, balancing, notes and furniture run as
in a whole composition, over the items of one chapter. A line stands for the end of the chapter before it, and the first
line of the next chapter closes it, so that breaks to odd pages leave the same blank sheets. Balancing already judges the
pages between two forced breaks on their own. When it runs out of rounds in a book, the decisions of one stretch depend on
the others, and that book does not take this path.

**What a chapter reads.** A composition keeps its outline, the folio of each block, the places of the resources and which
chapter first asked for each one. Folios continue from the page before the chapter, and the running head from the title in
force there.

**When it stands.** The chapter must fill the same sheets, with the folio after them unchanged. Titles in the contents,
destinations of references and resources in a list must have the same folios, and notes the same numbers. The findings
must be the same, in the same order. Otherwise the whole book is composed as before. Books with parts, composed pages,
cut leaves, an index, numbered lines or guide words also take the long way for now.

**A better first guess.** Numbers that depend on pages need a pass to find them and another to confirm them. A revision now
starts from the numbers of the last one, for contents, notes numbered by page, composed sheets and titles whose design
reads their place. Most edits confirm them in one pass. A book is still said to be free of such numbers only when nothing
printed reads a page.

**Moved lines.** A running text was set once and moved to the other pages, so its last bit depended on the first page that
printed it. It is now shared only between pages where it stands in the same place.

**Evidence.** `examples/book_edits.rs` measures a sentence in books of up to 200 chapters. `inspectEdits` in the replay
also accepts several chapters: 390 books made from the public chapters, 4,019 edits in different chapters, all equal to a
clean composition in positions, sources and findings. `tests/edits/chapters.rs` covers figures cited in every chapter,
notes, odd pages, totals, a second column of another width and contents in another chapter. Issue #2701.

## 364. Texts that a revision sets again are kept

An edited heading, a new figure or a chapter that needs another sheet composes the whole book. Body paragraphs kept their
lines between revisions, but cells of tables, captions, labels, designs, notes in lists and paragraphs that change frame
in a composed page were shaped again each time. In a book with tables they took two thirds of the revision.

**One store.** `Composer` keeps the paragraphs and rows it has set, found by their text with its marks and source map, the
whole style, the measures and the kind of setting. All of them are compared, and the hash only finds the candidates, so a
kept result is the one that would be computed. The first setting of a body paragraph does not go through the store,
because its own record already keeps it. The store is emptied together with the shaping caches, and whenever the
dictionaries or the names that are not divided change.

**Bounded.** There are two generations of 262,144 UTF-16 units. A text asked for again moves to the young generation, and
the old one is dropped when the young one fills. The guide needs 17 MB more in the replay, and the other two books
measured do not change.

**Styles and fonts.** Chapter styles and the styles of a section are resolved once per session for each set of values.
The four variants of a family are looked up once per composer in a library with few families, as was already done in one
with many. Before, each label looked through every registered font for each variant.

**Trials.** A balancing trial is taken from the record of the last revision when its style is equal, and not only when it
is the same allocation.

**Evidence.** The replay times a letter written and removed in a heading (`timeTitles`), in 390 books made from the public
chapters. 9,043 edits in the public chapters and 4,019 in those books equal a clean composition. Issue #2701.

## 365. A structural edit composes the chapters that it reaches

**The case.** ADR 363 keeps the book when a chapter fills the same sheets. Enter in a paragraph, a letter in a title or a
text that needs another sheet still composed all of it: 165 to 320 ms in a book of 2,443 pages, for one changed chapter.

**Chapter by chapter.** A chapter starts on a fresh sheet, so it reads only a few things of the ones before it: the folio,
the running title, the section in force, and which resources have been placed. A revision goes through the book in order.
A chapter with the same text, the same numbers and the same start keeps its sheets. One whose start has moved keeps its
text, and its sheets are renumbered and their running matter drawn again. The others go through the usual flow with the
sheets composed so far before them. References and notes are then checked as in any pass, and a folio that changes
composes only the chapters that name it.

**What reaches a chapter.** Two outlines are compared: numbers of titles, labels of resources, notes, equations and
destinations. A chapter is composed when it has or names one that changed. Lists of titles and figures follow every
entry in them, and their rows go through the store of ADR 364.

**Moved blocks.** Inserting or removing blocks renumbers those after them. Their measures, folios and places follow the
new number, so that a new paragraph does not measure the rest of its chapter again.

**Sides.** An odd shift swaps left and right sheets. The chapters after it can keep their text only when margins, columns,
floats and titles do not depend on the side. With titles that open on odd pages the shift is even, or a blank sheet
absorbs it.

**Findings.** They must have the order of a whole composition, which goes through the book once per step: measures,
placement, sheets, running matter. Each finding keeps its step, and the lists of the chapters are merged by step and
chapter. The placement can return to a chapter, so when several have findings there the book is composed as a whole. So is
a book with diagrams whose notices change, because each notice is given once.

**Left out.** Books with parts, fences, an index or a glossary of marked words, a formatted bibliography, notes made from
links, exercises, cut leaves, composed or comic pages, numbered lines, guide words, chapters with their own styles, and
chapters that end in a page break are composed as a whole.

**Evidence.** 390 books made from the public chapters are edited by letters, words, new and removed blocks and texts of
260 phrases, and each revision equals a clean composition in positions, sources and findings. `tests/edits/revision.rs`
covers odd and free openings, running heads with folios, lists, totals, notes numbered by page and the colours of a
section. Issue #2701.

## 366. A composed book as the document tree of 1.x

The canvas, the PDF writer, the HTML reader, Folio and the Sandbox read the `VDTDocument` of 1.x. `Snapshot::document_tree`
writes that tree from the native one, so a host can change its engine before its renderers, and one renderer at a time.
`Snapshot::page_tree` writes a single page.

**One direction.** The tree is an exchange format. The native engine never reads it, and its own renderers use the
native tree. Nothing of its shape enters the model.

**What is compared.** `migration/tree/reference.mjs` writes the trees of 1.x for the 1,848 reduced chapters,
`examples/document_tree.rs` writes the native ones, and `compare.py` compares every field. A field is only settled there
when both forms print the same or no reader uses it:

- Notes of the composer to itself: layout keys, logs, balancing marks, grid marks, iteration counts and whether the last
  pass changed nothing.
- Names of blocks. The names have to agree inside each tree.
- Words of one look cut into another number of pieces, joined with their order of painting.
- Fonts and colours, compared as painted and not as defaults of the block with exceptions.
- A box with sides or corners of its own, which is one rectangle in 1.x and the shapes of its ink here.
- Generated rows, whose characters all map to one place, compared without the place of each line.
- Parts of an exercise. 1.x places them where the exercise opens, and here they keep the place of their words.
- The first row of a table that is not divided, before or after its header.
- Pages known here and absent in 1.x: links of glossary rows.
- The markup of a diagram, whose places are compared through its nodes and texts.

**Corrections found.** A number of the index led to the first page of the paragraph that holds the mark. Each mark is now
a destination of its own, so the number leads to the page that it prints, also in PDF, HTML and EPUB. A link inside a
superscript or a subscript was printed as plain text by the exports and is now a link.

**What the renderers make of it.** `migration/tree/paint.mjs` gives both trees to the renderers of 1.x. Of the 1,848
cases, 1,281 have the same display list item by item, 1,200 the same HTML and 1,730 a PDF of the same size within 200
bytes. Most of the others print the same in another form: a box with round corners is one rectangle there and a path here
(118 cases), an icon has the box of its place and not of its glyph (32), and a generated row maps to another place.

**In a session.** `documentTree` and `pageTree` return the tree as a PVDT v1 value, in WebAssembly, Node and Python, and
`nativeDocument` of `postext` makes a `VDTDocument` of it with the configuration. In WebAssembly a book of 300 pages takes
583 ms to write and 61 ms to read. One page takes 1.9 ms, in a book of any length, so a host repaints the pages that an
edit changes and not the book.

**Open.** 1,065 trees are equal and 1,263 are equal without the findings of the content and the settings. The others are
listed in issue #2702: findings not written yet, exercises answered on screen, QR codes in notes, article metadata, joined
annotations of Chinese and Japanese lines and boxes with unequal sides.

**Evidence.** `tests/document_tree.rs` compares 48 stored trees and covers both corrections. Issue #2702.

## 367. Findings are typed, and the tree and the session read the same ones

**Decision.** What an editor checks before the press is computed by the engine and returned as typed notices. `Snapshot`
has `line_notices`, `name_notices`, `written_notices`, `contents_notices` and `setting_notices`. The document tree writes
them as `contentWarnings` and `configWarnings` of 1.x, and a session returns them through queries of the same names in
WebAssembly, Node and Python. The capability `textNotices` announces them.

**Computed when asked.** An edit does not pay for them. They read the composed book, so they agree with its lines and
pages, and each has a form that can be cancelled. Those of the settings are kept with the document, because an edit of the
text does not change them.

**Settings.** `config::setting_notices` reads a configuration without composing it: types, unknown keys, closed lists of
words, numerals, fonts, boxes, design slots, exercises and die-cuts. The checks of covers, print production, PDF
conformance and conditions are not ported yet, nor is the limit on the size of the CJK grid.

**Details of a diagnostic.** `Diagnostic.details` holds the values that 1.x gives as fields, such as the locale without a
dictionary or the glossary entry without a target. A host does not have to read them from the message.

**Result.** Trees equal to those of 1.x go from 1,065 to 1,277 of the 1,848 cases. The kinds that still differ, each in a
few cases, are ragged lines of citations and notes, moved and shrunk floats, margin entries of the glossary and divided
words of an index.

**Evidence.** `tests/text_notices.rs`, the unit tests of `config/notices` and `quality/written`, and
`tests/document_tree.rs`. Issue #2702.

## 368. The native command works on several books, versions and files at once

**Decision.** `postext-native` has the commands `build`, `diff`, `join`, `design` and `config` of 1.x, and `--all-variants`
and `--variants` for the versions of a book. The rules of a design and of a join belong to the engine (`designs` and
`join`), so an application has them without the command. What only a terminal needs, such as file names, watching and
summaries, stays in the command.

**One composition.** `build` lays the book out once and gives the same immutable snapshot to each writer. A PDF written by
`build` has the bytes of the one that `pdf` writes. Each variant is composed on its own, `--jobs` of them at a time, with
a report of its own, and the reports are joined in the order of the book.

**Differences.** Pages are compared by the digests that `check` already gives. They equal those of 1.x, so a report made
with one command can be read next to a report of the other.

**Settings in effect.** `config::effective` gives the value of every setting, with the defaults of the language, the
elements and the boxes. The defaults and the JSON Schema are data files that `migration/config` and the schema script of
1.x write, and a test of 1.x fails when they are out of date.

**Files beside a page.** `Publication::detach` moves the pictures and fonts of an HTML page to files. Quotation marks are
entities in the text of a book, so an address in the page is always one that the writer put there.

**Differences from 1.x.** The report of a choice in a join has the place or the number that was asked for, and not both.
`diff --comment` needs the network and is not in the command. `build --watch` looks at the size and date of the sources
every 150 ms, which needs no dependency.

**Evidence.** `tests/native_books.rs`, the unit tests of `join`, `designs` and `config/effective`, and
`tests/designs.rs`. Seven joins of four public books give the same files as 1.x, byte for byte. Of 260 configurations,
156 have the same settings in effect, and the rest differ in keys that no design reads or that 1.x leaves out. Issue
#2703.

## 369. A print cover is a document that the engine composes as any other

**Decision.** `Snapshot::cover(version, kind)` returns the sheet of a version (its size, panels, folds and barcode box), the
notices of its design and a `Document` with a single page template. The same engine composes that document, and every
writer publishes it: there is no second path that paints covers. `Document::cover_for` does it with a number of pages that
the caller knows, without composing the book.

**Drawings.** Shapes, gradients, shadows, mirrored bleeds, cut pictures and barcodes are SVG resources of that document.
Their text is escaped when it is written and never read back as markup.

**Bitmaps inside a drawing.** Covers need them, so the raster and PDF writers now read the PNG, JPEG, GIF and WebP data that
an SVG picture carries, each within the pixel limit of the export. An address, a file name or a drawing inside a drawing
is still an error. A PDF keeps such a drawing as paths and writes each bitmap once. This turns on the `raster-images`
feature of `resvg`, whose decoders were already in the lock file.

**Letters inside a drawing.** Text in a family that the book does not carry was lost by the raster and PDF writers. It is now
set in the family of the body text, as 1.x does in a PDF. This applies to every SVG picture and not only to covers.

**Strong reductions.** A bitmap painted at less than half its size starts from an average of its pixels, made once by
halving. Before, thin lines of an engraving broke up in thumbnails and low-resolution pages.

**Differences from 1.x.** The pictures of the book are always at hand, so a mirror or a clip is never skipped as the 1.x
command does. An unknown version or a sheet that the binding does not have is an error, not the first one. Notices count
bytes of the source and not UTF-16 units.

**Evidence.** 2,433 covers have the same page, template, text, resources and notices as in 1.x: the public books in up to
three languages with the 20 built-in bindings, the recorded recipes and nine designs that ask for everything. The bitmaps
that the engine draws differ by one level at most. `migration/covers` makes that comparison and `tests/print_covers.rs`
keeps 21 of them. The four designs painted as PNG and as PDF were compared with 1.x by eye. Covers add 110 KB to the
compressed WebAssembly session, from 8.43 to 8.54 MB. Issue #2704.

## 370. One list of findings, in the words of 1.x

**Decision.** `Snapshot::findings()` returns everything that a composition has to say about a book, each finding with its
chapter, the fields that 1.x gives to that kind and its sentence. The document tree, the session and the `check` command
read that list. `other_diagnostics()` returns what the native engine reports and 1.x has no kind for. A diagnostic that a
finding already tells is not repeated.

**Sentences.** `quality::describe` writes the sentence of every kind of 1.x from the stored fields, also for the kinds that
the engine does not produce yet. 696 samples, written by the 1.x function, are kept in `migration/findings/wording.json`.

**New checks.**

- A text that its design cuts keeps the whole text and the way it was cut (`CutText`), so that a heading, an opener, a
  running head or a box can tell what is lost.
- A run of glyphs keeps the first face that its text asked for. The characters that this face lacks are told once for each
  paragraph, and once for each face in the book.
- Unknown macros, MathML that a formula cannot use and formulas without speech.
- Arabic vowel marks that meet the ink of the line above.

**Differences from 1.x.** Each one gives the reader more accurate information.

- 1.x lays out each chapter by itself in its command, so the page in its sentences is that of the chapter. The native
  sentence has the page of the book.
- When a face lacks a character the native engine draws it with another registered family, and the finding names that
  family. 1.x says that the reader will see an empty box.
- Vowel marks are compared by the outline of each glyph at the place where it is printed. 1.x compares profiles of whole
  words, and in justified lines some of them are not where the words are painted. In the Arabian Nights of the public
  books, the page that only the native engine reports shows the two marks touching; the page seen that only 1.x reports
  shows a clear space.
- A poem ends the sentence before it. A verse has no full stop, and each one gave a false finding of an interrupted
  paragraph.

**Performance.** A tree is built only for pages with something to report, and not for the whole book.

**Evidence.** `check --report-format github` gives the same report as 1.x in seven public books, but for the page in the
sentences. `tests/findings.rs` and `tests/quality.rs`. Issues #2702 and #2703.

## 371. Several workers set the paragraphs of a book

**Context.** In a book of 2,700 pages, setting the paragraphs took three quarters of the time of a first composition, on one
core. Most books are one or two long chapters, so the chapters cannot be shared out.

**Decision.** The walk over the blocks gives each paragraph its style and its width, and that takes about a hundredth of
the time. A paragraph, list item, poem or note whose lines the walk does not look at is left empty and goes to a crew of
workers. The walk puts the lines in place when it ends. Each worker has its own caches and shares the fonts and the
dictionaries. `EngineOptions::threads` is the number of workers. Zero, the default, follows `set_worker_limit`, a
limit for the whole process: the cores of the machine up to eight unless the host sets another. The command has
`--threads N|auto`. The threads start when 24,000 units of text wait for them, so a short
document does not pay for them, and they end with the walk. WebAssembly has one.

**Same result.** What the crew sets depends only on the text, the style and the width. When a paragraph has something to
report (a missing character, another face, a formula in error, no line at all) or a worker fails, the walk is made again by one worker,
which finds the paragraphs already set and tells the findings and the errors in their order.

**Not in the crew.** Text in boxes, frames and composed pages, headings, listings and tables: the walk measures them at
once. The attempts of the balancing to set a paragraph with another number of lines depend on the pages.

**Measurements.** Time of the whole layout in milliseconds, release build, ten cores, idle machine:

| Book | Pages | 1 worker | 2 | 4 | 8 |
| --- | --- | --- | --- | --- | --- |
| Señales | 56 | 44 | 34 | 29 | 29 |
| Don Quijote | 142 | 127 | 87 | 61 | 55 |
| Paradise Lost, notes numbered by page | 17 chapters | 419 | 262 | 177 | 149 |
| Alf layla, Arabic with vowel marks | 2,700 | 3,810 | | 1,710 | 1,436 |

Memory at its highest grows by 5 to 10 %.

**Evidence.** `tests/workers.rs` compares the pages, the tree and the findings of one worker and of five. The report of `check`
and the PDF of the eleven public books are the same, byte for byte, with one worker and with eight. Issue #2705.

## 372. A PDF keeps the picture files of a book, and streams are compressed by several workers

**Context.** The PDF writer decoded every picture, turned it to RGB and deflated it again. The PDF of a public book of 142 pages
took 8.3 s and 70 MB, against 2.5 s and 21 MB in 1.x.

**Pictures.** A JPEG with one or three components of eight bits goes into the file as a `DCTDecode` stream. The data of a PNG
without transparency or interlacing goes in as a `FlateDecode` stream with its predictor, in grey, RGB or with its palette.
The headers, the end of a JPEG and the checksums of a PNG are read first. A file that is unusual or damaged goes to the decoder, which
gives the error. A decoded picture that is all grey is stored in one channel. Press separation, greyscale output of a
colour picture, stencils and pictures with transparency keep the old path. Bitmaps inside a drawing follow the same rules.

**Compression.** The PDF file and the ZIP container collect up to 16 MB of streams or members, compress them on several
workers and write them in the order in which they were asked for. With less than 256 KB one worker does it. The bytes are the same with any number
of workers. The match finder compares eight bytes at a time and finds the same matches as before, so the
compressed bytes have not changed either. It is about 18 % faster.

**Measurements.** Time of the writer in milliseconds, ten cores, and size of the file:

| Book | Before | After | Size before | Size after | 1.x |
| --- | --- | --- | --- | --- | --- |
| Don Quijote, PDF | 8,291 | 136 | 70.3 MB | 21.2 MB | 21.1 MB |
| Alf layla, 2,700 pages, PDF | 26,712 | 1,355 | 185.1 MB | 49.7 MB | |
| Física, PDF | 1,570 | 292 | 19.0 MB | 10.5 MB | |
| Don Quijote, fixed EPUB | 1,357 | 444 | 25.4 MB | 25.4 MB | 22.9 MB |
| Alf layla, fixed EPUB | 26,676 | 5,770 | 186.8 MB | 186.8 MB | |

**Evidence.** The 142 pages of Don Quijote, drawn by Poppler from the old file and from the new one, have the same pixels. The 144
pictures with a palette of another book come out of its PDF as they are in the bundle. veraPDF accepts the files as PDF/A-1a,
1b, 2u and PDF/UA-1. Eleven formats of four books are the same, byte for byte, with one worker and with eight. Issue #2706.

ADR 374 does the same for the pictures of a fixed EPUB.

## 373. Findings about comics, exercises, marks and the places of a page

**Context.** ADR 370 has one list of findings, in the names and words of 1.x. Some fifty kinds had no source in the native
composition: faults in comic scripts, in exercises, in marks that nothing reads, and notes about where the pages put an object or
a title.

**Decision.** Each kind comes from the stage that knows it, and is read when somebody asks for the list. The composition keeps only what
the pages do not show afterwards: the scale of a figure made smaller, the object that found no room, and the design element that
takes the column of its title. All the rest is worked out from the document, the settings and the finished pages, so composing
costs the same.

- `quality/comics.rs`, `exercises.rs`, `marks.rs`, `typed.rs` and `names.rs` read the text and the resources.
- `quality/spacing.rs`, `interlinear.rs` and `openings.rs` read the pages.
- `quality/overlays.rs` finds where the responses of an exercise go on a composed page. `:::exercise{overlay}` prints nothing.
  Its controls are in the fixed pages of a course, turned with their frame. A reflowable course leaves the exercise out.
- `Snapshot::heading_cuts` tells which titles go on past the foot of their page. It is a query apart and not a finding, as in 1.x.

**Evidence.** `migration/findings/samples.json` has the findings of 1.x for 112 short chapters, and `books.json` those of 41
small books with their page and words. `tests/samples_of_findings.rs` and `tests/books_of_findings.rs` compare both.

**Differences from 1.x, on purpose.**

- `citationsUnavailable` does not occur: the engine formats citations itself.
- Two equal findings about one place are told once. The order of the findings of one place can differ.
- A glossary entry defined again in a later chapter has a place in the text.
- After the words "unreadable" the message of a wrong YAML or JSON is that of the native reader.
- An exercise type called `constructor`, or like another property of a JavaScript object, is unknown.
- A word search whose words have no place is reported. 1.x stops with an error.
- A hidden title gives no finding about its leading. 1.x reports a gap of -1.
- A box that 1.x leaves out, because a section without a side column follows it, gets a page here.
- `frame-overflow` is an extra diagnostic of the engine. It is not given with `floatShrunk`, which tells the same.
- An exercise without an answer, laid over a page, has its page. 1.x gives none.
- The turn of a region on the screen is around the corner of its box. 1.x moves it by the place of the box as well.

**Not done.** Texts and labels that run over their frame, cropped floats, formulas in
MathML, and the findings of the exports: missing pictures and the fonts of drawings. Issue #2702.

## 374. The pages of a fixed book share their pictures and say each letter in few characters

**Context.** Each page of a fixed EPUB was a drawing in a file of its own. A drawing shown as a picture cannot show other
files, so it carried its bitmaps in base 64, again on each page. Most of the time went to compressing: a page of vocalised Arabic had
160 KB of text, and four fifths of what was left after the compression were the outlines of its letters.

**Pictures.** A page with bitmaps carries its drawing in the XHTML, and the drawing shows files of `images/`. The manifest gives
that page the property `svg`. A page without bitmaps keeps its drawing in `art/`. The name of a file comes from its content, so
it does not depend on the order in which the pages are written. The fixed pages of a course work in the same way.

**Letters.** `publication/svg/letter.rs` writes an outline with relative coordinates and the short commands of SVG. The points are
the same. A run of letters is a group with the size and the turn, and each letter has only its distance in design units, to
a thousandth. This is for every SVG of the engine, also inside HTML.

**Workers.** Several workers write the pages or chapters of an EPUB, sixteen for each worker at a time, and the book takes them in
their order. The bytes are the same with any number of workers.

**Measurements.** Release build, ten cores. The time is that of the writer, in milliseconds:

| Book | Before | After | Size before | Size after |
| --- | --- | --- | --- | --- |
| Don Quijote, fixed EPUB | 503 | 173 | 25.4 MB | 23.3 MB |
| Deep sky, fixed EPUB | 454 | 262 | 15.2 MB | 13.2 MB |
| Alf layla, 2,700 pages, fixed EPUB | 5,444 | 2,057 | 186.8 MB | 117.1 MB |
| Alf layla, fixed HTML | 1,540 | 1,084 | 430.9 MB | 238.2 MB |

**Evidence.** EPUBCheck accepts the books. Chrome draws the pages with pictures, and the new outlines, with the same pixels as
before. The distances in design units change about 800 of the 17 million colour values of a page, nearly all by one or two
levels out of 255. Issue #2706.

**Not done.** HTML and the fixed pages of a course are written by one worker. The text of a fixed page is still drawn as outlines, with a
transparent copy to read and select. 1.x uses the fonts. Decision 419 changes this for Chinese and Japanese.

## 375. One diagram is drawn by composing a page of its own

**Decision.** `Document::diagrams` lists the diagrams of a book, the fences in reading order and then the resources
that no fence stands for. `Engine::draw_diagram` draws one of them, or a `DiagramSource` from outside a book, at the
size that the pages would give it. It composes the settings and faces of the book with one resource on one page: as wide
as the room of the diagram and as high as the text block, so that the rule that fits a figure to its page applies too.
The scale, the findings and the nodes are read from that composition. There is no second path that estimates them.

`Engine::diagram_sheet` puts the drawing that was made on a page of its size, as a vector picture, for the PDF and
raster writers. `DiagramDrawing::to_svg` writes it as an SVG file with its faces.

`postext-native diagram` is the command of 1.x on top of these calls: files in the four languages, stdin, a fence by
name or number, or all of them, with the same report.

**Checks.** The two test files of the 1.x command pass against the native executable (12 tests). The 419 stored sources
were drawn by both commands in four ways: for a column, for the text block at their own size, for 45 % of the column and
for 30 mm. The size, scale, strokes, words and nodes of 417 are the same in each. The digest of the drawing, which
covers every coordinate, is the same in 399 of 419 for the column. A run with the 419 takes 0.23 s; 1.x needs about
0.3 s to start and draw five.

**Differences from 1.x.**

- Two sources (`s119`, `s227`) are drawn. 1.x computes `NaN` for their height and prints an empty box. In a third
  (`s255`) one word has a `NaN` position in 1.x.
- Five descriptions of charts with hours have the dates in the words of the engine, not in those of the host.
- Coordinates differ by 0.01 units at most in the other digests.
- A warning that a source gives twice with the same words is told once, as in the check of a book.
- `--width` with a length in pixels is no wider than the column, as a length in millimetres is.
- The PDF has the drawing at its exact size. 1.x lays the source out again on the cropped page and reduces it a little.
- WebP pictures have no loss, as in the other native commands, so `--quality` only applies to JPEG.
- `--strict` looks at the diagrams and their settings, not at faces that are missing. Issue #2703.

## 376. A proof of every version, and the fonts of the system

`conditions.review` keeps the text of every version and marks it, as in 1.x. The rewrite that already projects the
active version writes the marks: a box line around a block, and a chip and a mark around a phrase. The parser and the
layout then read ordinary Markdown, and offsets go back to the author's text through the same map. The styles of the
marks join the settings of the composition only, so the book's own settings do not show them. The cases of 1.x are
stored in `migration/review`, and 2,000 random texts gave the same result in both engines.

Phrases with a condition may run over the end of a line, in a proof and in an ordinary version. Reading them line by
line was a difference from 1.x, and is corrected.

`Document::font_families` lists the families that a book can ask for without composing it. With `--system-fonts` the
native command reads the name table of each installed file once, and whole files only for those families. A machine can
hold hundreds of megabytes of fonts; registering all of them would also change the characters that a fallback finds.
Collections (`.ttc`) are not read, as in 1.x. A damaged file of the system is left out, while one in `--font-dir` stops
the run, because the user named that folder.

`build` refuses `--review-conditions`: a proof is not a delivery, and 1.x offers it for `pdf` and `html` only.

## 377. The conditions of the text are checked by the reader that applies them

The faults of conditions, variables and references are noted by the same functions that choose the text of a version:
a scope with a log records what it cannot resolve, and an ordinary scope records nothing. A second scanner would have to
agree with the first about fences, code, nesting and inline marks. The stored cases compare the text and the faults of
both modes with 1.x.

`Document::condition_notices` needs no composition, so `check --all-variants` composes the book once and reads the text
once for each version. A document with no mark of a condition, a variable or a reference is not read at all.

Two reports differ from 1.x on purpose. `unknownConfigValue` and `pdfConformanceConflict` name the setting, its value and
what applies in its place; the 1.x command prints `Warning "unknownConfigValue"` once for all of them. References that
name nothing are told once, as `unknownResourceId`.

Of 4,000 random settings, 20 differ: they write `axes`, `active` or `variants` as lists, which no manifest accepts.

## 378. The network is used only when a run asks for it

Status: replaced by [423](#423-the-native-command-downloads-the-fonts-of-a-book) for the default of the command.

`postext::FontCache` reads the folder where the 1.x command keeps downloaded families, with the same names and the same
`meta.json`. Every native command registers from it the faces that the book asks for. With the `download` feature it
also fetches families from Google Fonts and Fontsource. The engine crate has no network code.

1.x downloads a missing family in the middle of any command unless it is told `--offline`. The native command downloads
only in `fonts` and with `--no-offline`, so a build that worked without the network does not start to depend on it. A
failed download stops the run, because the run asked for it. In 1.x it is a warning, and the book is set in another face.

1.x foresees the weights of each family with a list of rules per setting. The engine takes the families that the book
names and every weight that its settings name, upright and italic, and `font_weights` returns them. Each cut is answered
by the face that CSS matching takes among those that the family ships, so the pages do not depend on what other books
left in the cache. This can download a face that no line uses. It cannot miss one that a line needs.

`postext fonts` of 1.x writes to `<cache>/<family>`, while its other commands read `<cache>/fonts/<family>`, so they never
find what it fetched. The native command writes where both read.

The variable fonts that 1.x fetches for `fontVariations` are not fetched, since that setting has no native effect yet.

## 379. Readers answer the exercises of an HTML page and an EPUB

Status: accepted (2026-12-25), #2703.

In 1.x the exercises of a book can be answered in its HTML page and its
EPUB. The native outputs printed them only, and kept the controls for SCORM.

- The controls of the reader moved out of the course module
  (`reader/controls.rs`), so the four HTML and EPUB outputs, and the two
  layouts of a course, share them. They no longer need the feature `course`.
- The script is one resource. A page or a book of its own takes the script
  of a course without the part that looks for a player, and offers
  `window.PostextExercises`, as 1.x does. The engine writes it and never
  runs it.
- The records of the exercises stand beside each chapter of a page, and in
  each file of an EPUB that has them. Only those files declare `scripted`.
  A book without exercises, or with `interactive: false`, gets no script.
- A control lies on the box that print has for the answer. `Snapshot::fields`
  now reads that box, where it divided the line of a true or false statement
  in halves, and tells the size of its text.
- A reflowable page writes the label of an option once. It was written as a
  control and again as print, in courses too.
- Fixed HTML scales its sheets to a narrow window, which 1.x does not do. A
  few lines after the script keep the controls on the sheet.

With `keys: omit` no output has an answer, and a test looks for them.

## 380. One HTML page with every version, and the answers in a file

Status: accepted (2026-12-25), #2703.

`HtmlVersion::publish` is the page of `html --switcher` in 1.x. It takes
the snapshots of the versions, so a host can compose them as it likes.

- The words of the bar come from 1.x (`migration/version-words.mjs`).
- The script is that of 1.x, but changes the navigation with the pages,
  since a native page has the contents of the book above them. It also works
  in a reflowable page, which 1.x does not have. There the place of the
  reader is a block, not a page.
- Each font has one rule. If the other rules differ, each version brings
  its own inside its template.
- A picture in several versions is written once, as in 1.x, and one that
  only a single version has stays where it is. The mark goes after the
  address of any kind, so `Publication::detach` can move the pictures to a
  folder afterwards.
- Glyph outlines are shared inside a version and not between them. A page
  with three versions of a small book has 1.5 MB, and 4.0 MB in 1.x.

`Snapshot::answer_key` is `exerciseAnswerKey` of 1.x, with equal content.
With `--all-variants` each version writes its own file, where 1.x writes the
same one again.

## 381. A page in the colours of its print, and pages painted together

Status: accepted (2026-12-25), #2703.

`ExportOptions::print_preview` is `--print-preview` of 1.x: the colours go
through a table of the output profile, and rich black covers the black
areas that hold a square of the smallest side.

- 1.x looks for large areas by sampling the canvas. Here `PrintProof` finds
  the union of all the black squares in two passes over the pixels, and a
  test compares it with that definition.
- A region is painted with as much margin as the side of the square, then
  cropped. It is equal to the same part of the whole page.
- SVG keeps the colours of the document, so asking for a preview of an SVG
  is a usage error.
- `images` gives each worker its own `Rasterizer`. The files are the same
  with one worker or several. A book of 24 pages at 100 dpi goes from
  1.74 s to 0.26 s with 8.

## 382. The pictures of an EPUB written again, and its weight

Status: accepted (2026-12-25), #2703.

`epubGeneration.images` and `epubGeneration.delivery` have the meaning they
have in 1.x, for both kinds of EPUB. `Publication::weight` is the report,
and `to_json` gives it the names of 1.x.

- A picture is written once, when the first page shows it. Several workers
  write pages, so several pictures are written at the same time. The names
  in the package come from the new bytes, and the file does not depend on
  the order of the pages.
- `jpeg-encoder` is a new dependency of the `raster` feature, without any of
  its own. The encoder of `image` keeps all the colour and has fixed
  tables. The pictures of three books weigh between 3 % less and 6 % more
  than those of Skia at the same quality, without the cover.
- There is no WebP encoder with loss in Rust that fits here. An opaque WebP
  is written without loss or as JPEG, whichever weighs less.
- The profile of the colours goes with the picture, where 1.x converts it
  to sRGB. A picture that moves, or one in press inks, is not touched. 1.x
  keeps the first frame of it.
- With 26 pictures to reduce, don-quijote takes 1.2 s fixed and 0.4 s
  reflowable. 1.x takes 1.6 s and 1.1 s.

## 383. The MathML of formulas in a PDF

Status: accepted (2026-12-25), #2703.

`pdfGeneration.formulaMathML` works as in 1.x: a PDF/UA-2 file carries each
formula as an associated file or as elements of the structure tree. PDF/A-4
takes no such file, so there the choice is elements or nothing.

- The elements come from the parsed formula, not from its markup, so there
  is no second reader of MathML. A formula with an error has only its
  description.
- A PDF/A-4f file always has its list of embedded files, even an empty one.
  1.x leaves it out when nothing is attached, and veraPDF rejects the file.
- In the native command, `--pdfa`, `--pdfua` and `--formula-mathml` are
  written over the settings before the notices are computed. Before, the
  notices looked at the settings of the book and could be wrong for the run.

veraPDF accepts the twelve combinations of the four modes with PDF/UA-2
alone, with PDF/A-4 and with PDF/A-4f.

## 384. Every version of a book in one IDML, and the last options of the command

Status: accepted (2026-12-25), #2703.

`idml --conditions all` is the default, as in 1.x. Conditional text becomes
InDesign conditions with one set per version, and document variables become
text variables. The names, colours and sets are those of 1.x.

- Every version is projected as plain text and composed once. `versions`
  keeps the source range of each conditional part, and the writer finds the
  parts again by the source positions of the glyphs. 160 stored cases of 1.x
  give the same text, ranges and variables.
- A paragraph whose whole text is conditional ends under its conditions, so
  hiding it leaves no empty line. If its end carries a frame break, the end
  stays visible and the text after it keeps its frame. 1.x does the same.
- The bullet of a hidden list item and a hidden formula are hidden too. 1.x
  leaves both visible.
- `html --mode multi` sets the pages in rows as wide as the window. 1.x puts
  each chapter in one row without end.
- `diff --comment` writes to GitLab, Bitbucket and Azure DevOps with the
  markers of 1.x, so either program edits the note of the other. The token
  goes only to the host of the request, and redirects are not followed.
- `pdf --validate` is left out. It starts an external program.

## 385. Comics in HTML, EPUB, Word and InDesign

Status: accepted (2026-12-25), #2587.

Every output except PDF, SVG, images and editable Word refused a book with
comic pages. The others now write it from the same placed sheet.

- In the text of a book, each panel is its picture cut to its outline, with
  its words below: the name of the speaker, captions, and sounds in italics.
  A spread is one comic, with a panel across the spine whole.
- A fixed page keeps its drawing and has the words over it in reading order.
  An EPUB also has `regions.xhtml` with the panels and balloons as areas in
  percent of the page. A panel across the spine has an area on both pages.
  The pages turn in the direction of most of the comics.
- 1.x writes no comics in facsimile Word or IDML. Here a panel without
  slants or mirroring is a cropped picture, and any other is an SVG with its
  cut. Balloons are shapes under a frame with their words, one paragraph per
  balloon with forced breaks.
- Word has neither the lean nor the halo of a sound. IDML has the halo and
  no lean.
- The panel view of Kindle (`kindlePanelView`) was not written here. ADR 444 adds it.
- The Markdown of text panels came later (ADR 386).

## 386. The Markdown of the text panels of comics

Status: accepted (2026-12-25), #2587.

A `::panel{text}` holds ordinary Markdown. Its blocks follow the comic in the
document, and each panel is a frame of a page template made for that comic.
The fitting, notes, pictures and boxes of composed pages work there unchanged.

- A comic ends at its first bare `:::`, so no container can close within a
  panel. The fence lines in the text of a panel are read as blank, as in 1.x.
- Text without a box follows the slants of its cell. In the middle or at the
  foot, the height of the text decides which part of the slant it meets, so
  the place is found by bisection as in 1.x. A box with straight sides gets
  the largest upright area within the cell.
- The text of a strip is set when the strip is measured and moves with it.
- A panel without a cell leaves its text to the flow after the comic. So does
  a strip within a box.
- Text that does not fit gives `comicPanelFrame` with the reason
  `textOverflow` and the excess in millimetres.
- A reader without fixed pages has the text once, after the panels. Editable
  Word keeps a comic as source, which already has the text of its panels.
- A strip in a box has a line of space after it. It had none before, with or
  without text panels.

29 stored cases give the same lines, boxes and columns as 1.x: 24 with text
panels and 5 plain strips.

## 387. The labels of a figure on its picture

Status: accepted (2026-12-25), #2709.

A `:::figure` can write words at the points of its picture, with `::label`
lines or `:::label` fences. They take no room, so they are set once a page is
final, on the last bounds of the picture. `Image::labels` holds them on axes
with their origin at the top left corner of the visible picture.

- The search for a size follows 1.x: the widest word gives a first guess, and
  six steps go down to `minScale`. A word that is still too wide is divided
  with a hyphen.
- Leaders are shapes painted below every label. A plate, a halo and the words
  follow, one label after another.
- A label that names no point of the picture, or any label of a video, is not
  drawn. The description of the picture then names its words.
- PDF has a `Div` beside the figure with a paragraph for each label, or a
  list for the key of a map. A book for readers has a drawing over the
  picture and a hidden list with the same words. 1.x leaves labels with
  symbols, marks or columns out of that drawing; the outlines here have no
  such limit. A fixed page has the words over its drawing as text.
- Facsimile Word has shapes and a text box for each line. The halo is not
  written, for Word paints an outline over the letters. Flowing Word has a
  paragraph under the picture, and its changes return to the Markdown. IDML
  has a frame for each label. 1.x writes no labels in facsimile Word or IDML.
- `Target::Label` answers for a point on a label, with its words as source.
- The four findings about labels, missing glyphs, preflight and contrast read
  them. Findings have the place of the label in the source, which 1.x leaves
  out for `anchorUnlabelled` and `glyphFallbackAt`.
- A `:ref` to a heading prints its number or its page. 1.x prints a question
  mark. References to pages in a label count for the passes of a book.

A picture narrower than its measure stood on the wrong side of the pages of
a book that runs from right to left. It now follows the side of the page, as
in 1.x.

38 stored cases of labels and 19 of narrow pictures give the same lines,
plates, halos and leaders as 1.x.

## 388. The tests of the 1.x command run on the native one

Status: accepted (2026-12-25), #2710.

`rust/migration/command-suite.sh` runs every test of `packages/postext-cli`
that takes `POSTEXT_BIN` on the native command. 33 tests failed at first. The
command changed until 6 were left, and each of those is named here.

- The help comes from `help.json`, which `rust/migration/cli-help.ts` writes
  from the tables of the 1.x command, so both print the same words.
- `--watch` keeps the session of the last build. When only Markdown files are
  others since, their differences go in as edits of that session, and a page
  that is equal to its last self keeps its image. Any other change starts
  again. A round that fails keeps nothing.
- `info` lists a family that no font has as `fallback`. `font="…"` names a
  family only inside braces.
- `conditionNeverMet` reads the attributes of fences and headings from the
  parsed chapters. It is told for a whole book only.
- A selection without the first chapter keeps the identifier that the front
  matter of that chapter gives. Numbers in front matter are words, so
  `isbn: 9780306406157` is an ISBN.
- An IDML package takes the TIFF or PDF original of a picture from its
  resolved resource.

Four tests wait for work of their own: a Word file that lost its export map,
a book that continues a longer one (done in 389), the log of the changes to a composed page
and the remedies for a frame that is too small. Two tests of `--switcher`
look for the markup of the 1.x writer: a `<span>` for each word, and the name
of the resource in that of its file. The native page has other markup for
the same versions, and shares its files too.

Two differences stay. The native command has no `--validate`, because it starts no other program. Its use of the network is now that of 1.x (ADR 423). The four
tests that waited for other work pass since ADR 389, 390 and 393: 114 of 116 pass, and the two that fail read the markup of `--switcher`.

## 389. A book may go on from a longer one

Status: accepted (2026-12-25), #2711.

A `preset.json` may say in `start` what comes before its first page. The
document keeps that as `BookStart`, and its styles carry it, so every backend
reads one value.

- `PageStyle::recto` and `PageStyle::leaf` count the pages before the first
  one. No other code works out the side of a page from its index.
- The index of a page still begins at 0 in the snapshot. Only its label, its
  side and its leaf go on from the longer book. A preflight issue therefore
  names the page of this document, and `page_offset` stays a choice of the
  host.
- Headings, resources, statements, exercises, notes and lines count on from
  the start. A resource that the longer book has numbered already keeps its
  number, is a target of references, and does not float again.
- The part in force gives its palette and its style to the first chapters.
- A selection without the first chapter drops the start, because the pages
  before it are others.
- `{bookTotalPages}` adds the pages before.

IDML keeps the side of the first page, where 1.x always begins on a recto.
The `NUMPAGES` field of Word counts only the pages of its own file.

36 differential cases compare the start with 1.x. Four sample books laid out
from a start have the same number of pages in both engines.

## 390. What a composed page changed, and what a frame still needs

Status: accepted (2026-12-25), #2712.

A sheet keeps a log of what its fit did: frames that grew, gave way or moved
and what moved them, smaller pictures and text, overflow, continuation, ink
under another frame or past the trim. The log compares the boxes of the page
with a second solution of the template that takes the heights it writes, so the
fit itself carries no bookkeeping. `Snapshot::reflow` adds what only the
finished pages show.

A frame that stays short also keeps the steps that were tried and the changes
that would make it fit. Each change is tried on the page before it is offered:
the sheet is laid out again with the stories and the settings that it had
before the fit. This runs only for sheets with overflow, and costs 0.1 to 4 ms
for each. A page that is edited in place never overflows (it takes the whole
path instead), so its findings are complete too.

The comparison with 1.x found these faults of the native fit, now corrected:

- a chain whose text ends before its last frame kept the smallest size that was
  tried, instead of the largest that fits;
- a frame of a chain with a height of its content had no height, and the last
  frame did not grow up to its `maxHeight`;
- a pinned frame grew;
- the modules of one track gave one notice for each grid that was cut, not one
  for the track;
- the document tree wrote the boxes of scaled frames at their final size, and
  left out `declaredRect`.

Of 2,285 pages, 2,283 give the same log and 343 of 347 overset frames the same
finding. The rest is deliberate:

- 1.x measures a justified line at its natural width to find ink that is
  covered. We measure the width that is painted (2 pages);
- an empty frame that a neighbour cut lists the steps that its group took. 1.x
  lists none of them (1);
- a frame that sets off a change in a group is tried with the same change in
  the settings, and not only in that frame, so the size that is offered is the
  one that the author gets (1).

In a stack, 1.x gives no height to a frame that goes on with the text of
another frame of the same stack, and cuts all of it. Here it gets the height of
the text that is left.

## 391. The tree of a composed page describes its frames in their own coordinates

Status: accepted (2026-12-25), #2715. The counts are of that day. ADR 454 has later ones.

1.x writes the text of a frame at the size of its content and lets the frame
scale and turn it. `Snapshot::document_tree` now does the same: `Sheet` carries
the frame that it writes, and boxes, lines and overlays go through its axes. A
frame says what it takes from its neighbours (`push`), whether it stands empty
(`collapsed`), what it repeats, and the box that its template gave it. The
other half of a spread writes its share as `facingBlocks`.

`migration/tree/composed-cases.mjs` collects the composed pages of all the
comparisons: 2,285 cases. `reference.mjs`, `examples/document_tree.rs` and
`compare.py` do the rest. 517 trees were equal before this work, and 1,980 are
now. 60 of them are stored with their case for `tests/document_tree.rs`.

The comparison found three faults of layout, now corrected:

- the mark of continuation of a frame with columns stood in one column, and not
  across the frame;
- a part in a list of contents, and the parts without a page of their own, were
  not in the tree, so its readers did not draw them;
- a frame whose whole story goes to another page was not marked as empty.

What is still different, and why:

- a notice for a character that no font of the book has, which only the native
  engine knows (153 pages), and the faces it chooses for it;
- the pieces of a line of Chinese or Japanese, and the levels of a line with
  two directions, which are cut in other places with the same result;
- tracking of a narrow justified line (ADR 313), the steps of ADR 390, and
  `vertical-lr`, which 1.x ignores;
- the page number in a mark on the half that crosses the fold: 1.x keeps the one
  that it guessed before the pages were counted;
- the name of a box in a frame that opens with an empty one, and the number of
  a block after a list of contents. They only say which parts belong together;
- `declaredRect` in a grid with a limited height: 1.x gives the place after the
  limit, and we give the one of the template;
- repeated names of anchors: only the first is a destination.

## 392. A story of a frame can hold pictures and boxes and still be fitted

Status: accepted (2026-12-25), #2716. ADR 457 replaces what it says about groups of columns between frames of different width.

A frame tried other sizes only when its story was text. A picture, a table or
a box kept the width at which it was measured, so the frame overflowed or its
content did not fill it. Now each trial goes through the manuscript of the page
again for what is not text (`layout/flow/fixed/remake.rs`), from the state that
the page had where it opens (`Opening`), and puts the new content in the place
of the old one. The lines of paragraphs still come from their shaped text. A
page that holds only text keeps no such state and its trials cost what they
did.

Pictures get smaller before the text, also in a story that goes through linked
frames, where all of them share one scale (`fit::Sizes`). A picture keeps the
size on the page that it was given while smaller text is tried. The changes
that are offered for a short frame are tried in the same way.

`:::columns` works in a frame. A group is divided between two frames whose lines
are equally long, and the least lines of a paragraph are now counted in the part
that each frame has, as 1.x does. This also holds for groups in ordinary pages.

Two faults were found on the way. In a book that is read from the right, every
group of columns was printed upside down: the field that puts the first column
on the right was also the one that turns a box over. And the mark of
continuation had been moved to the wrong side of such a page by the work of ADR
391: the tree wrote the start of its lines from the other side. Both are
corrected, and `xOffset` is now counted on the axes of the page.

`migration/composed/mixedfit.mjs` has 248 pages: 12 kinds of story in 20 frames,
and more for columns. 161 trees are equal, and 24 of them are stored for
`tests/document_tree.rs`. The others differ in this:

- 1.x says that it made pictures smaller (`imageScale`, and the step) in frames
  that hold only tables, or pictures inside a box. Their size is the same in
  both engines;
- listings, because the comparison has no font of fixed width;
- the source of a frame that holds part of a group. 1.x ends it at the fence;
- a space at the end of the first line of a title;
- 1.x never ends a frame right after a group of columns, because it takes the
  closing fence for a part of the group. It shrinks the text of the next page
  instead. We end it there;
- 1.x divides a group between frames of different width. We move the whole
  group to the next frame. Boxes are in decision 454.

## 393. Write a lost export map again from the book

Status: accepted (2026-12-25), #2713 and #2717.

Google Docs drops the custom XML parts of a Word file, and the export map with
them. It keeps the custom properties and the names of the bookmarks. The writer
is deterministic, so `WordDocument::recover` exports the book again in memory,
with the chapters and the design that the properties name, and reads the map of
that export. `map_lost` tells such a file from one that never had a map.

When the digests say that the book stands as it did, the names are taken as they
are. Otherwise the passages are matched by their text, in order and chapter by
chapter. What has no partner is left alone and counted in the notes
(`RecoveryNote`). A passage whose bookmark is gone is looked for in its place,
between the neighbours that kept theirs. This is also done for files that have
their map.

An editor writes each style on the runs and types out capitals. So the export
made in memory also says how each character looked, and only the difference with
that look is an edit (`read/settle.rs`).

The two engines divide a book into passages in their own way. The files of the
native writer now say `postext-native-word-…` in `postext.version`. 1.x and we
both compare that name, and match by text when it is another. In a file of the
other writer, a space for a line break, the case of a whole passage and a mark
on every character of it are taken for its style. A change like that made by the
editor is then lost, and the notes say that another version wrote the file.

The import does not delete a passage that is gone nor insert a paragraph typed
between two others. It reports them (#2719).

The writer gave a false address to characters that the source writes otherwise,
as `\` at a line break, `:tab`, or a quote that the typography turned. The
import refused those files. They are atoms now, which stand for all that the
author wrote (`map::Fragment::written`).

All 248 sample books come back without an edit, formatted and semantic, as
written and as Google Docs saves them. 247 files of 1.x come back with their own
map. Without it, 205 of them do. In the others the native writer still prints
Markdown where 1.x sets content, exercises above all (#2718). Until that is done
the edits of such a file have to be looked at before they are applied.

## 394. Word gets the containers of a book as containers

Status: accepted (2026-12-25), #2718.

The Word writer printed the source of whatever it had no form for. The fences of
`:::paragraphs`, `:::columns`, `:::part` and of any other scope came out as
Markdown between the paragraphs. Now each scope is a content control around its
blocks, tagged `ptx:<name>`, and its fences are never text (`flow/group.rs`).

- `:::paragraphs` gives its style to the paragraphs in it, as a Word style of
  the same name. A box inside it starts afresh.
- `:::columns` in a box is a table of one row without borders, since Word sets
  columns only for a section. `breaks` says where each begins, or they share the
  blocks evenly.
- `:::part` prints its number and its title, each a passage of its own that can
  be edited. A part without a page prints nothing.
- `:::space` is an empty paragraph as tall as its lines. The data of `:::terms`
  and `:::references` is left out of view, with its source untouched.
- Labels, swatches, icons and callout numbers of code are set as what they show,
  in a character style or a colour (`objects.rs`), and stand for their source.

An attribute that is printed says the scope it belongs to in its role,
`attr:part:title`. An edit is applied only when the scope still has that name.

## 395. The lists of a book in Word are fields over what the outline lists

Status: accepted (2026-12-25), #2718.

A contents, an index, a bibliography and a glossary were laid out from the
composed pages, so the Word writer, which has no pages, could not ask for them.
What they list is now read from the outline alone (`layout/logical.rs`,
`layout/contents/logical.rs`), and the layout adds the pages to the same rows.
Both outputs therefore select, order and word the entries with one rule.

- `:::toc` is a `TOC` field. Each row links to a bookmark on its heading and has
  its page in a `PAGEREF` field, for Word to fill in. A list that Word could not
  make again without losing entries (figures of several types, or numbers that
  restart by chapter) is locked.
- `:::index` is an `INDEX` field, and each mark in the text an `XE` field.
- A bibliography and a glossary are generated paragraphs. Word can show them but
  an edit there has no place in the Markdown, and the import says so.
- A style that cites in notes, such as OSCOLA, writes Word footnotes. The
  footnote stands for the citation it came from.
- A heading style with its own columns or margins gives them to its section, as
  in 1.x. The measure of tables, figures, boxes and page numbers follows it.
- An equation that Word cannot set keeps its anchors, so that links to it work.

## 396. Exercises in Word are the printed exercises

Status: accepted (2026-12-26), #2718.

An exercise came out in Word as its Markdown, answers included, so a pupil's file
gave the answers away. The Word writer now sets the same parts as the page
(`Sheet::print`, `solution`, `summary`), so the two outputs cannot disagree about
what a pupil sees or about where the solutions go. `flow/exercises.rs` gives each
part a Word form.

- The sheet is asked for a flat form: one option on each line, words to mark as
  plain text, and letters for the second column of a match, which has no lines to
  tell the columns apart.
- Gaps are blanks in the text. A teacher's edition prints the answer in them.
  This holds inside lists, quotations and tables as well.
- Crosswords and word searches are tables, a match is a table of two columns, and
  room for an answer is a run of ruled paragraphs. 1.x refers the reader to the
  PDF for the grids.
- Text that stands in the source keeps its place there and can be edited. What
  the engine makes (numbers, word banks, letters, keys) is generated.
- An exercise is a `ptx:exercise` control and its solutions `ptx:solutions`.

A note defined inside an exercise was also printed in the body of the page by the
native layout. It is now printed only as a note, as in 1.x.

## 397. Composed pages in Word flow in their reading order

Status: accepted (2026-12-26), #2718.

Composed pages, modules, framed pages and comics came out in Word as their
directives. A Word page cannot hold frames that share text and stay editable, so
the Word file does not copy the geometry. It keeps the reading order, as 1.x does.

- Every page of a composed template is a section of its own. Its frames follow
  each other in the order the page reads them, a module is a box, and frames that
  stand side by side are a table without rules.
- The texts of a template around its frames (`layout/furniture/around.rs`) are
  read from the same description as the drawn page. A band behind the title is
  the ground of the title. Pictures of the page keep their place in the order.
- A template that hides its running heads gives an empty header or footer to its
  section.
- A comic page is a table with one cell for each panel. The words of balloons are
  paragraphs with their speaker, and can be edited. A strip with panels too narrow
  to read is divided into rows.

Rules for the look of every book came with it:

- In a right-to-left book Word reads `left` as the start side. Alignments are
  written through one function, tables read from right to left, and paragraphs
  outside them carry `bidi`.
- A heading that names a style has a Word style of its own, with its capitals,
  tracking and page break.
- Ink that would not be readable on the paper of the Word page takes the colour
  of the body text. The page draws a ground behind such text that Word lacks.
- The colour of the paper is the background of the Word document.
- A line break written in the Markdown is a line break in Word, with its place in
  the source.

## 398. The designs of headings and parts are bands, grounds and lines in Word

Status: accepted (2026-12-26), #2718.

A heading or a part with a design came out in Word as its title and its texts,
one under the other, without the colours that they are printed on. Some of them
were white, and could not be read. The Word file now draws the design, and all of
its words are still text.

- One description of the design (`layout/headings/story`) serves the readers and
  Word. It says which texts stand on which box, which texts share a line and what
  covers the page. Heights of texts are estimated there, without composing them.
- A box behind some texts is a table with one cell in its colour. A short figure
  at the side of the title has a cell of its own.
- A box or a picture that covers the page is drawn behind the text. The band at
  the foot of such a page is the running foot of its section.
- Texts at the same height are one paragraph with tab stops.
- A part is a page of its own. The text of its fence is set in the ink of the
  part, and so are the numbers of its lists. The colours of a part hold until the
  next one, as on the page.
- A picture as wide as the page that is cited inside a group follows the group.
  Word cannot leave the columns of a table.

Two errors were found on the way:

- Styles that differed only in the colours of a part had the same name. Word and
  LibreOffice take them for one style, and the last colour won. Every style now
  has a name of its own.
- `**Sagittarius A***` printed its asterisks in every output. The last asterisks
  of a run close it, as in 1.x, and the ones before them are text.

## 399. What the text sets by itself is set in Word, not left as source

Status: accepted (2026-12-26), #2718.

A table in Markdown, a picture, a diagram, a thematic break or a listing with
numbers reached Word as the characters of its source. They now have the form of
the page, and their words can still be edited.

- A listing is one paragraph. When its fence asks for a title, numbers,
  highlighted lines or callouts, each line is a paragraph and the numbers are
  marked as generated, so an edit never writes them into the code.
- Tables and pictures of the text take the path of the resources of the catalog.
  A cell that is not written as it reads stays as source, and so does a table
  whose cells hold the gaps of an exercise: a table would show the answers.
- Diagrams, and SVG drawings with text, are drawn with the faces of the book.
  `Manuscript::has_lettered_pictures` tells a host whether to load them. Without
  faces the file says so in its warnings. When an editor drops the review map, the
  book is written again without faces, with blank pictures for its diagrams, and
  the digest counts the pictures that the book asks for.
- A score is drawn when the host has engraved it.
- A stanza is one passage with a paragraph for each line, since only a paragraph
  can hang the end of a long line. A poem in pairs is one paragraph with a tab
  stop at the end of the block. Its width is estimated.
- The rule that sets a first paragraph flush is the one of the layout
  (`stands_flush`), so Word cannot disagree with the page. A hanging paragraph
  hangs in Word too: the engine counts its first line from the edge of the text,
  and Word from the edge of the other lines.
- Named character styles are character styles in Word. Every highlight has the
  one style `PostextMark`, by which a reader knows it, and its own colours on the
  run. Emphasis marks and the lines beside names and titles are those of Word.

One gap of the page was found on the way: a character style can name a highlighter
style (`characterStyles[].mark`), and the native engine ignored it. It now marks the
text on the page, in the readers and in Word.

## 400. Running heads of a Word file are placed from the design, not from its words

Status: accepted (2026-12-26), #2718.

A header or footer of the editable Word file is laid out from the boxes of the design on its sheet, with the same placement
code as the page. Each text is held by an indent or a tab stop at its own point, lines keep their heights, and the distance of
the part to the edge of the paper is that of its nearest line. A rule from side to side is the border of the line beside it, any
other rule along the lines is a paragraph of its own, and a rule down the page is a picture of its colour. Words over the text
area or beside it go in a frame at their place.

The width of the words is a guess from their letters. It only decides which texts share a tab stop. Measuring them would make
the structure of the file depend on the fonts of the host, and the map of a review is rebuilt without them.

1.x puts every text of a design on one line with three places (left, middle, right), keeps the margins halved as distances, and
sets the texts that hang low on the page in the header. The signatures of a certificate and the foot of a business letter stood
over the text. That is not kept.

The section in force follows 1.x and not the page: a named heading takes over the heads whatever its level. A page that Word
adds after a masthead then has the heads of the book.

## 401. A chapter style has catalogs of its own in Word, settled when the file is put together

Status: accepted (2026-12-26), #2718.

A chapter in a chapter style (`chapterStyles`) is written with its settings over those of the book. The writer changes its
catalogs of styles, boxes, lists and colours when such a chapter begins (`publication/word/dress.rs`), so no other code knows
which chapter it writes. The identifiers of the styles are the usual ones in every chapter.

When the file is put together, the style sheet of each chapter style is compared with that of the book. A style that says the same
is the one of the book. Any other, or one that stands on it, is added as `NormalCs1`, `Normal (Appendix)`, as in 1.x, and the
text, the notes and the running heads of those chapters name it. A paragraph without a style takes the one of the book in Word, so
it gets one there. The readers know a style by its identifier without that ending.

A box for the foot of the page (`placement: bottom`) is written after the story that it closes, as in 1.x: Word has no such place
in a flowing story. Its words keep their source.

Three things of the page are now in Word too: a picture in a box takes the width of the box, the title that a box begins with has no
space above, and the running heads of a section with several unnumbered chapters find the title of each page.

## 402. Outputs that write a formula again expand the macros of the book

Status: accepted (2026-12-26), #2718.

The page expanded `math.macros` and the outputs that rebuild a formula from its TeX did not: Word printed the source of every
formula with a macro, as 1.x does, JATS kept TeX that its readers cannot resolve, and Nemeth fell back to literary braille. They
expand the macros first now. The Markdown and the source side of a Word review keep them.

An edited formula comes back from Word with its macros expanded, since Office Math has no name for them.

## 403. The import of a Word file changes whole paragraphs of the source

Status: accepted (2026-12-26), #2719.

A review compared only the characters inside each bookmark. It now also reads which bookmarks and paragraphs the file holds
(`publication/word/read/review/{structure,passages,typed}.rs`), with the rules of 1.x:

- A passage without bookmark or without text goes with its lines. One whose text stands somewhere in the file word for word lost
  only its bookmark, and stays.
- A paragraph outside every bookmark goes beside the passage before it, or before the one that follows where a chapter starts. Its
  style or its list makes it a heading or an item. Text beside a bookmark in its paragraph is of that passage.
- Two passages in one paragraph are joined.
- A passage that stands in another order is told (`moved`) and its source stays, as in 1.x. So does a figure deleted whole
  (`resource-removed`) and a row of a resource (`table-row`).

These differ from 1.x, on purpose:

- Lines go only when no passage that the file still holds shares them. A note goes only when nothing calls it any more.
- A container goes with the last thing it held. In 1.x an empty box stays.
- A paragraph typed after a box goes after its closing fence, and one after a listing after its fence.
- A row deleted from a table written in Markdown goes. In 1.x its cells are emptied, or the row breaks.
- A row deleted from a resource is told. In 1.x its cells are emptied.
- A table made in Word is told once (`table-added`). In 1.x each cell becomes a paragraph.
- A join across something that is not text, such as a figure, is told (`joined`).
- The lines of a stanza that lost its first line, and the bookmark with it, are still that stanza. In 1.x they are new paragraphs.
- Emphasis marks left around nothing go with the text they marked. In 1.x they stay as `****`.
- In a file without its map, passages in a text box of which nothing came back stay: some editors drop the boxes.

A change that crosses marks, a link or a line end used to be rejected (`non-contiguous`). It now takes each piece of the source that
printed the text, as in 1.x (`review/cut.rs`): the marks between the pieces go when they pair up among themselves and stay
otherwise, and typed text goes to the place of the first piece. A note typed in Word brings its mark and its definition.

The writer now marks the grid of a puzzle, so it is not taken for a table made in Word.

## 404. Give a figure the place its author asks for

Status: accepted (2026-12-26), #2722.

Six settings of 1.x move a floated figure from the place the queue would give it. The native engine now reads all of them:
`placement.pin`, `placement.citingPage` with `layout.floatsAtCitingPage`, `layout.footFloatRow`,
`layout.alignFloatsAcrossColumns` and `layout.pullFloatsToCitation`, with `layout.maxTopFraction` as the limit of a head.

Two of them are decided inside one placement, by the pass that seats the objects (`layout/flow/floats/seats`):

- A pin keeps its figure, and those numbered after it, until its page. There the edge and the column it names come first, and the
  usual places after them. A pin whose page went by is forgotten.
- In a row at the foot, a figure goes to the foot of the next column before it goes over another one. It rises, or its neighbour
  does, until their words start level. A picture with a safe area is cropped toward the height of its neighbour.

The other three need a finished placement to know what to do. Each one is a proposal that the next placement carries, and is kept
only when it holds:

- A figure found past the page or the column that names it opens that page (`floats/asks.rs`), in at most three rounds. One whose
  citation then leaves the page is refused for good.
- White over or under a figure sets it level with those at the same edge of the other columns (`floats/pads.rs`). It is read
  again after the balance of the columns, since a figure can lose its neighbour.
- A figure that its page lacked at most four lines for comes back (`flow/pull.rs`). Paragraphs above the citation run a line
  shorter, without tracking. Then a picture with a safe area gives a quarter of what lies outside it, or more in steps.

The balance of the columns refuses a round that loses any of these, as it already did for the closing cuts.

A cropped, padded or reduced picture carries the figure it was made from. Every placement starts from that one. Until now a picture
reduced to the room of a slot stayed reduced when a later placement gave it another slot.

`floatPinMissed` and `floatCropped` say what was not possible and what it cost, with the reasons, pages and sources of 1.x.

One result differs from 1.x on purpose. When the balance gives a line back to a cropped picture, 1.x crops a part of that line away
again, and the picture ends off the grid. Here it takes the whole line. The text has the same lines on the same pages.

## 405. Figures around openers, page-wide boxes and closing columns

Status: accepted (2026-12-26), #2723.

`layout.openerFloats` works as in 1.x. With `avoid`, a figure waits for the page after the one a title opens. With `warn` it stays
and is reported. A title that starts a page without a page break is an opener too, also when a figure stands over it.

A page-wide figure that still waits when a page-wide box ends the columns stands at that cut, over the box. In the list of slices it
comes after text that follows it in the chapter. The code that looks for the slice of an item goes through `Pagination::reach` and
`Pagination::text_from`, which know about it (`flow/across.rs`).

The height that a cut may have is read when its columns open (`Start.base` in `flow/cuts.rs`). A figure that later takes the foot of
one of them does not lower it. The head of a column is named by page, band and column, since one page can have several bands with
titles.

Five results differ from 1.x on purpose:

- 1.x compares the page of a figure with the one it had in an earlier trial. When another section moved the pages in between, it
  refuses a good cut and the columns end a line lower.
- 1.x forgets to try a cut one line higher while the cut of another section changes in every round. Here the columns end level.
- A figure for the side column waits for the line that names it, also on a page without a side column. 1.x lets it stand before.
- A box that fills the last lines of a page ends at the foot of the column. In 1.x its frame runs past the foot.
- A page-wide figure at the foot goes over a figure that one column already has there, when both fit. 1.x takes the depth of the
  first figure away twice and leaves the page-wide one for the next page.

## 406. Repeated hyphens, whole labels and named places

Status: accepted (2026-12-26), #2723.

With `bodyText.repeatHyphen`, a compound that breaks at its own hyphen opens the next line with another one ("vencer-", "-se").
The mark takes room, so the shared line breaker knows it: `BreakClasses` tells it after which breaks a line opens with a mark, and
its width. In the engine the mark is a run of the line that covers no text (`paragraph/repeat.rs`), and `Line::repeated_hyphen` is
set. Writers paint it. The text that a reader copies, searches or hears leaves it out: PDF gives the run an empty `/ActualText`,
the text layer of HTML and EPUB starts after it, and IDML drops it when InDesign breaks the lines.

A compound is measured as 1.x measures it. Plain justified text is measured by the parts between its breaks, and formatted text by
whole words.

The label of a reference is never divided inside a word, also when it is wider than its line. The name of an anchor is what the
anchor prints, without the signs of its markup. A listing without callouts and a poem are not places that a reference can name, so
`:ref` prints "?" and is reported.

The document tree keeps four differences from 1.x:

- With several spaces between the number of a heading and its title, 1.x joins them for the line but not for the source. Its source
  positions are then one or more letters short. Here they are exact.
- A line that starts inside the label of a reference has the source of the whole reference, not the point after it.
- `refPageIndex` is not written. `anchors` has the page of every destination.
- When an identifier is written several times, `anchors` has the first place, the one that references lead to.

## 407. Justified texts of a design

Status: accepted (2026-12-26), #2724.

A design text that is justified, has a drop cap or has indented paragraphs is broken as 1.x breaks it: a line takes words while they
fit and ends at a space. Every line of a justified text but the last of a paragraph fills its width, whatever the stretch, where the
running text would leave a very loose line ragged. With `hyphenate` such a line also takes the syllables of the next word that fit.

Two things differ from 1.x on purpose:

- A compound wider than its line breaks at its own hyphen or slash ("well-", "known"). 1.x cuts it between two letters
  ("well-know", "n") or at a syllable after the slash.
- Only the ordinary space stretches. 1.x also stretches the no-break space.

## 408. Where the document tree differs from that of 1.x

Status: accepted (2026-12-26), #2702. The counts are of that day. `CONFORMANCE.md` has the current ones.

`Snapshot::document_tree` writes the tree of 1.x for a book that the native engine composed. Of the 2,209 stored chapters that
`migration/tree/compare.py` compares field by field, 2,075 have the same tree. The other 134 differ for one of the reasons below.
A renderer of 1.x paints both trees alike unless the text says otherwise.

**The native layout differs, by an earlier decision.** The tree tells what the engine set:

- Lists in cells that read from right to left (ADR 342), pictures beside the boxes of vertical pages (ADR 329), titles that hide an
  element on their first page, and the body look of a frame without a style, which 1.x drops.
- Two notes at different heights have an area each. The rest of a note in a wider column has the measure of that column.
- A figure cited before its directive counts at its first citation. Tables that 1.x tries to divide report another `resourceMoved`.
- A code or an address larger than its column is not divided in the same place, and the page label of an Arabic book without a face
  for its digits takes the family that has them.
- An authored em space, or several spaces, between the number of a heading and its title keep their width.
- A box too short for lines beside it keeps the width that it asked for (ADR 343). Its warning is the one of 1.x.

**The native tree is more exact:**

- The end of a highlight or of a line inside a kerned word follows the letters as they are set. Emphasis marks stand over the placed
  glyph.
- Punctuation after a coloured phrase, a link or the head of an entry is a segment of its own. 1.x gives it the look of the phrase.
- Definitions beside the text keep their direction and their emphasis. A definition sent to the foot points at its use.
- `clip` is false for a text that fits its box. `textAlign` is the one of the level of the heading.
- `callout.part` and `callout.continued` are written on every divided box, also inside another one.
- The frame of a comic page with notes is as tall as its panels.

**The same drawing is written in another form:**

- The outline of a cut leaf starts at another corner. Connectors are groups of paths. The opacity of a path is part of its colour, and
  a list of dashes with an odd length is written twice.
- An element of a template that only cuts leaves no empty decoration. An opener band without words has no empty text.
- A part title and a label with forced lines name the text that they print. A wrapped title has no space at the end of its lines.
- A line of Japanese text can be cut into other segments. A list without a bullet has no empty marker.
- The parts that an exercise draws are measured again, with less than 0.1 px of difference. Their ids are others.

**Left out, because nothing reads it in a finished book:**

- `bodyFlex`, the room that a later pass could take from a figure.
- The answers that a version does not show. The key would travel with the student's edition.
- The empty source range of a reference line that is cut inside generated text, and the exact end of a paragraph that goes on in the
  next column of a group. The tree gives the nearest place of the source.

**A bold word of a listing without a colour of its own**, as the prompt of a console, has the colour of the listing, which is what the
documentation of `codeStyle.tokens` says. 1.x paints it with the bold colour of the running text, that a dark listing can hide.

Four cases of the 134 only lack the formula engine or a face in the test program. New differences count as errors: the comparison
prints each case that was equal before.

## 409. The document trees of the public chapters

Status: accepted (2026-12-26), #2702. Adds to ADR 408. ADR 456 has later counts.

The 431 chapters of the published books are compared with their trees of 1.x, in their own faces, with their pictures and their music
drawn by the host (`migration/tree/scores.mjs`). 377 trees are equal. A later comparison gives 372, with the
causes in CONFORMANCE.md, "The document trees of the public chapters". Of the 2,209 stored chapters, 2,141 are.

**Names.** A block is `block-{chapter}-{index}`, its continuation adds `-cont-{page}-{fragment}`, and a row that the book makes is
`made-{page}-{fragment}`. The name depends on the block and its place, and not on how many were written before, so that the pages can
be written in parallel and one page can be written alone. 1.x counts them in the order of writing.

**Kept as differences:**

- The words of a matching exercise and the letters of a grid have the colour of the text. 1.x gives its design no colour, and prints
  them black beside text of another colour.
- A design text of ideographs as high as its line is not cropped. 1.x crops it at the square of the letter.
- Pairs of letters are kerned across the end of a link, as the words are set in one piece.
- `arabicMarksExceedLeading` follows the outlines of the glyphs, and 1.x the bounds of the face. Three chapters lose a warning that
  does not hold.
- `gfmConverted` names the page of the table, and 1.x the page of the text after it.
- The rows of an exercise have the place of what they print in the source. In 1.x the range is empty and a link goes to the next one.
- A box in a group of columns starts at its own fence, and not at the one of the group.
- `scriptContext` is not written for a space. `refPageIndex` is also written where the page numbers of the book are not known.
- 1.x puts a picture as wide as the page in a box of its own without paint. The native tree has the picture alone.
- On a vertical page, 1.x measures the horizontal labels of a figure as if they were vertical: a square for each character, and the
  baseline of a column. They are painted in rows, so the native engine measures them so.
- In a book that opens at the right, a label moved off the fold stands at the edge of the binding band. 1.x leaves it 2.5 px inside.
- The items of an exercise that an answer space parts keep one column for their numbers. 1.x aligns each part alone.
- A Japanese reading has `jukugo` when its own word has more than one. In verse, 1.x counts the readings of other lines with it.
- A glyph that the face of a line lacks comes from another registered face, and its segment names that face. 1.x leaves the choice to
  the browser and names the face asked for.
- The heading face of a table is named by its family. 1.x names the axes of a variable font (`Roboto Flex@GRAD=150+wdth=50`), and the
  widths differ with them.
- The hyphen of a divided word belongs to the mark or highlight that the word has. In 1.x it does so only in some lines.
- `sourceStart` of a line after a reference written by the book, `resourceMoved` for a picture moved by a rule of the page, and the
  numbers that identify marks, character styles and proper names within a chapter follow the native order.
- Widths of text where a style changes inside a word differ by less than a pixel, as the native engine shapes the word whole.

**The comparison looks at what is painted.** The starting corner and the direction of a cut outline, the number of the pieces that a
phrase with one look is cut into, the bold or the colour of a blank, the font of a mark without text and the number that joins the parts
of a phrase are normalised in `compare.py`, each with its reason beside it.

## 410. The native engine in the layout worker

Status: accepted (2026-12-26), #2725.

`createLayoutWorker({ engine: 'native', sessionWasm })` lays out with the native engine and returns the same `VDTDocument`. The default
engine does not change. `NativeLayout` does the same without a worker, from the arguments of `buildDocument`.

**One engine makes a document.** What the native engine cannot take is found before the layout by `nativeObstacle` (a chapter that
continues others, the editing layout, a family without a file), and the whole document goes to the TypeScript engine.
The statistics of the build name the engine and the reason. The two engines are never mixed in one document.

**The session stays open.** Another state of the same document is sent as one edit, between the common start and the common end of both
texts. A change of settings, resources or fonts closes the document and opens another one. `closeDocument` keeps the registered faces.

**Only the changed pages are written.** The session remembers the tree that the reader has (`HeldTree`). A page that is the same page in
memory, and that the edit did not reach, is only its number, and `moves` says how far the source moved after each edit. The whole tree is
written when the edit reaches a fence, attributes or the number of blocks, when a figure is named from another block, and for a book of
several chapters, whose places do not name their chapter. A reader that missed a state gives its revision and gets the whole tree.

The alternative was to compare the bytes of each page, which needs them written first. Writing is the largest part of the time that an
edit takes in WebAssembly, about 2 ms a page.

## 411. The document tree has its own values

Status: accepted (2026-12-26), #2702.

The tree was written as `serde_json::Value`, whose maps hash every key and whose strings are all allocated. A page has thousands of
segments with some ten fields each, and almost all their names are known when the engine is compiled.

`tree/value.rs` has a value for the tree alone: the fields of an object are a list of pairs in the order they were written, their names
are borrowed when they are literals, texts of up to 22 bytes are kept in place, and lists of source positions are plain integers. The
session writes its frames from these values directly. `document_tree()` and `page_tree()` still return `serde_json::Value`, made at the end.

Whole numbers are written as integers (`0`, not `0.0`), as `JSON.stringify` writes them. The details of the findings, which come from
the same writer, change in the same way. This is a change of representation only: the trees compared with 1.x give the same results
(2,139 of 2,209 stored cases, 364 of 431 public chapters).

## 412. A web address inside a line of cells

Status: accepted (2026-12-26), #2702.

The composer of Chinese and Japanese text is shared with 1.x. When an address passed the end of a line it gave up, and each host went on
by itself: 1.x with its own composer in TypeScript, and the native engine with the breaker of words, which has no cells.

The kernel now asks for the cut. `Overflow` says that the word is an address and how much room the line has after the words before it.
The caller answers with the measured part that fits, up to a joint of the address, or says that none does, and the paragraph is composed
again. The rest of the address can be cut in the next line. A caller that does not take part (`Prepared::whole` is `None`) gets the
result it had, so 1.x is unchanged.

Two rules of the same round belong here:

- **Labels are rigid.** The text of a reference or a note call takes no kashida: `NativeBreaks::rigid` has their places.
- **The order of Japanese.** Words in Japanese are sorted by the order of JIS X 0208, as in the CLDR, from a table of 13 KB
  (`migration/kanji.mjs`). Other languages keep the order they had.

## 413. The pages of whole books

Status: accepted (2026-12-26), #2702.

The stored chapters are short and use the two pinned families. `tree/presets.ts` writes 147 chapters of the eleven published books as the
1.x CLI hands them to the engine, and `POSTEXT_BOOK_FACES` gives both engines the faces of each book. With other faces the lines were
others, and real faults were hidden. 104 of the 147 trees are equal. 21 chapters written to isolate the faults are stored in
`tree/book-sample.json`, without the segments, which 1.x divides in other places.

**Rules taken from 1.x**

- **A figure cited in a box is set outside of it.** A figure or table first cited inside a box or `:::columns` is placed after the
  outermost box, and is released when the part of the box that cites it is placed. Margin figures keep the order of their numbers.
- **A lever belongs to a piece of a block.** The balancing of columns names its changes by block and part, so that the second part of a
  divided box can move alone. The growth of a picture is one more lever of the same search. The pass that did it afterwards
  (`flow/growth.rs`) is gone, and with it a second pagination.
- **Room at boxes.** The last line of a list can move also when the list ends a box. End notes under a box can take a line above.
- **Notes at the end of a chapter** go to the foot of the page, not to the foot of the levelled text, unless `chapterEndAlign` is `text`.
- **A floated box taller than a page** that cannot be divided floats all the same, instead of leaving the page before it empty.
- **Words measured whole.** A paragraph with a web address or with tracking is measured by words, also with the shaping of the host.
- **Faces of a picture.** The words of an SVG picture find the faces by the names that the book gives them, and then those that the
  picture carries in `@font-face`.
- **A design text with `overflow: "clip"`** is cut at the edge of its box (`Owner::TextCut`). A folio wider than its room in the contents
  takes it from the leader.

**Differences that are kept**

- 1.x adds the widths of the pieces of a word at some joints (`mercader—`, `NSF–DOE`, `BY-SA`), below one point. Here the word is whole.
- 1.x takes a line from a formula after a list, which does nothing, and can leave a line empty. That lever does not exist here.
- A side figure cited in the first part of a divided box stands on the page that cites it. In 1.x it goes one page later.
- The PDF of 1.x kerns across spaces, though its layout does not count it. Here the page is painted as it was measured.
- Records without effect on the page: empty columns at the end of a band, the source range of printed addresses, the drop cap of a design
  as a block of its own, the names of fallback faces, and `arabicMarksExceedLeading`, which here reads the outlines of the marks.

## 414. Variable fonts follow the text

Status: accepted (2026-12-26), #2726.

A variable file was set at its ordinary instance, unless the host registered each instance. A bold text had the letters of the regular
one, and `fontVariations` was not read.

**Instances are made when a text asks for them.** `FontLibrary::select` returns a face at the weight of the text, within the range of
the file, and the paragraph composer also gives the size, for files with an axis of optical size. Axes that a descriptor sets stay as
they are. The alternative was to register every weight and size before the layout, but the sizes of a book are not known before it.

**An identifier says what it is.** The `FontId` of an instance holds the number of the variable face, the weight and the size. Several
workers compose at once, and the order in which they ask cannot change the bytes of a PDF. This leaves room for 512 variable faces, and
for optical sizes in steps of 0.1 px up to 204 px, where 1.x has steps of 0.01 px. A library has up to 1,024 instances. Past that, the
text has the registered face.

**A family of `fontVariations` is a family of the library**, under the name that 1.x writes in the document tree
(`Roboto Flex@#Italic+wdth=112`), with the files of its base. It never stands in for other families. Figures are written before the axes.
The reading formats name the base family, carry its file once with its range of weights, and set `font-variation-settings`.

A family given as a CSS list (`"Lora", serif`) is now set in the first of the list, as in 1.x. The whole list was taken as a name.

## 415. Settings are compared one at a time

Status: accepted (2026-12-26), #2727.

The published books use few of the settings. A setting that none of them uses could be read wrong and no comparison showed it. So
`migration/tree/settings.py` reads the settings from the published schema and writes 12,811 cases: six small books, each with one setting
changed to each of a few values. Both engines lay out all of them, and `compare.py` compares the trees.

**The test keeps facts, not trees.** `settings-sample.json` has one case of each setting that was wrong. A case is the name of the setting,
its value and the values of the 1.x tree that showed the fault. Complete trees for 80 cases would take some megabytes and would say the
same thing 80 times.

**Faults that the comparison found, now corrected**

- *Read wrong:* `hyphenation.fewerHyphens` was 50 times too weak. `punctuationWidth: "lineEndHalf"` had no effect. `latinSpacing` in mm or
  pt was taken as ems. Values that 1.x ignores (an unknown region, a marker template without `{n}`, a position that does not exist) had
  an effect.
- *Out of their scope:* the word spacing of the body reached titles, quotations, captions, labels, notes and diagrams. The small capitals
  of a box reached its title. The body of a styled section did not reach its contents, its index and its exercises.
- *Out of place:* the title of a label read from the right was drawn off the page. A note call beside a vertical line had its brackets
  printed over its number. Dots without their own spacing overlapped. Rules of a design grew across their direction. A second area of notes
  in a column had a rule of its own. Figures in a row at the foot of the page did not stand level when one was a table.
- *Not followed:* title designs and running heads repeat a title in capitals if it is set so. The elements of a title design follow the
  roles of the pages. Contents and index rows never move to the grid. A section that starts further down does not change the line between
  the columns of its page. A paragraph with circled numbers set as Western text keeps the rules of Chinese and Japanese.

**Differences that are kept**

- 1.x throws for sizes of the page in ems, for incomplete design elements and for some masks. Here the setting is ignored.
- 1.x leaves the closing columns without levelling when its last passes fail, and keeps the lever of a box from an earlier pass. Here the
  columns are level.
- 1.x prints a note over a box fixed at the foot of the page, and drops `spaceBelowRule` when its unit is not that of `spaceAbove`.
- In small capitals, 1.x sets `——` narrower than two ems. Here it has two ems, as in the rest of the text.
- `{n}` in the numbering template of a title is its counter. 1.x prints the three characters.
- 1.x takes the mark that ends an exercise, and its numbering, from the first style of boxes.
- A reading asked for on the right that is not bopomofo goes over its base in both. The tree says `over`, and 1.x says `right`.
- The letter spacing of a box also counts in the room of the markers of its lists.
- Fallback faces, in families that lack the letters of the text: 1.x writes the name of the asked family, and centres by its metrics.
- Values without sense (40 lines of initial, 3 dpi) can give other pages. ADR 460 has the rule for a size of 0.

## 416. The pen of a line is paint

Status: accepted (2026-12-26), #2728.

A design text can have an outline (`stroke`, `hollow`), and a design text or a chip can be set in dots for a child to trace (`dotted`).
The document tree had both and no output painted them.

- A line carries its pen. The widths, the breaks and the source ranges of the line do not depend on it.
- `Letters::ink` tells each backend how to ink the glyphs: filled, with an outline over the fill, with the outline alone, or hidden. An
  outline is centred on the edges with mitred corners.
- The dots are one path before the glyphs, and the glyphs are hidden. A PDF keeps them as invisible text, so that the words can still be
  searched, copied and read aloud.
- The dots come from the outlines of the shaped glyphs with the method of 1.x, which reads them off a canvas. The coverage of the grid is
  computed here, without the rasteriser of the `raster` feature, because PDF and SVG files need dots too. They are traced when the line is
  first painted and kept with it. A layout never waits for them.
- A chip that is a field to fill has no dots. The label of an editable field belongs to the reader program.
- Word and InDesign files print these letters filled, as in 1.x.
- The engine asks `ttf-parser` for `gvar-alloc`. Only the PDF and picture features did. In a build without them, the glyphs of a variable
  font with many variations had no outlines, so an SVG page lost its text.

## 417. Print pictures keep the values of their file

Status: accepted (2026-12-26), #2729.

A print PDF separated every picture from its RGB preview, printed all jobs on the four process plates, and treated a white or a varnish
as an ordinary spot colour. The settings for these (`print.imageColor`, `printColor`, `convertImages`, `print.plates` and the finishes
of the inks) had an effect in 1.x only.

- `color::picture` turns the settings into tables of colour, one per kind of picture and source profile. The PDF writer keeps them for
  the whole file, so a book with forty paintings computes one table.
- A CMYK or grey JPEG goes into the file as it is. A picture is decoded again only if its values have to change.
- `media::original` reads the TIFF and Photoshop files of a printer: strips and tiles, the usual compressions, 1, 8 and 16 bits, and the
  flattened picture of a Photoshop file. The size is checked before any memory is taken. If a file cannot be read, its preview is printed
  and `pictureOriginalUnreadable` says so.
- A job on few plates has a colour space with the inks of the job only. Text, rules, gradients and pictures go through the same
  function, so a colour cannot reach a plate that the job does not print.
- Marks in white or varnish are drawn with the page, and the page is drawn a second time for the inks that the marks above them had
  knocked out. The second drawing is an artifact with overprint: it adds nothing to the text, the structure or the other plates.
- Every change of colour writes its overprint state. Before, the state of one colour stayed on for the next colour of the same formula or
  outline.

**Differences that are kept**

- With `convertImages: false`, each RGB picture names its own profile, or sRGB. 1.x names one profile for the whole page
  (`/DefaultRGB`).
- A CMYK JPEG is inverted if its Adobe marker says so. 1.x always inverts it.
- A white or a varnish that the job does not print leaves no mark. 1.x draws it with no ink.
- The colours of an SVG gradient that are inks of the book print in these inks.
- At the time of this comparison a grey PNG still separated into four inks with `grayDotGain` set to `none`.
  [Decision 573](#573-keep-solid-black-on-the-black-plate-2762) supersedes this exception.

## 418. The previews of a Word file are drawn at the end

Status: accepted (2026-12-26), #2730.

Word needs a PNG beside each SVG. Drawing and compressing them took about 97 % of the export of a chapter with many figures.

- The writer reads a drawing where the text places it. What can go wrong with it (letters without faces, an image from outside, too many
  pixels) is reported at that place. Only the number of its part is needed there.
- The parts are drawn before the package is closed, on the workers of `parallel`. Drawings are taken in groups of 64 million pixels, or
  one alone if it is larger, so that the memory does not grow with the number of figures.
- A drawing that repeats at the same size and with the same faces has one part, and is drawn once. Before, equal previews were found by
  their bytes, after drawing each of them.

A shared table of the faces for the SVG reader was measured first and left out: reading the drawings is about 2 % of the time.

## 419. The fixed EPUB of a Chinese or Japanese book is text in the fonts of the book

Status: accepted (2026-12-26), #2731.

A fixed page was a drawing with the outlines of its letters, under a transparent text. A page in Chinese has some hundreds of different
characters with long outlines, and each page wrote them again: 163 MB for a novel that 1.x writes in 28 MB.

- The text of the page is now what the reader sees, if the letters are upright and each character has one glyph. The drawing leaves these
  letters out.
- The reader has no choices to make. Each face is written again with the glyphs that the pages use, a character map to those glyphs, no
  substitution or kerning, and known metrics. Letters are set in short runs, each at the place that the layout gave it, to 0.04 px.
  A character that asks one face for two glyphs keeps the outline of the second.
- Readings, running heads and folios, which the text of the page does not have in place, go in a layer of their own. It is hidden from
  assistive technology and cannot be selected.
- If something is painted over these letters, the whole page is drawn as before.
- A face that is not marked as redistributable, or that forbids subsetting, keeps its outlines. So does an export with `embed_fonts` off.
  The licence and the copyright notice go with the glyphs.

| Book | Before | After | 1.x | Export before | Export after |
| --- | --- | --- | --- | --- | --- |
| Hongloumeng | 163.1 MB | 19.4 MB | 28.4 MB | 5.65 s | 0.69 s |
| Kokoro | 31.9 MB | 10.6 MB | 11.4 MB | 0.70 s | 0.22 s |

About 50 pages were compared in Chrome at three times their size. The mean difference with the drawn page is 0.014 of the range at most,
in the smoothing of the edges. EPUBCheck gives no errors or warnings. Other readers were not tried.

**Other scripts keep their outlines**

- Latin books would lose from 4 % (Deep sky) to 23 % (Paradise Lost) of their size, because ligatures and kerned pairs still need outlines
  or a run of their own. That is too little for leaving their exact drawing.
- Arabic depends on shaping by the reader, and not every reader uses the same shaper. The outlines are about two thirds of the 37 KB
  of a compressed page of Alf layla, which stays at 117 MB (38 MB in 1.x). Private codes for the glyphs would solve the size, but a
  program that reads the page aloud could find them, so they were rejected.

## 420. A missing picture leaves a grey area, and the export goes on

Status: accepted (2026-12-26), #2732.

The exports stopped at the first picture whose file the project does not have. An author with one lost file could not see any page of the
book, while 1.x prints it with a grey area.

- The loader that all the writers share gives a flat drawing of the size of the picture: `#eeeeee`, or the dark grey of a film without a
  poster. The layout does not change, because the size of a picture comes from its declaration.
- The export adds `missingImage`, once for each file, with its resource and the first page that shows it. It looks at the pages only if a
  declared file is absent, so a complete book pays one lookup for each resource.
- `Snapshot::missing_pictures` gives the same findings to a program that paints the pages itself.
- IDML gets the empty frame that its writer already had, with `image.missing`. Word leaves the picture out with `pictureMissing`. Both are
  as in 1.x.
- A missing cover leaves the EPUB without a cover, with the same finding.
- A file that exists and is no picture, or a film used as its own poster, is still an error.

**Difference that is kept.** The canvas and the HTML of 1.x also write `Image` or `SVG` in the area and draw its edge. Here every output has
the plain area of the PDF of 1.x.

## 421. Exercises wider than their box, and typed spaces between words

Status: accepted (2026-12-26), #2733.

- `exerciseOverflow` compares the lines and the letters of a grid, of the columns to join and of a writing area with the box of the part,
  with half the width of each line. It is reported over half a point, and the values are those of 1.x (165.5, 116 and 226.9 pt in the tests).
- The words of the columns to join that are wider than their room carry `wordDivided`, as those of the designs do, and the finding leads to
  the item of the list.
- 1.x sets a paragraph word by word when the dictionary has divided its words and the text has a language. There an em space, a thin space
  and the like are word spaces: a line can end at them, and then they take no room. The native breaker took them as letters in all plain
  text, so the words to find of a word search broke one word early. In text without those divisions they are still letters, as in 1.x.

**Differences that are kept.** The range of `exerciseOverflow` is the opening line of the exercise, where 1.x gives an empty range, and that
of a divided word is its whole item. In a column of about four letters, 1.x forgets the hyphens of the rest of a word after a cut between
letters (`tion` / `aries`), and the native engine keeps them (`tion-` / `aries`).

## 422. Words of SVG figures as outlines in HTML and EPUB

Status: accepted (2026-12-26), #2734.

A drawing placed in a page of HTML or of an EPUB cannot use the fonts of that page. Its words were set in a font of the reader's system,
often Times. The EPUB of 1.x puts the whole file of each font in each figure, and its HTML has the fault by default.

- HTML, EPUB, SVG pages and course packages place the drawing with outlines for its words. The outlines come from the tree that the PDF and
  the page images already use, so the words are the same in all of them. This needs the `raster` feature; without it the file stays as it is.
- A figure stays as it is when it brings the fonts that all its words ask for first, when it has no words, and when it has scripts,
  animations, links or HTML inside.
- Whole font files were rejected for their size: one figure with two fonts makes an EPUB of 1.4 MB in 1.x, and of 18 KB here. Reduced
  fonts lose the kerning and the ligatures. Words inside a drawing are not read aloud in either case, because the reader gets the
  description of the figure.
- `svgFontUnavailable` tells of a font that neither the book nor the figure has, once for each figure, with its weight and style. All the
  outputs that draw the figure report it, and not only the EPUB as in 1.x, because in all of them the words change face.
- `svgFontsTooLarge` has no native case, because no font file is added.

**Check.** The 54 figures with words in the public books bring their own fonts, so those books do not change in size or time. With those
fonts taken out of the 54 figures of Bioquímica, and only in the book, its EPUB takes 3.13 MB (2.91 MB with the fonts in the figures) and
its HTML 0.18 s (0.13 s). Eight of its pages were compared in Chrome with the original: the mean difference is under 0.0007 of the range, in
the smoothing of the edges. Before the change those figures were set in Times.

## 423. The native command downloads the fonts of a book

Status: accepted (2026-12-26), #2764. It replaces the default of ADR 378.

The first comparison of printed pages found books that the native command set in EB Garamond, because their family was not in the cache.
1.x downloads it in every command, unless it gets `--offline`. The native command must give the same book, so it does the same.

- Every command that sets a book fetches the families that are missing, several at once. `--offline` uses only the cache.
- A download that fails is the warning `fontDownload`, as in 1.x. The run goes on and the text takes the fallback face.
- A family that the settings ask for at other axes than weight is fetched as the variable file. `Document::variable_families` names them.
- `fonts` still stops at a failed download, because that is what it was asked for.
- The engine crate still has no network code. An application that uses the library downloads nothing unless it calls `FontCache`.

## 424. Printed pages are compared as pictures

Status: accepted (2026-12-26), #2764.

The document trees of the public chapters were equal, and some of their pages were not. What a page paints around its text is not in the
tree, and a command can choose another language or another font before the layout starts.
[page-images.py](page-images.py) writes the PDF of every public book with both commands and compares the pages as pictures.

The defects that it found are fixed in the engine:

- The line between two columns stops at boxes, pictures and blocks that cross it, and has one part for each band of columns. It starts
  under an opener and goes down to the notes.
- Colour fonts (`COLR` and `SVG `) are drawn in all outputs. The letters are still in the text, without ink, so a search finds them. The
  drawing of a glyph is made once for each face and colour. A `CBDT` or `sbix` font keeps its outline.
- The index, the glossary, the diagrams and the references are written in the language of the settings (`en-GB`), and not in that of the
  edition (`en`).
- The list of works of a book in Arabic stands at the right.
- Exercises take the palette of the part or section where they stand.
- The line above the notes is painted over the design of an opener.
- A paragraph that opens with a bracket has half a cell less of indent in Chinese and Japanese. Its line is now that much longer, so one
  that is set to the right or centred ends where the others do.
- The number of an entry (`[1]`) stands upright in vertical text.

**Differences that are kept.** 1.x ignores the letter spacing of the words of an SVG figure, and draws spikes on the corners of the
outlines of labels.

## 425. Verovio runs in an interpreter

Status: accepted (2026-12-26), #2765.

A book with music needs an engraver, and there is none in Rust that reads ABC, MusicXML, MEI and Humdrum and spaces a system as Verovio
does. The native command left a grey room for each score. Four ways were weighed:

| Way | Why not, or why |
| --- | --- |
| Link the C++ library | It needs a C++ compiler for each platform, in every `cargo install`, and links LGPL code into the program |
| Write an engraver | Years of work for another result, and the books must stay as they are |
| Compile the WebAssembly module (`wasmtime`) | A compiler and its crates in the command, to gain about a second in a book of songs |
| **Interpret the module (`wasmi`)** | One small dependency, the same code that 1.x runs, and so the same drawing |

- The module is that of npm, with the exceptions of C++ taken out by `wasm-opt --strip-eh`, because the interpreter has none. A throw stops
  the call: that score is left blank with the warning `scoreError`, and the next one gets a new engraver.
- It sees no file, clock or network. The files that it opens are its own fonts, and the clock and the random numbers are constant.
- Each thread has its own interpreter. In a shared one the calls of the threads wait for a lock, and four threads took twice as long as one.
- The code is in the package `postext`, behind the feature `music`, and not in the engine. The engine still asks its host for systems, so the
  browser goes on with its own Verovio.
- Verovio spaces words by Times New Roman, and 1.x makes a word smaller when its own face is wider. 1.x asks the machine for Times. The native
  engraver has a table of its advances and pairs, so the result is the same where Times is not installed.
- The module takes 2.6 MB, and the command is 4 MB larger. With it the package `postext` had 12.2 MB, over the limit of crates.io. It is
  in a crate of its own, `postext-verovio`, which also keeps the LGPL apart from the MIT license of the rest. That crate has the version of
  Verovio and is published only when it changes.

**Check.** The 48 systems of the 17 scores of the public recipes are the same bytes as in 1.x. Drawing them takes 1.3 s with four threads,
and 1.2 s in 1.x. Of the ten books with music, nine give the pages of 1.x to the pixel. In the Spanish songbook a heading starts a line higher
on page 3. 1.x first leaves the heading of a song alone at the foot of page 2 (#2766), and fills page 3 from there.

## 426. The kerning of an instance is written into its own table

Status: accepted (2026-12-26), #2767.

`ttf-parser` 0.25.1, on which `rustybuzz` stands, looks for the variation of a glyph pair (`PairPos` format 1) from the start of the records of
its set, and the font counts it from the start of the set. It finds none, and a variable font keeps the kerning of its default instance at
every place of its axes.

A copy of the crate in the repository would have to be kept up to date, and could not be published on crates.io with the engine. The shaping
kernel therefore gives a face with coordinates a `GPOS` table of its own, where each pair already has the value of the instance. The parser
adds nothing to it. A face without variations, or whose pairs have none, uses the table of the file.

The kernel is the one of the WebAssembly build, so the packages of npm have the correction too. It can go when the crate corrects its offset.

**Check.** The advances of six pairs of an instance are those of HarfBuzz.

## 427. Balancing goes on reading its whole chapter

Status: accepted (2026-12-26), #2701.

A sentence that changes the number of lines places its chapter again from the first page. The pages before it could be kept only with a proof
of how far each decision of the balancing reaches, and those decisions look back: a cap that is raised at the end of a section moves the cut
of columns that were already full, and a figure can go to a page before the paragraph that cites it.

The solver stays as it is. Keeping pages would add a second set of rules that must agree with the first, for a book that is one single chapter
of some hundreds of balanced pages. There the edit takes 15.7 ms (p50) and 21.9 ms (p95) at 320 pages, against the goal of 16 ms. A chapter
of 40 pages takes 1.6 and 2.3 ms. A letter does not place the chapter (decision 361), and the other chapters are not touched (decision 363).

## 428. A slip in a comic script does not stop the book

Status: accepted (2026-12-26), #2587.

333 scripts and settings of comics were laid out by both engines: splits, gutters, directions, panels, lines, strips, balloon styles and
values out of range. In the native engine some of them stopped the build with an error, and in 1.x (#2769) some never end.

- A cell without room (`split="0 / *"`, or gutters that take more than its share) has no picture and no words. Each of its lines gives the
  warning `comicBalloonOverflow`. 1.x prints them at the corner of the page, over other panels.
- A type size or a roundness of zero takes the usual value, and a thickness below zero is none. A negative inset passes the border and an
  aspect of zero asks for the longest lines, as in 1.x.
- An unknown unit is still an error, which names it.
- The text over a strip that goes across the foot of the last page is level, as in 1.x. The strip does not hold the closing cut.

**Difference that is kept.** A strip of one column on the last page counts in the column it closes. 1.x levels the text as if the strip was
not there, and in four of 72 cases sends it alone to a page of its own.

## 429. Links and steps of a diagram on a screen

Status: accepted (2026-12-26), #2680.

The writers of HTML, EPUB and courses put an ordinary link over each node of a diagram that has one, with the label of the node as its name
and its tooltip as its title. Its place is a percentage of the page, or of the picture in text that flows. Only HTML opens a new window. The
PDF has no such links, as in 1.x and as its manual says.

A sequence with `diagrams.stepReveal` or `reveal=steps` is shown step by step in HTML only. Radio buttons and rules do it, without a script,
so the arrow keys work. Print shows every step. EPUB, courses, PDF and pictures have the whole drawing. On a fixed page the drawing leaves
out a diagram with steps, and the text layer sets it inline, in reading order. Its words are outlines in the faces of the book.

A link follows the part of a cut drawing that shows. A cut sequence has no steps. A fragment may be written percent-encoded, as in 1.x.

**Differences from 1.x.**

- A link to a place that does not exist is not written. 1.x writes a broken one.
- A relative address is a link in HTML only. No EPUB or course has that file.
- Signs that no address can have are percent-encoded. 1.x writes them as they are, and the EPUB is not valid.
- The buttons have a strip of their own over the drawing: 50 px, or 45 % of a low one. In 1.x they cover a low drawing. So a low diagram
  looks smaller on the screen while it has buttons.
- The rules are in the style sheet of the page and not in each figure.

## 430. Marks of the text in reflowable books and in Word

Status: accepted (2026-12-26), #2680.

The reflowable writers and the editable Word writer give every mark of the text the look of its own style.

- In Word, one character style, `PostextMark`, names every highlight. It holds only the band of the first highlighter. The ink and the line
  of a highlight are on its run. In 1.x they are in the style, so a highlight in another style inherits the strike or the underline of the
  first one. A highlighter with opacity 0 has no band. 1.x paints it white.
- A highlighted link or word of code keeps the character style of the link or the code, and has the band on the run.
- The semantic file keeps what the author marked, without colours: a grey band, the kind of line, emphasis dots, side lines, and the lines of
  names and titles. 1.x leaves out the dots, side lines, name lines and title lines in both Word files. Named character styles are written
  under their names, with weight, slant and size only.
- A ruby in Word is sized from the text under it and from the settings of the book. A size in absolute units is the same over every text of
  the formatted file.
- Words in a mark keep the address of the link around them. This is a rule of the parser, so it holds in every output.
- In HTML and EPUB the ink of a highlight wins over that of a named style, of code and of a reference, as on the page. A book without
  highlighter styles shows no band.

Word has no overline, one circle for both fills, and no choice of side for the dots. The brackets of titles and folded notes, and kunten
marks, are not written, as in 1.x.

## 431. Nemeth braille follows the code and not the speech engine of 1.x

Status: accepted (2026-12-26), #2463. Replaces the equality with 1.x that was asked of these cells.

1.x takes Nemeth braille from a speech engine. That output loses signs (product, reaction arrow, Cyrillic, some accents), reads a period in
text as the digit 4 (3.6 becomes 346) and writes a decimal comma as a list. Copying it would copy those errors.

The native writer follows *The Nemeth Braille Code* of 2022, published by BANA. It tracks the level in effect in the output, and takes return
indicators, spaces and numeric indicators from it. A rule chosen for one difference applies to every formula. Notation with no sign in the
code keeps its complete TeX, with the warning `braille.mathFallback`. Nothing is dropped in silence.

| Set | Same cells as 1.x | Explained by a rule | Not explained |
| --- | ---: | ---: | ---: |
| 1,040 expressions of the public books | 650 | 390 | 0 |
| 429 structures | 315 | 114 | 0 |
| 56 operators | 52 | 4 | 0 |

Most differences are decimal commas (208), units (178) and level indicators (130). An expression can be in several classes. They are stored
with their rules in `results/braille/nemeth-*.json`, and `nemeth-diff.py` fails on a new or changed one. The references of 1.x are not edited.

**Limits.** No certified transcriber has reviewed these rules. Labels of braces are written in line, the click letter is taken as a parallel
sign, and Cyrillic cells come from *World Braille Usage*: these are interpretations. Not done, as in 1.x: spacing around shapes, single
letters in a series, and the bar of "such that".

## 432. The lines of a paragraph are read as one text

Status: accepted (2026-12-27), #2443 and #2775.

The inline reader took each source line on its own, so a mark that opened on one line and closed on the next was printed as typed. The public
books keep a paragraph on one line and did not show it.

- The lines of a block are joined before the marks are read, and the positions are then taken back to the source. The words of a balloon are
  still read line by line, because each line there is a line of the balloon.
- The space of a line end goes when the characters beside it are Chinese or Japanese, by the rule of 1.x (CSS Text 3, 4.1.3). It is decided
  on the text without marks.
- Links, link definitions and addresses follow the grammar of 1.x. An address that is not well formed leaves its words without a link.
- A `$` that never closes is reported as `unclosedMath`, as in 1.x.

**Kept differences.** An index mark, an anchor or inline code that a line end cuts is read here; 1.x prints the first two as text and drops the
style of the third. `***x** y*` is read as in CommonMark. An unclosed list of references or table of contents is reported.

The settings that a project saved under older rules gets come from the same content tests as in 1.x, one for one (`project/signals`).

## 433. The criterion for differences with 1.x

Status: accepted by the owner (2026-12-26), #2441.

The native engine must behave as 1.x, except where the old behaviour is a fault that the new one corrects. A difference that corrects a fault
stays, and a decision explains it. Any other difference is pending work, also when an earlier decision recorded it as kept. The kept
differences are read against this rule in #2451 before the default changes. Stored results of 1.x are never edited to hide a difference.

## 434. Links in the reader formats are written once

Status: accepted (2026-12-27), #2772.

A link can hold several runs: bold words, code, a formula, a highlight. The native writers wrote one `<a>` for each run, so the Tab key and a
screen reader met the same link several times. 1.x writes one.

In reflowable text a link is now one of the nested passages of the text. It stands outside emphasis, named styles, glossary terms and
readings. Only a highlight, a book title or a direction that goes on beyond the link stands outside it, because each of those is also one
element.

On a fixed page each line has its own `<a>` for the part of the link on it, as in 1.x. A line is a positioned element, so one `<a>` cannot start
in the middle of one line and end in another.

Two links to the same address with nothing, a space or a tab between them are one, as 1.x does for a space. A call to a note and a reference
are links of their own. They close the link around them and it opens again after them, because a link in a link is not valid. The controls
of an exercise do the same.

On a fixed page a link inside a word has only its own letters, as in the reflowable text. 1.x gives the whole word to the link.

We differ from 1.x in three other places. A formula or a chip inside a link belongs to it, where 1.x writes two links around it. A page that
starts inside a reflowable link does not divide it, and neither does a change of direction. The parser keeps the address of the link on the
formula as an attribute. Span::hyperlink does not report it, so the layout and the PDF stay as they were.

Notes on fixed pages now have the links and the emphasis of their text, as in 1.x.

The PDF has one annotation for each line of a link, as 1.x. The runs of a link share its first run as their key, for the annotation and for
the structure element.

## 435. Print masters are placed by the native PDF writer

Status: accepted (2026-12-27), #2771. Replaces the limit recorded with the figures of the PDF.

Context. A resource may name a PDF as its print master. 1.x places page 1 of that file as vector artwork with pdf-lib. The native writer
printed the preview picture. Neither the engine nor its locked dependencies could read a PDF.

Decision. The engine has its own small, bounded PDF reader in publication/pdf/placed. It copies the first page as one form XObject with only
the objects the page can reach, and every use of the file shares that form. Figures, table cells, running heads, page backgrounds and comic
panels use the same path.

Master files are not trusted. The reader limits decoded bytes, object count, nesting and recursion. A file it cannot read, or that is
encrypted, gives printMasterUnreadable and the preview is printed. The export does not stop.

The visible page is the CropBox inside the MediaBox, turned by Rotate, as PDF readers show it. 1.x ignores these entries, so such masters
look different there.

The writer warns about fonts that are not embedded, RGB, transparency and unlisted inks, as 1.x does. It does not convert the master's
colours.

For PDF/A the copy is mended where that is safe. Otherwise the drawing is printed with pdfaPlacedPdf, or the export stops in strict mode. In
a tagged PDF the master's own structure marks are dropped, and the figure's alternative text describes it.

Books in a single ink and jobs that print chosen plates use the drawing, because the colours of a master cannot be separated.

Consequences. No new dependency and no unsafe code. Font faults inside a master can still fail PDF/A or PDF/UA validation. A figure that is
itself a PDF has no drawing to fall back on under PDF/A. The warnings come at export; the check command does not give them yet.

Limits: one object, or the operands of one operator, holds at most 2 million values. Reading is charged against a budget of 512 MB, and once
it is spent the file is refused.

## 436. The fixed EPUB of an Arabic book has the glyphs of the engine under private codes

Status: accepted (2026-12-27), #2731. Replaces the paragraph on Arabic in decision 419.

Decision 419 kept outlines for Arabic: a reader may shape the text in another way, and a program that reads aloud could find private codes.

- Each shape on the pages (a glyph, its shift from the pen and its advance) is a composite glyph in a subset of the book's font, under a
  private code. The reader shapes nothing. Alf layla has 2,418 shapes in four fonts, 0.11 MB in the package.
- A line is usually one element with its codes and one word space. It is set at 200 px and scaled, so the metrics are whole pixels.
- The codes are the value of an attribute that `::before` shows, in a layer hidden from assistive technology and from selection. They are
  never text of the page. The transparent text on top is the same as before.
- This applies to upright letters in lines from right to left, or in Arabic, Hebrew, Syriac or Thaana. Lines wholly in Latin script keep
  outlines.
- The rules of decision 419 on rights hold: licence records go with the glyphs, and a font that may not be given away or cut keeps its
  outlines. So does one without TrueType outlines.
- A page with a mark over its letters is drawn whole and puts nothing in the fonts. Chinese or Japanese characters in a line from right to
  left stay as real text.
- A stroked frame around the text is not over it: only its sides count. Empty groups of a page drawing are left out, in every script.

| Alf layla, 2,700 pages | Size | Processor time |
| --- | --- | --- |
| Outlines | 117.1 MB | 21 s |
| Private codes | 33.1 MB | 11 s |
| 1.x | 38.3 MB | 23 s |

32 pages were compared in Chrome at three times their size. The mean difference with the outlines is 0.007 of the range at most. The
difference with the PDF is about the same for both. EPUBCheck reports nothing.

**Cost.** A reader without `::before` (Amazon's table for KF8 says so), or one that does not load the font, does not show the letters. An
export without embedded fonts keeps the outlines. Only Chrome was tried.

## 437. The passes of the engine are not compared with those of 1.x

Status: accepted (2026-12-27), #2444. The owner has not reviewed it yet.

The issue asked to compare the passes of both engines, besides the pages. 1.x composes a book again until its contents, references and
floats stand still. The native engine finds much of that before it places anything, keeps the paragraphs that no page touches, and
composes a chapter alone after an edit. It reaches the same pages by another way, so the number of passes and their order have to differ.

- The comparison is of the result: words, places of glyphs, line and page breaks, what a chapter hands to the next one, and findings.
  Each public chapter, book and stored case is written as the document tree of 1.x and compared field by field.
- False convergence shows without 1.x. An edited book has to equal the same book composed from nothing, and with one worker or several.
- `Statistics` tells the passes and the work of each composition, and whether the passes reached a fixed point.

**Cost.** A pass that is made for nothing is not found by a comparison. The measurements of [BENCHMARKS.md](BENCHMARKS.md) find it.

## 438. Formulas are read and measured with the steps of MathJax

Status: accepted (2026-12-27), #2770.

The first native reader covered a small grammar. In a list of 428 formulas it refused 158, among them common commands and most of `\ce`.
Adding commands one by one would not give the spaces and sizes of 1.x.

- The reader repeats the steps of MathJax 3.2.2, which 1.x runs: the same stack of items, the same passes over the finished tree and the
  same classes of atoms. The drawing repeats the way MathJax measures its elements. No JavaScript is run and there is no new dependency.
- The names of commands, delimiters and environments, and the rules of mhchem, are two text tables that
  [tex-macros.mjs](tex-macros.mjs) writes.
- The tree keeps, beside the MathML, what TeX knows of each element. The equations of Word need it to pair brackets and to find the end of
  a sum.
- Input length, nodes, nesting and drawn glyphs have limits. A formula past one of them, or that cannot be read, keeps its source in red
  with a `math-error` warning, and the rest of the document is set.
- Where 1.x loses ink or moves it out of its box, the native drawing stays. These are the borders of `\fcolorbox`, `\bbox`,
  `\underbracket` and `\overbracket`, a root with a long index, `\mathtip` and `\texttip`, and a bar or bracket alone in a script.

All 983 formulas of the public books, recipes and guides have the MathML, the size and the drawing of 1.x, except one that 1.x refuses
too. `math_reference` keeps the answers of 1.x for 854 cases, with their Word equations. In 21,317 damaged formulas, of which 1.x refuses
15,742, 9 have other MathML and 1 is refused here alone. In a release build the 983 formulas are read in 16 ms and measured in 23 ms;
1.x takes 1,531 and 3,588 ms.

**Cost.** Proof trees were refused until decision 442. Input that 1.x rejects, such as a bare `&` inside `\text`, is now rejected here too. The
unnumbered `multline` kept the width of 80 em of 1.x until decision 557 (#2781).

## 439. A long job is cancelled by ending its worker

Status: accepted (2026-12-27), #2450.

Protocol 1 has no command to cancel. A call through the bindings is synchronous, and the thread that made it cannot ask for anything else before it returns. So a job that may be cancelled has a worker of its own, and ending the worker cancels it.

| Host | What ends a job | When |
| --- | --- | --- |
| WASM, in a browser or in a Node worker | `worker.terminate()` | At once, inside the call |
| Node addon in a worker | `worker.terminate()` | When the call returns. No result is delivered |
| Python and C | The end of the process of the job | At once |
| Rust | The `CancellationToken` of `compose_with` | At the next check of the engine |

- The sessions of that worker, their fonts and their memory go with it. Sessions of other threads go on, also with the same compiled module.
- A cancelled job leaves nothing to continue from. The session that a reader edits must not be in a worker that the application may end.
- Node cannot stop native code. The addon works on until its call returns, but it does not hold the other threads. An application that must stop at once uses the WASM module or a process.

**Not chosen.** A `px_cancel` that another thread can call would need a list of tokens shared by all threads and a new function in the ABI. A browser could not call it, because each worker has its own instance of the module. Calls that return in parts would make every client keep the state of a job. Either can be added later as an optional function, without a new protocol number.

`rust/migration/session-cancel.mjs` checks the contract on WASM, on the addon and in Chrome. Python and C processes are not part of the check.

## 440. A section that starts below the head of a page changes the sheets on the next page

Status: accepted (2026-12-27), #2624.

A heading style can have its own margins, columns, body style and palette. In 1.x a page has the geometry of the section of the first
block on it. The native engine changed sheets only at a page break, so a section that began in the middle of a page kept the old ones.

**Decision.** A styled heading below the head of a page starts a new run of text with a door: the state of the manuscript at that point.
Runs joined by doors are settled together (`layout/flow/joints.rs`). The engine places a stretch of pages of one geometry, with the text
that follows measured for these sheets. It finds the first page that another section heads, cuts there, breaks the rest of a divided
paragraph, box or table for the new sheets, carries the objects that wait, and goes on. Two pages of the text that follows are measured
first, and more only when no turn is found. A book without such a section does not take this path.

- Notes at the foot stay with the text that cites them. Notes at the end of a chapter are measured when they are placed, for the sheets in
  force there. The start of a section carries the notes called so far and the chapter-end notes still to be set.
- Pages that a manual break adds for parity keep the sheets of the text before it. The page it lands on has those of the text after it,
  blank or not. A break at the end of the book leaves its page on the sheets of the section.
- Text that a section sets on the open page is pinned: an edit in it places the text again instead of starting from the stored lines.
- A hidden heading has lines of no height in a list of its own (`title_lines`), so that readers of the visible lines do not print them. A
  page with only hidden headings closes at 0, and the text after a hidden heading returns to the baseline grid. This replaces the point
  about hidden headings in decision 342.
- A level band of columns with no grid line above its foot gets no cut. Short columns that open with a drop cap are then level as in 1.x
  (#2619).
- A column break in an empty column does nothing, as in 1.x.

**Differences kept.** In 1.x a whole paragraph that opens the first page of the new sheets keeps the measure of the page before, and its
lines can run up to 316 px out of the column. Here it is measured for its own page. Decision 452 has
the rules of hidden headings and of figures left before a title.

**Cost.** An edit in a chapter with such a section usually composes the chapter again, and in the worst case the book. A book that
alternates sections on every page takes about four times as long as a plain one of the same length. A page that starts with the rest of a
note, or of parallel columns inside a box, keeps the earlier sheets for one page more.

## 441. Text from right to left in a tagged PDF is written in its own order

Status: accepted (2026-12-27), #2776.

The native writer put one ActualText around each right-to-left run and wrote the runs as they are painted, from left to right. Poppler,
PDFium and Acrobat turn such a replacement round (#2417). The marks of a cluster had no Unicode value, so PDF/A and PDF/UA checks failed.

**Decision.**

- The runs of a line with both directions are written in the order of the text. Inside a word the glyphs go from left to right, also when it
  is set in several styles.
- Each glyph has its own characters in `/ToUnicode`. A glyph that adds none maps to U+034F, and the glyph of the space always reads as a
  space. No private code points are used.
- ActualText covers one cluster, and only where the map does not read back, a mark is raised or a kashida was added. The same holds for the
  left-to-right words of these lines.
- Only the PDF asks the paint stream for this order. The screen, SVG and rasters keep the visual one.
- Words in another language than their paragraph are a Span with `/Lang`, inside the link when they belong to one. A tag that names no
  language is not written.
- A picture of a design without a description is an artifact, and the warning stays. A chapter in a list of figures or tables links and refers
  to its heading.
- A comic balloon with right-to-left words is read from its glyphs. Sound effects and the other balloons keep a replacement text.
- The page number of a contents row is read with a space before it, as in 1.x. No glyph stands for that space.

**Differences with 1.x.** A passage names its language on its paragraph, which 1.x does not do. 1.x writes a language tag as it was typed,
and a parenthesis in it gives a file that veraPDF cannot read.

**Checked.** In 99 public books, and in the 53 that failed before, veraPDF accepts PDF/A-2u, PDF/A-4, PDF/UA-1 and PDF/UA-2, except for the
guide: it sets U+25CF and U+25CB in a face that lacks them, as in 1.x. In an Arabic book of 2,700 pages Poppler finds 831,487 of the 832,097
words that it finds in the file of 1.x; before, it found 24,483. That file is 12 % smaller and takes the same time. The painted pages are the
same to one level of 255 at 100 dpi.

**Cost.** A rotated or vertical run from right to left still has one replacement for the whole run, and Poppler turns it round.

## 442. Proof trees are balanced with measured widths, as in MathJax

Status: accepted (2026-12-27), #2782. Replaces the refusal of proof trees in decision 438.

MathJax moves the parts of a proof tree after it has read the formula. It measures the premises, conclusions and labels, and adds positive
and negative spaces so that each line is only as wide as it needs to be.

- The reader keeps finished premises on the environment. A separate pass then balances the tree at the same point as MathJax, between the
  joining of relations and the bold letters. It asks the drawing for the width of a part, at 16 px per em. Other formulas skip the pass.
- Table sizes are added in the order in which MathJax adds them. The spaces are rounded to three decimals, and another order of the same sum
  can change the last one.
- Word receives nested matrices, the same equation as in 1.x. The lines of inference are not in it.
- Nemeth braille refuses a tree with an inference, and the TeX source is written with the usual warning. 1.x writes the conclusion and the
  premises one after another, which reads as a product.
- A sequent without an inference is set. 1.x stops with an error there.
- A tree after `\Large`, `\tiny` or `\small` is scaled as a whole. In 1.x its balancing spaces keep the main size, and the parts leave
  their lines.
- There is no double line, because MathJax 3.2.2 has no command for it.

**Cost.** The nesting limit of formulas allows 21 inferences one above another, or about 18 with labels and tall premises. A higher tree
keeps its source with a warning. Raising the limit would need more stack for every formula. Spaces are always measured at 16 px per em, so
lengths in px can leave a part slightly off its line at other sizes. In 1.x that measure depends on the formula drawn before.

## 443. The package of an EPUB says what is in it, and a book for Kindle keeps its outlines

Status: accepted (2026-12-27), #2776 and #2772. Adds to decision 436.

- `dc:date` is a W3C date or is absent. A date in words is read as `Date.parse` does, for the day it names. 1.x wrote the day before east of
  Greenwich.
- `svg`, `mathml` and `scripted` are read from the markup of each document, as in 1.x, and no longer from the kinds of block it holds.
- A page mark never cuts a word with its reading, a formula or an inline object. It goes after it, and after the passages that end there.
- An empty book has one page, with its mark and an entry in the contents.
- A line of a diagram with a character that no face of the book has stays as text, for a face of the reader. The other lines are outlines.
- Letters from right to left are outlines, and not private codes shown by `::before`, in a book for Kindle. 1.x has no setting with that
  name, so any of these is taken as the sign: `kindle_panel_view`, `epubGeneration.images.convertWebp`, a fee setting in
  `epubGeneration.delivery`, or a print version with a `kdp-` binding. The options `--marketplace` and `--convert-webp` set two of them.
- Any other book that uses the codes reports the note `epub.lettersInStyles`. It does not fail `--strict`.
- The titles in the contents leave out the codes of formulas and chips. A call of a note in a cell does not repeat an id.

EPUBCheck 5.4.0 reports nothing for the 591 public books, fixed and reflowable. That run left out the fonts of the Arabic books that were
looked at, so the private codes were checked on Alf layla.

**Cost.** For Kindle, Alf layla takes 117.1 MB and not 33.1 MB. A book sold only on paper by KDP also gets the larger file. In a line that
stays as text, the words that the book could draw also use a face of the reader.

## 444. Links of code numbers, the panel view of Kindle and links that emphasis crosses

Status: accepted (2026-12-27), #2777 and #2772. Replaces the last point of decision 385.

- The number beside a line of code leads to the item that explains it, in HTML and EPUB, fixed and reflowable. The link is hidden from
  assistive technology and is not a tab stop, as in 1.x: the number is read at the item. A mention (`:conum`) and an address such as
  `#lst:name-3` lead to the line. This needs a listing with a name, and the item has no link back, as in 1.x. In fixed pages these links are
  empty boxes over the drawing.
- A mention inside a link or a note also leads to its line, in the PDF too.
- The EPUBs of 1.x lose these links: the fixed one writes them without an address, and the reflowable one leads only to the page. That is a
  fault, and every native format has them.
- The panel view is the export option `kindle_panel_view`, off by default and without an option in the command, as in 1.x. Each panel has an
  area to touch and a hidden copy of the comic, as large as fits. A panel across a spread has them on the page that is read first. The
  package gets the four metadata entries of 1.x.
- Regions are percentages of the page in whole pixels, because that is the size a reading system uses.
- A link to `#` stays a link in HTML and EPUB. The PDF has none, as in 1.x.
- Emphasis can start inside a link and end after it, or the reverse. The parser then puts marks in place of the brackets of the link, reads
  the emphasis over the whole line and gives each run its link. Source positions stay exact and the time stays linear.

Six comic recipes have the areas, targets and metadata of 1.x, and the links of the three recipes with code numbers are the same.

**Cost.** A comic page grows by a copy of its drawing for each panel, which is why the option is off. The panel view was checked with
EPUBCheck and against 1.x, and not on a Kindle.

## 445. Fixed HTML has the structure of 1.x over the drawn page

Status: accepted (2026-12-27), #2449. Replaces what decisions 380 and 388 say about the markup of the switcher.

A program or a style sheet written for the HTML of 1.x must work with the native output.

- The ink stays an SVG drawing, hidden from assistive technology. The transparent text over it has the names of 1.x: `pt-page` with `pt-p-N`
  and `data-page`, `pt-block` with `data-block-id`, `pt-line` with `data-block`, the ids `pt-a-`, `pt-res-` and `pt-fn-`, and one span for
  each word.
- Elements are those of the content (`p`, `h1`, `figure`) and not `div`, so the outline of the document is real. A selector that names `div`
  fails.
- A word in a line whose widths are all known stays in the flow of the line and is moved to its ink, because a browser finds a phrase only
  among words in the flow. Other lines have `data-apart`, and their words are placed one by one, as in 1.x. A right-to-left word is placed
  by its right end.
- The `line-height` of a line puts the baseline of the text on that of the ink, from the metrics of the face that the page carries.
- Faces for this text are subsets, one for each family, weight and slant, shared by all the versions. Only faces that may be redistributed
  are written. Joining scripts use a font of the system.
- A picture is an `img` if nothing lies over it or cuts it. If not, it stays in the drawing.
- Files shared by the versions take the names of 1.x, from the names of the resources and faces.

The 116 tests of the 1.x command pass on the native one.

A box, a listing or a table takes a new block number after each cut, and what is in a box inside another counts with the outer one, as in 1.x.
In a project of loose files, a picture beside the page has the name of its resource. Two resources with the same bytes share one file.

**Not taken from 1.x.** Mirrored pages (`pt-flow`), the ids of MathJax, the gaps in the numbers that discarded attempts leave, places in pixels (pages scale, decision 379), and hyphens and
kashidas in copied text.

**Cost.** `index.html` grows by 4 to 13 % in the books measured, and is larger than that of 1.x because the outlines are in the page. The
single file of a small book is smaller, because its faces are subsets.

## 446. Calls of notes outside the running text, and the licence of downloaded fonts

Status: accepted (2026-12-27), #2783.

The native reader took `[^id]` for the call of a note in every inline text. In a cell, a caption or a label nothing resolves that call, and
an internal character reached the page and the files. In 1.x only the running text has calls. Separately, the native command withheld every
font of the shared cache, so EPUB, HTML and Word lost their text fonts.

- Calls are read in body text, lists, quotations, verse and exercises. Cells, captions, notes of a resource, figure labels, chips, balloons
  and affixes print the characters. Headings and design texts never read calls. 1.x leaves its internal character in a figure label.
- Formulas, code, calls and references are read before the emphasis around them, as in 1.x. A raised or lowered text does not cross another
  mark of its own kind.
- The words of a cell keep their links, code and formulas after a cut of the table.
- A family of Google Fonts can go into a publication, since that catalogue has only open licences. A family that only Fontsource has needs an
  open licence in its record or in the font file.
- A face from `--font-dir` or `--system-fonts` goes in only when the file names the SIL Open Font License, Apache 2.0 or the Ubuntu licence.
  1.x embeds these faces without asking. The native command stays stricter, because a font of unknown licence must not be handed on.
- `redistributable: false` in `customFonts` wins over all of these, also for the faces of the program. A family without files is set in the
  faces of its `fallback`, with the note `fontStandIn`.

**Consequences.** EPUB, HTML and Word files of books with library fonts carry them and are larger. A program that registers its own fonts
keeps full control: `FontDescriptor::inspect` does not change, and `with_stated_licence` is a separate step.

## 447. The findings of a book keep the names, values and order of 1.x

Status: accepted (2026-12-27), #2680. Adds to decision 370.

- The order is by chapter. In a chapter, the findings of the text come first, by position, and then those of the finished pages in fixed
  groups. Findings of the whole book are told with its last chapter. The groups are one table in `src/tree/order.rs`.
- Three stored references hold what 1.x says: `books.json` (published books), `samples.json` (findings of the text) and `layouts.json` (small
  books, in the faces of the command). Together they cover 138 of the 140 kinds. The other two depend on the host: `citationsUnavailable`
  needs an engine without citations, and `fontFallback` the font set of a browser. A generator writes each reference, and nobody edits one.
- `findings/replay.mjs` and `replay.py` compare both engines on every published book, whole and by chapter. They are run by hand.

**Kept differences.** A missing character names the face that draws it. A finding has a source range where 1.x gives none. An empty caption
points at the line that places the figure. Room for Arabic marks is measured on outlines and not on painted pixels, up to 0.22 em apart. A word of a design is
divided at its written hyphen before a letter is cut. Characters in chips, comics and readings are checked too.

**Faults of 1.x that are not copied.** The end of the range of `[@id]`, the page of a floated table made from text, the empty range of an
arithmetic grid, and the overflow of a number in a narrow column.

## 448. Formulas of the publications to read are drawings with MathML beside them

Status: accepted (2026-12-27), #2784.

The native writers gave a formula as its TeX source, so a reader saw `\frac{a}{b}`. 1.x gives a drawing for the eye and MathML for assistive
technology.

- One module, `publication/reader/formulas.rs`, writes the formulas of EPUB, HTML and course packages. It takes the formula laid out for
  print and writes its outlines as SVG in em units, so it follows the size and colour of the text. The MathML beside it is hidden from the
  eye. In fixed pages the ink stays in the picture of the page. `math.output` and `math.altText` choose the form, with the markup and the
  class names of 1.x. A course follows the setting of the EPUB.
- MathJax writes values that the schema of EPUB does not have, and EPUBCheck also rejects them in the books of 1.x. `math/schema.rs` changes
  each one to the nearest valid value, or leaves it out. The MathML of JATS and BITS keeps the form of 1.x.
- A link in a formula follows the rule for links in the text, so scripts and local names are left out. An empty formula writes nothing.
- The answer key of an exercise names a formula by its TeX.

**Faults of 1.x that are not copied.** `math.fontSizeScale` is lost in displays, links on formulas are lost, the reference to an equation
leads to the page, an element stays empty when maths is off, a formula that cannot be read is a black box, and a formula in a chip of a fixed
page is its source.

**Checked.** The 21 public books with formulas have the formulas and the MathML of 1.x, except for the values above and spoken names.
EPUBCheck reports nothing for them in both layouts.

The names of formulas in words are in decision 451. Nobody has yet looked at these files in a reading system.

## 449. MathML in the text becomes TeX before the text is parsed

Status: accepted (2026-12-27), #2788.

A pass between the glossary and the marks replaces each `<math>` element with `$…$` or `$$…$$`, as in 1.x. From there it is a formula like
any other: one parser, one drawing and one numbering.

- The pass is one more layer of the text projection. A formula keeps the place of its whole element, so an edit, a selection or a finding
  points at the markup of the author. The formula can come from the value of a variable, because the pass runs after conditions and
  variables.
- The converter is a small strict XML reader and a writer of TeX, with no new dependency. Markup that is not well formed stays as text.
- The findings `mathmlInvalid`, `mathmlContentOnly` and `mathmlElement` come from the text as written, with its hidden versions, as in 1.x.
- `markdown.mathml` turns the reading off. It is on by default. Titles in the contents, and captions and cells of manifest resources, are
  not read, as in 1.x.
- An element nested more than 200 deep stays as text. The reader does not go back over the text, so its time grows with the length.

**Differences with 1.x.** A hexadecimal `mathcolor` is written in the RGB model; 1.x writes a model that its own TeX reader refuses, and the
formula prints as an error. An entity number that is no character stays as written, where 1.x stops. A formula that ends the document has its
real end. JATS and Word have the formulas that come from a variable, which 1.x leaves out.

**Checked.** In 100,000 generated and damaged texts the TeX, the places and the problems are those of 1.x, except where 1.x itself stops. 260
cases are in `migration/mathml/cases.json`. In 325,000 random edits the pages were those of a new composition.

**Cost.** The drawing has the differences of the TeX engine (decision 438). Content MathML is reported and not converted.

## 450. Untidy and damaged manuscripts are read as in 1.x

Status: accepted (2026-12-27), #2787.

The native reader refused or changed manuscripts with odd spaces or with marks that nothing closes. Some ended the book with "unresolved
Markdown construct", and some words took many seconds to set.

- One module, `markup/edges.rs`, defines white space as JavaScript does: that of Unicode, without U+0085 and with U+FEFF. Every line that
  opens or closes a construction uses it. The shared parsing kernel, which 1.x also uses, does not change.
- A mark that nothing closes stays in the text as written. It never stops the book.
- The call of a note without a definition sets the area of the notes with an empty note, as in 1.x.
- A word with many letters and many places to break (more than 120,000 when multiplied) is measured in parts, so that the time no longer
  grows with the square of its length. Its kerning can differ slightly from 1.x.
- A debug build of this workspace lets the numbers of the shaping library wrap, as a release does, because a damaged font stopped it there.
  An application that builds the crate in debug needs the same setting.

**Faults of 1.x that are not copied.** It loses the underscores of `a _ b _ c`, a citation after `_`, and words when links, citations and
marks are nested. A lone carriage return in a line keeps it from reading a heading.

**Checked.** 412 of 414 documents with odd spaces give the blocks of 1.x (`migration/stray-spaces.json`), and 4,709 of 5,000 damaged
manuscripts. No public chapter that was equal has changed.

**Cost.** A very long Arabic word with slashes or hyphens still takes time in the square of its length (6,000 letters, 1.8 s), in the shared
kernel. A comic panel with hundreds of balloons takes some seconds in a debug build, since its search must give the places of 1.x.

## 451. Formulas are named in words by native rules

Status: accepted (2026-12-27), #2789.

With `math.altText: speech`, 1.x names a formula in words with the Speech Rule Engine 4.1.6, a JavaScript library. The native engine gave the
TeX and a warning.

- `math/speech` builds the semantic tree of that library from the MathML that the engine already writes, and interprets the rules of the
  library, which are kept as data. Nobody rewrote them by hand: 14 sets would be hard to check and to update.
- `migration/math-speech-data.mjs` asks the library for its rules, words and numbers, and packs one section for each of the 13 languages.
  A section is opened when a formula is first read in its language, so a book without speech never opens the data.
- ClearSpeak exists for English only. The other languages take MathSpeak, as in 1.x. A language without rules keeps the TeX, and the
  findings of the book say so. So does a formula that the rules cannot read, or that is nested more than 400 levels.
- The words go in the `alttext` of the MathML, in the name of a drawing written alone and in the alternative text of a tagged PDF. An EPUB
  declares `describedMath`.

**Faults of 1.x that are not copied.** Fixed HTML and fixed EPUB never load the speech engine, and the formulas in the cells of a table keep
the TeX in a PDF before version 2.0. The setting applies there too.

**Checked.** The 1,142 formulas of `math_reference` give the words of 1.x in the 14 sets of language and style (`tests/math_speech`). Two sets
of 3,518 and 13,152 formulas that nobody used while writing it also agree. The control character U+0085 is the one known difference.

**Cost.** The data adds 328 KB to the archive of crates.io, which has 10,265,542 of its 10,485,760 bytes. The first formula of a language
takes 0.8 to 2.5 ms, and the next ones 0.1 ms at most on average. MathSpeak takes time in the square of the letters with scripts in one row
(1,000 letters, 180 ms). The library is under Apache-2.0, and its licence travels with the data. Euro braille is not included.

## 452. Closing bands, parts, hidden titles and vertical pages follow the page rules of 1.x

Status: accepted (2026-12-27), #2785.

Small documents made at random showed rules of 1.x that no public book uses.

- Headings before a part, and formulas, tables and chapter-end notes in the band that closes a section, are level as in 1.x. A part followed
  by a page break takes one page. Text can stand on the page of a part.
- A hidden heading with `span: page` opens a page, as a visible one does.
- Objects that wait when a title or a part opens a page with other sheets take the sheets that follow. A page break before the title still
  belongs to the old section, and the objects go under it.
- Figures, tables and boxes of vertical pages have the places and the notices of 1.x.
- A title with nothing above it but a page-wide title stays in its column when the band is short, since there is no better place. Such a
  chapter could not be composed before.
- A box that floats after a part stands on the next page, never over the title of the part.
- Titles at the head of a column that objects made short go on with their box when only a longer column holds both.
- Chapter-end notes take the measure of the column or of the part page they stand in.
- The definition of a note between two items does not end their list.
- A box on other sheets than those of its section is pinned for editing. The book keeps its text at the measure of the section, so an edit
  in it cannot start from the stored lines.

**Faults of 1.x that are not copied.** It gives up raising a closing cut when another band of the document does not settle in four passes,
and here each band is settled by itself. Its guard against endless loops can leave one line at the foot of a column. It can cut a band
between a title and its text after hidden page-wide titles. In a vertical page it lets the rest of a box run off the paper.

**Differences kept.** When the last chapter-end note has two or three lines, the empty column beside it has another height. A box that may
divide at the end of a chapter in two columns can be cut at another line.

**Still different.** Some objects that wait across sheets of different layouts take another place.

**Checked.** Of 330 documents of each kind, compared before and after: headings before a part 38 and 0 different, formulas 143 and 2, tables
19 and 2, page-wide titles 25 and 0, parts and breaks 90 and 0, chapter-end notes 77 and 19 (the review then made 23 stored cases in a column and a half agree), vertical text 161 and 1, objects before a title
138 and 0. The cases are in `migration/openers/chapter-rules.json`, and `float_edits` edits the same chapters.

## 453. Whole books follow 1.x in the limits of their trials and in what crosses the side column

Status: accepted (2026-12-27), #2680.

The differences that whole books still had came from a few rules, and not from the measures of the text.

- A paragraph tried with a line more or fewer, to fill a short column, may not be looser than its loosest line now, nor leave more lines
  ragged. The limits are part of what a kept trial is compared with, so an edit gives the pages of a new composition.
- An object as wide as the page takes the foot of the side column too. It takes its place in the order of the text, and waits if the side
  column has no room.
- Text in joined scripts, and text whose brackets take their script from a code, is planned as a whole paragraph with the costs of other
  text. A word whose style changes between joined letters keeps the forms of its letters.
- A heading takes whole lines of the grid only in the text itself. In a box or a frame it has its own height, and its indents in em count in
  the text size there.
- In the frames of composed pages no rule ties words, citations or operators.
- The drawn parts of an exercise in vertical text are measured along the line and turned with it.
- An upright table that is too deep for its column waits for another. No cut makes it less deep.
- The caption of a strip is aligned in its whole measure, also on a page read from the right.
- Lines set without optimal breaks do not divide a word at its signs, and a long word with signs shows the hyphen of its division.
- A number or a text in the place of a section of settings is an error or is ignored. It stopped the program before.

**Not copied.** In some openers 1.x leaves a column empty when it moves a figure after a page-wide box.

**Checked.** `don-quijote#en` (148 pages) and `corporate-fifth-ink-report` (8 pages, two languages) have no page that differs. The guide has
the page counts of 1.x in Arabic, Russian, Greek, Japanese and Chinese, with 7, 3, 3, 22 and 21 pages that differ in some value. 1,500
damaged documents were read without a panic.

**Still different.** Some closing pages are one line higher or lower, and vertical guides record other sizes for floated tables and score
boxes. A ligature divided by a change of style is set as two joined letters, 2 to 3 px wider.

## 454. A frame of a composed page treats each kind of content as a box does

Status: accepted (2026-12-27), #2786 and #2474.

- A heading with a design is set in a frame as in a column of text. It takes the larger of its design, its least height and the lines of its
  title. It does not open a page and does not span one. Elements that hang from the paper still stand on the paper when the frame is turned,
  mirrored or scaled. When a story is measured again, the design is prepared again with it.
- A box or a listing that does not fit is divided, also when the story goes on in a frame of another width, and its rest is broken again for
  that width. This corrects decision 392. Decision 457 does the same with groups of columns.
- A line of code that turns over is kept whole when another cut fits.
- A column break of the author ends the frame, however little stands before it. A page break does nothing there. Room asked for at the head
  or the foot of a column is dropped.
- A figure cited in a frame and the notes called in it leave the frame, and are set in the direction of the page.
- A frame with a writing mode of its own is measured in that mode.
- A stanza is measured with its poem, so an edit above a poem composes the page again. Verse that goes on in a frame of another width, or
  in a frame with smaller text, is broken again for it.
- A frame with automatic height is as tall as the text before the author's column break, and not as its whole story.
- Pictures in a frame of several columns get smaller too. With `preferContinue: false` a story that goes on keeps their full size.

**Differences kept, because 1.x is at fault.** In a frame read from the right, captions, notes, contents and index rows start at the right.
Pictures and tables in a vertical frame of a horizontal page stand upright. Anchors and line numbers of a vertical or scaled frame are given
where they are on the page. A display formula beside an obstacle takes the room that is left. A score in a frame that shrinks gets smaller.
Verse is centred again in a scaled frame. A design is measured in the writing mode of its frame, and text that overflows a frame is printed.
A column break of the author in a box that goes on to the next page opens one page, where 1.x opened 18. Code that goes on in a narrower
frame is broken again and loses no word.

**Still different.** A table too large for a vertical frame settles on another scale.

**Checked.** Of 3,807 cases, 141 kinds of content in 27 kinds of frame, 3,587 have the tree of 1.x (2,817 before). The others are the
differences above and those that vertical text also has outside a frame. Of 1,400 frames with
content chosen at random, 1,224 agree. 91 trees are stored in `migration/tree/composed-sample.json`.

## 455. Text keeps clear of holes in every direction, and `wrap` gives the notices of 1.x

Status: accepted (2026-12-27), #2680.

This completes decisions 343 and 348.

- Lines keep clear of a hole on both sides of its leaf, from left to right, from right to left and in vertical text. The hole is compared
  with the columns on the axes of the text, from the head of its own page. With mirrored margins, a vertical page does not start where the
  one before it does.
- The rest of a paragraph with tightened lines could go for ever between an object and a hole further down. The rest is now set beside the
  hole on the second try.
- A box with text beside it is no block of its column. What follows it at the head of a column has no space above it, also code, divided
  boxes and divided tables. A block that is not divided goes on to the next column when it has no room there.
- `textWrap` gives the reasons of 1.x: `tooNarrow`, `fewLines`, `moved`, `verticalText` and `noContour`. It names the page where the text
  was. A break written by the author is not a move.
- In a frame of a composed page, an object with `wrap` keeps its width and its side, without text beside it, and frames do not avoid
  holes. Both are as in 1.x.

**Not copied.** 1.x compares the hole with columns that are not mirrored, and prints over holes on pages read from the right and on vertical
ones (#2794). It lets a box with text beside it run off its page, and names a floated box by an internal number.

**Still different.** At the foot of a closing band the native engine tells `tooNarrow`, and 1.x is silent. A tall picture that comes first
under a hole at the head of a column can pass the foot of the text by some pixels. 1.x prints it over the hole.

**Checked.** 8,480 chapters made at random were edited, and each edit gave the pages of a new composition. Of 250 chapters with `wrap` in one
and two columns, 224 have the lines of 1.x.

## 456. Closing pages, and what the trees of the public chapters record

Status: accepted (2026-12-27), #2680.

The causes of the 58 public chapters that still differed were checked again, one by one.

- A chapter is cut level by the height of its text before balancing, and that first cut is remembered for the band that ends it. Room that
  balancing added is not content. A cut is raised once.
- A closing cut at the foot of a column counts as no cut. A paragraph too short for its orphans and widows may part under a cut. A closing
  box settles on the last line of text beside it.
- A round of balancing may leave fewer pages at the end when only floated objects stood there.
- A word wider than its place, in a matching exercise or in the title of a design, is cut at the last no-break space that fits, then at a
  syllable, then between letters. Thai titles end their lines where their words end.
- A list beside an exercise keeps its margins.

**Not copied.** 1.x loses a closing cut because all the cuts of a chapter share one series of passes. It measures the centre of a face
without 中 from an empty glyph, measures some words in bold and paints them regular, draws round dots as ellipses, breaks a Thai word
inside, and divides highlights in more than one way.

**Still different, without a proven cause.** Kerning at the edges of a link, the source of one block in two chapters, and some marks for
the layout of glyphs in five.

**Checked.** 392 of 431 public chapters have the tree of 1.x, 198 of the 222 Spanish ones and 171 of the 252 chapters of the guide in
twelve languages. Of 1,600 random chapters in two columns, 1,581 agree.

## 457. Empty chapters, parts, listings, tables and groups of columns are divided as in 1.x

Status: accepted (2026-12-27), #2785.

- An empty chapter takes a page. A part inside a chapter ends the page before it and opens its own.
- A listing may be divided between the turned-over lines of one line of the source. An empty listing sets a blank line.
- The last rows of a long table may be divided between two columns.
- The overflow of an exercise box names the source of the block that overflows.
- In vertical text, a title and a floating figure at the end, and equal boxes at the foot, keep the order of 1.x.
- In a frame, room asked for at its head is not part of the story, and `:::toc` sets nothing. A story that cannot go on from a later page
  gets smaller in the steps of the first page.
- A group of `:::columns` may be cut between linked frames of different width. The rest takes the width of the next frame. This corrects
  decisions 392 and 454.

- The page of a part has one column with its own width. The rest of its text, boxes and lists takes the width of the column in which it goes
  on. The notes of that page take its width and leave less room for its text. A note too deep for it starts in the columns after it.
- The rest of a long note keeps its lines, and leaves out the columns narrower than them. A part without a break after it does not level
  its rest.

**Not copied.** 1.x never ends a frame right after a group of columns. On the page of a part it moves the content area
and the footer up by the depth of the notes, and it gives an undefined note the source 0 to 0. It keeps room for a `:::space` under each part of a story, and prints
the rest of a story past its frame when the last frame of an added page takes nothing. Here more pages open.

**Still different.** Columns that run beside each other stay together between frames. An empty listing at the foot floats in 1.x only.
Between a quarter and a third of the random stories with groups of columns in linked frames differ in more than the ranges they record.

## 458. Small rules of the text follow 1.x

Status: accepted (2026-12-27), #2790.

- Bold is read before italics in the whole text: `***x** y*` is a bold `*x`, followed by ` y*`. Escaped backslashes, `\::ref`, long addresses
  with `_`, the spaces of verse and formulas that are turned off are read as in 1.x.
- One function reads the terms of the index for the page and for Word, with marks inside marks and directives in brackets.
- Notes come after the text of their page, or of their chapter in a reflowable book.
- A value of the front matter that begins with a sign of YAML is text. A number that is not a year of four digits is not a date.
- A word of a joined script is never divided, not even at a soft hyphen. On the page, a link inside such a word covers all of it.

**Not copied.** 1.x turns a date that does not exist into another one, 1900 for the year 0. Its replacement text for vertical lines read
from the right comes out reversed (decision 441). Its Word files hold the Markdown of a table, and the bare name of a reference that has no
target. In HTML and EPUB it links a whole Arabic word where the author marked some letters.

## 459. JATS and BITS have the bytes of 1.x, unless 1.x loses content

Status: accepted (2026-12-27), #2791.

`rust/migration/export-diff.py` compares the exports of the public books.

- A heading in a frame or a module opens a section that goes on after it. An abstract and the acknowledgments can have sections. In a
  conflict note and in the caption of a supplement a heading is a bold paragraph, because the tag set has no sections there.
- A figure or a table that is only cited stands after the block that cites it. Formulas are counted in the cells, the note and the caption.
- The anchor of a container is a `target` in its first text. In lists, quotations and verse only a cited anchor is written, and so is that
  of a heading in a box.
- A number that replaces a title on the page is the label of its section. A chip writes its words, formulas and references, and a blank its
  first right answer.
- The index and the glossary follow the order of the language, as ICU does: pinyin or strokes in Chinese, kana in Japanese.
- An article keeps the callout marks of a listing if only the configuration turns them on. BITS removes them.

**Not copied (#2793).** 1.x loses diagrams, Markdown tables and the alternate texts of a `:::figure`, does not expand the macros of the book,
starts the numbers at 1 when the book says otherwise, and does not apply variants and variables to an article.

**Checked.** Of 577 books, 522 JATS files and 528 BITS files are the same, up from 437 and 457. The others have one of the causes above.

## 460. A setting changes the page as in 1.x, unless 1.x breaks its own rule

Status: accepted (2026-12-27), #2792.

12,811 small books that change one setting each were composed by both engines.

- A size or a line height of 0 is accepted: the text is there, too small to see. Weight 0 is the lightest cut, but in a code block it is the
  normal weight. A page without width, height or resolution is refused, and so is a body or index text without size or line height, because
  1.x writes lines at infinity or columns of negative width there.
- `avoidWidowsInLists` and `avoidOrphansInLists` also apply when they are false.
- Balancing uses its levers before the closing cut if a column was short, and they stay when the cut comes. The band of a heading in whole
  lines ends with its column.
- Arabic letters are never slanted, also where emphasis is not italic.
- A blank in the pattern of a note call belongs to the call. The line does not break there and does not stretch it.
  The blank after the number at the start of a note keeps its width, and 1.x stretches it with the blanks of its line.
- A break or a space between two headings parts them: the first one settles on the grid, as a heading before text does.

**Not copied.** 1.x slants the Arabic title of a box, against its own rule. It leaves the last band of columns uneven after a fixed number of
passes, measures some letters with a missing glyph, and can drop the balancing of all the pages before a box in the whole page.

**Still different.** Resolutions of 1 and 3 dpi and initials of 40 lines, which no real book uses.

**Checked.** 12,364 books are the same, up from 12,019. 309 differ, 92 are refused by 1.x only, 28 by the native engine only and 18 by both.

## 461. Arabic words with a change of style, and lists that give back their space

Status: accepted (2026-12-27), #2795 and #2680.

- Arabic letters are never slanted. In the reflowable files, where the reader sets the text, an Arabic word in slanted text has an upright
  style of its own.
- A word with two faces is as wide as its letters in those faces. The document tree has it as one piece with its runs. A word in one face
  with two colours is shaped as one word.
- The band of a mark and an overline cover the marked letters only. The label of a chip is read by its first letter. Framed code is one unit
  from left to right.
- In the text of a design each stretch of one direction is measured and shaped alone.
- With `shrinkListSpacing`, a list under a box gives back what brings the box to the grid, and its own top margin.
  The first item gives back no more than its own margin. A closing band is not cut for the space over a list that went to the next column.

**Not copied.** 1.x measures a word of two faces in the face of its longest run, and stretches or squeezes the rest. It lets the reader slant
Arabic. It lets a list rise over the lower padding of the box above, and takes the grid rule of a list from the item being set and not from
the item that opens it.

**Still different, without a proven cause.** Three of 700 random chapters with lists.

**Checked.** Widths and depths with `hb-shape` on the same faces. Of the random chapters with lists, 394 of 400 and 283 of 300 agree, up from
286 and 215.

## 462. InDesign files and courses follow the content of 1.x

Status: accepted (2026-12-27), #2791.

- The writer of InDesign files reads the document tree of the engine and applies the rules of 1.x to stories, frames, styles, swatches,
  pictures and masters. A running head goes to a master only on pages without composed frames, flows or vertical writing.
- A course is made by the reader that also makes HTML and EPUB, and uses the script of 1.x for its exercises.
- The clues of a crossword are read under their direction, and a title that prints nothing is read with its number. This holds for courses,
  EPUB, HTML and tagged PDF.
- A box whose design sets its words is a picture, with the words as its description.
- A table that reads right to left counts its columns from the right. 1.x puts its first column at the left.
- A fixed course has every page of the book, blank ones included.

**Not copied.** 1.x writes internal links of InDesign files as web addresses that lead nowhere, makes empty rows and columns 0.5 pt wide,
numbers cells outside the table, takes the side of a page without its offset, and prints the answers of blanks in the book of the pupil.

**Different on purpose.** A course has one document for each chapter, with the title of its part inside, and 1.x makes a file for each part.
A continuation mark stands in a frame of its own.

**Checked.** Of 556 public books, 278 InDesign files have the content of 1.x, and 442 when its dead links, narrow rows and page sides are
left out. Before, 2 of 400 did. 390 reflowable courses are the same, and none was. In fixed courses the hidden text for reading differs on
purpose, and 443 books differ in nothing else.

## 463. HTML and EPUB files say what those of 1.x say

Status: accepted (2026-12-27), #2791.

A comparison of bytes cannot show which differences matter. `rust/migration/reading_facts.py` reads both files and compares them by subject:
metadata, order of files, navigation, headings, text, links and targets, names of pictures, languages, directions and page marks.

- The contents hold only headings and parts. A book without headings has one entry, its title. A part without words has none.
- A page has its running heads, the back of its part pages, and the readings beside its words. A film in the flow has a link, and one that
  the book carries has the words alone.
- A design picture without a description stays out of the flow and gives a warning.
- Dates in Japanese and Chinese are written as ISO dates only when the month and the day follow the year.

**Different on purpose.** Pages are read in the order of the manuscript and not of painting. The outline of pages has the headings that
span them. Rows of contents, numbers of the index and areas of pictures are links. The mark of a page stands before its first item, also a
figure. Icons, swatches and scores have a name, and Arabic pages declare their direction.

**Checked.** EPUBCheck finds no fault in 1,154 files of 577 books. Among 410 books in English and Spanish, 160 HTML files and 192 flowing
EPUB files have no difference, and none had before. No fixed EPUB is the same, because 1.x leaves out headings and declares less.

## 464. Word files and braille follow the content of 1.x

Status: accepted (2026-12-27), #2791. Adds to ADR 431, and changes ADR 048 on faces for preview and print.

- A Word file embeds the faces that its words use, and no others. Faces whose licence allows preview and print are embedded with a note.
- Styles, lists and captions have the names and values of 1.x. The colours of a part reach its headings, links and labels.
- In the facsimile each text of the opening of a part has a box where the page prints it. A text box is never narrower than its words.
- In the map that brings edits back, the title of a part leads to its fence, and the sides of a match to their items. Answer keys, word
  banks and second copies of a title lead nowhere, because an edit there has no single place.
- In braille a text without cells keeps its line. A citation in a box title or a cell is written as in the source.
  The command writes the date of the day in a PEF file, and the library reads no clock.

**Not copied.** 1.x prints tables, diagrams and links as source in Word, loses vertical designs and writes frames across the spine twice. In
braille it counts from 1 in a book that continues a longer one, and writes nothing for a reference to a heading or a formula.

**Changed later.** Braille left out citations in running text and the list of references in both. ADR 474 writes them.

**Checked.** Each book compared comes back from Word unchanged, except two facsimiles over the size limits of the reader. 351 of 400 braille
files have the bytes of 1.x, and 194 of 218 in other editions.

## 465. A publication that breaks its own standard says so

Status: accepted (2026-12-27), #2448 and #2791.

- Each line of the note of a table is a paragraph in JATS and BITS, and the variants of MathJax become those of the schema. 1.x writes files
  that the DTDs refuse. The 591 public books are valid in JATS Archiving and in BITS.
- An unknown `print.standard` counts as none in the export, the checks before it and the notices. 1.x gives the same warning, and then
  writes a file that claims PDF/X-4 and lacks part of it.
- A picture that asks for a file outside stops every EPUB and course. 1.x stores it. HTML has no check, because a browser loads nothing
  from outside for such a picture.
- A sign without a glyph is a `pdfConformanceConflict` with PDF/A-2, 3 and 4 and with PDF/UA, and stops the export when `onConflict` is
  `error`. PDF/A-1 has no rule about it.
- The option `quality` applies to JPEG. WebP files are lossless.

## 466. A long book is balanced on several threads

Status: accepted (2026-12-27), #2796.

- A round of balancing takes from the last one the chapters whose stretch did not change.
- Before a round, the columns that will ask for a looser or tighter paragraph are known. The workers try those paragraphs, one column each,
  and the segments then propose one after another. The pages do not depend on the number of threads.
- No thread starts for less than 12,000 UTF-16 units of text to try, so typing starts none.
- The chapters of a new book of 64 KiB or more are parsed by the same workers.
- `GlyphRun` and `Glyph` keep their fields. A smaller form would save 18 percent of the memory of a page by calculation, and break the
  public types.

**Not solved.** Placing 4,959 pages takes 6.5 times as long as placing 994, because a longer book needs more rounds. The memory of a long book
did not change.

## 467. Random chapters with wraps, holes, parts, notes and frames

Status: accepted (2026-12-27), #2444 and #2474.

- A figure at the foot leaves free the wrapped object above it and the text beside that object.
- The space of `---` or `:::space` after a wrapped object that heads a column is lost, as at the head of any column.
- A hole that a figure covers does not count as a shape of the column, so the levers work there.
- Titles that follow one another at the head of a column that a figure made short go on together if the column does not hold them all.
- In a level closing band the margin of a box at the foot of a column ends at the cut. The lines of notes count with their own height.
- A part page as wide as the columns has no measure of its own. Before, a chapter with text beside a wrapped object on such a page was not
  composed.
- In text from right to left the mark of a list item goes past the wrapped object with its text.
- The first automatic frame of a chain takes the height of its text at the final size.
- A story that begins on a later page, because the first frame held nothing, does not say that it comes from another page.
- A frame that holds only pictures, tables and boxes with them has no text to make smaller.
- In the document tree, pictures and tables of a vertical frame with smaller text have their place inside that frame.
- The notice of a moved resource looks only at the room of the column just before it.
- The lines of a group of columns count for the least lines on each side of a cut between frames. Empty room at the end of a story is no
  lost text.
- The levers move a formula under an object that heads its column, and no figure of the text. They work on a part page with text after the
  part.
- With `parts.breakAfter` off, a title after the end of a part is outside the part.
- A smaller picture in a group of columns is told in the log of the frame. The warnings of a frame that is too small say that the text is
  printed past its foot, which is what happens.

**Not copied.** 1.x sets boxes over holes when they do not start in that column, prints figures at the foot over wrapped boxes, leaves a title
alone before a wrapped box, turns a table inside a box of vertical text against its own guide, sets captions from the left in frames that read
from the right, keeps the measure of the first frame for code and verse in a narrower one, and makes the text of a story smaller on a page
from which it can go on.

**Still different.** A wrapped narrow box that does not touch a hole still goes under it and can pass the foot. A box can stand over a hole at
the edge of its column. A picture without room under a hole passes the foot. An upright table can be wider than its column inside
`:::columns` of vertical text. A closing box after a covered hole can be 1.6 px lower than in 1.x, without a known cause.

**Checked.** Seven kinds of 200 random chapters with three seeds. With the first seed 1179 of 1400 agree, from 1163 after the first of two
rounds of these changes. In two
chapters of the other seeds the engines no longer agree, because 1.x prints a figure over a wrapped box. Of 431 public chapters 392 agree, as
before. In 27 runs of 200 chapters with four edits each, an edited chapter equals a fresh one.

## 468. Every difference in the findings of a book has a cause

Status: accepted (2026-12-28), #2444. Adds to decision 447 and corrects it.

- A label with an unknown anchor says which label it is (`labelId`).
- A reference in a designed title or in a running head prints its words or its page, also when the page changes. In Word the words are printed
  too. A citation that nothing resolves prints as it is written, and a chip prints nothing there.
- On a later page, a frame does not print its label and title again, and they take no room. If the first page held nothing of the story, the
  frame begins on the next one, with its label.
- The first paragraph of the story of a frame has no indent, as in a box.
- A story that is sent to a named page takes the letters of the frame that receives it. On the last page that it can have, its text gets
  smaller before it is cut.
- An upright picture in a vertical frame that its group cut is as wide as the room that is left.
- The advice to raise the maximum height of a frame is given only if the page has room for that height. On an added page, frames without room
  do not count as part of the group.
- A table that ends a column is measured by its ink when the columns are made level. A table that moved after a box is told.
- When the text has ended, the side boxes that wait go before the side figures cited after them.
- A word divided in a matching exercise points at its side of the pair. The column of the cell says which side it is, because both can have
  the same words. An item with a chip prints the words of the chip.
- Loose lines of a page are told in the order of the text, also when a box stands at the foot.

**After an edit.** A change of the title or the author of the book is printed in the running heads of every chapter. The finding of a comic
panel ends where its text ends. A finding of a diagram goes away with its cause. `random/run.py --edits` now compares the edited book with a
new composition. Before, it compared the tree only with itself, so it could not see these three faults.

**Correction.** Decision 447 says that the marks of Arabic differ because one engine measures outlines and the other pixels. That explains
only a few cases near the limit. Most come from two faults of 1.x. In a book that reads from the right, it puts each word at its mirrored
place but does not mirror its ink, and it paints each word with its stops at the wrong end. So it compares other letters. With both faults
corrected in a test copy of 1.x, each of its reports has one in the native engine.

**More faults of 1.x that are not copied.** It tells of a page-wide title twice, once for lines that it does not print. It adds a hyphen
without its kerning. It gives a smaller scale to a picture that it prints at full size. It loses a side box that does not fit, prints the text
over a title deeper than its page, and prints a box past the foot after many figures that wait. It measures covered text by its natural width.
It does not tell of a table that it tried to divide and then moved whole. The range of a loose line in an exercise starts at the fence, and
the range of an unknown `@id` goes on after the name. It slants the mark in Arabic of a frame that goes on. In a title in capitals, it leaves
the words of a reference in small letters.

**More kept differences.** The words of a syntax error, the page of a finding that 1.x gives without one, and a resource without a type, which
the native engine refuses.

**Still open.** One photo in a frame is made smaller than it needs to be. When the room is an exact
number of millimetres, the last bit of the sum decides the advice in both engines. A figure inside a long box stays in it, and 1.x takes it
out.

**Checked.** 913 of 952 cases of the Cookbook, the documentation and the guide have the same findings, 597 of 617 of the showcase, 1,179 of
1,223 small layouts and 234 of 240 random documents. No case that was equal before is different now. After four edits each, 2,520 random
documents, the small layouts and the 952 public cases have the pages and findings of a new composition. The table with the cause of each other
case is in CONFORMANCE.md. `findings/small.py` makes the small layouts again from the unit tests of 1.x.

## 469. Characters measured one by one are painted one by one, and a mark that hangs is outside the line

Status: accepted (2026-12-28), #2474.

The composer for Chinese and Japanese measures each character alone. The painter joined them in runs and let the face kern them, so kana after
`。` or `、` moved by up to 0.08 em, and justified lines were short by as much. Now characters that were measured apart are also painted apart,
as in the PDF of 1.x (#770).

The comparison of printed pages, with random lines of Japanese, Chinese and Korean, showed four more faults of the native engine. They are
corrected:

- **A mark that hangs takes no part in the alignment.** Centred and right-aligned lines are placed without it, and justified lines do not take
  its width from their spaces.
- **Korean letters count as East Asian beside `*` and `_`.** So `*…*` works with a Korean letter outside and a punctuation mark inside,
  without a space.
- **Korean words stay whole in every paragraph** that keeps words together, also when another word of the paragraph has a hyphen or a dash.
- **A word that has to be divided gets no hyphen beside an ideograph, a kana or a Korean syllable.**

Differences from 1.x that stay:

- In a line read from the right, a mark that hangs can stand at the right. 1.x then counts it in the alignment, and the text sticks out at the
  left. The documentation leaves these marks out of the alignment, and the native engine does so on both sides.
- 1.x can part a Korean word after a closing quotation mark, and puts `…` at the start of a line. Its own rule for Korean forbids the first.
- 1.x paints a box title or a running head as one string with kerning. Here the letters stand where they were measured, up to 1 px away.
- A Korean paragraph with a break inside a word, as after a hyphen, fills its lines one by one. Its lines can end at other spaces than in 1.x.
- 8 of 500 random documents break a justified Japanese or Chinese paragraph at other places than 1.x. The cause is not known yet.

`page-images.py cases` compares the printed pages of both engines as pictures. Of 2,683 requests with composed pages, 248 differ (427 of 5,359
pages). Of 300 random documents with Japanese and Chinese lines, 75 differ, and 160 did before.
[CONFORMANCE.md](CONFORMANCE.md#printed-pages-of-composed-pages-2474) has the causes. The random documents are the kind `cjk-lines` of
`random/documents.py`.

## 470. Every public chapter that differs has its cause, and painted letters are compared too

Status: accepted (2026-12-28), #2444 and #2790.

**Rules.**

- In vertical text, a short number among Latin words lies on its side, as its sentence does. This is also so across a space, an emphasis,
  another style or a sign that touches it. The document tree records it.
- In vertical text, ideographs in inline code and in labels stand upright.
- Digits and Latin letters take no emphasis dots.
- Raised and lowered characters that stand upright keep the baseline of the letters beside them and move to the same side.
- The tone mark of a vertical zhuyin reading stands at the head of the last symbol.
- A formula of its own on a vertical page fills the strip of its line.
- Two digits set in one square are never wider than the square, also in a full line.
- The page of a part has the margins that the character grid gives to the pages.
- A hyphen that divides no line does not stop the kerning of its word, also in a paragraph with a link or a style.
- Words of Thai are measured whole, also beside a style.
- A design text has the room of the letters that are painted, such as Latin parentheses in an Arabic face. For this reason
  `tahqiq-critical-edition` differs from 1.x on purpose.
- A design text with `direction: "auto"` takes the direction of its first letter.
- The ink of an Arabic word counts all its letters, also when it changes its style.
- The full stop after an address of a reference list is kerned with it. If the address is a link, the full stop stands apart, as in 1.x.
- In a citation style, a group that prints text counts as a variable for the group around it (CSL 1.0.2). The IEEE style prints `[Online]`
  again.

**Not copied.**

- With a look of its own for inline code, 1.x gives digits and `…` in vertical text a whole square and paints them over the next letter.
- The PDF of 1.x applies the kerning of some pairs twice, and writes rounded widths, so letters move up to 0.3 pt.
- 1.x paints the number `١.٢` in the wrong order in the label of an Arabic reference.
- 1.x lets a last line of framed words go past its column. The native engine narrows its wide spaces.
- 1.x warns about Arabic marks when two words could meet. The native engine warns only when their ink meets.

**Still different.** Kerning after `。` and `、` beside kana and Hangul, and kerning beside an em space. Some letters of `recipe-card` and
`reading-primer-syllables`, at most 0.5 pt. Spaces of justified vertical lines with several styles, at most 0.4 px. Four Spanish recipes need
faces that the replay does not have. In citation styles, some works without author, date or title are not written as in 1.x.

**Checked.** The same tree as 1.x in 172 of 252 chapters of the guide, 194 of 222 Spanish chapters of the Cookbook, 109 of 147 chapters of the
published books, 392 of 431 chapters of the first comparison and 2,148 of 2,209 stored chapters. CONFORMANCE.md gives a cause, or the word
"open", for each chapter of the guide, the Spanish Cookbook and the published books that differs. A second review tested the main causes with
reduced documents and HarfBuzz; some still rest on earlier decisions. Half of the 2.8 million letters of the guide and the Spanish Cookbook
are at 0.000 pt from their place in 1.x, and 99 percent within 0.089 pt. In 1,090 random documents with eight edits each, the edited document
has the pages of a fresh one; this was done before the last three corrections.

## 471. Blocks keep clear of holes, and jumps, templates, spreads and modules go on together

Status: accepted (2026-12-28), #2444 and #2474. It settles the list "Still different" of decision 467.

- A box, a title or a table stands clear of a hole if a column of this page or of the next one can hold it. It goes to the first such place:
  under the hole, in another column or on the next page. A long table, and a box that may be cut, are divided at the hole. A picture may still
  cover a hole.
- A designed title as deep as its page has its box under the hole at the head of the column, as in 1.x. Its design hangs from the page.
- A title keeps the text or the box after it when a hole takes the room.
- A wrapped object goes under a hole if it touches it. It also goes there if the text between the two would be narrower than the least width
  for text and the object fits under the hole.
- An upright table inside a box or a group of columns of vertical text is divided between the columns, as the guide of Chinese pages says. In
  a box it is measured inside the sides and the title of the box, and the box goes on to the next page with the rest of the rows.
- When several syllables of a word fit in a narrow line but none fits with its hyphen, the word is cut with a hyphen as in 1.x, not between
  letters.
- The room of one upright object in a frame does not pass to the next one. A story that goes from a vertical frame to a horizontal one is
  measured again in the direction of the frame that receives it.
- A story and the modules of the same page go on in the same added page. So does a story that jumps to a named page that already has its own
  story. No story goes on in a frame made for modules.
- Modules that have no room go on whole, also on spreads and in templates whose frames send their text to another template.
- A story that jumps to a named page keeps its columns, and the `page:` rule of a receiving template is followed. Only one half of a spread
  links on.
- After an edit, a page that shows the other half of a frame across the fold is written again when that text changes.

**Not copied.** 1.x prints boxes, titles and tables over holes, while the guide of die-cuts says that text keeps clear of them. It sends
wrapped objects under holes they do not touch when there is room beside them. It lays tables flat inside boxes of vertical text. With
`overflowTemplate` it sends the texts of modules to a frame of a template that has no place for them, and it loses the rest of a story if that
template has no frames. The mark of a story that goes on through `template:` names a page too far, because two frames have the same id, and
the link to the next frame is missing there.

**Still different.** A block that no column of this page or the next can hold clear of the holes still stands over one. So can a box across
the whole page, and a block over a hole of a later `:::diecut` on the back of a leaf. A hole of a page that in the end does not exist can
still move a block. A picture deeper than any column passes the foot in both engines. In a vertical frame that is too small, 1.x makes the
pictures smaller first and the native engine does not. The 1.6 px of a closing box after a covered hole no longer appear; their cause was not
found.

**Checked.** Of the 2,209 stored chapters 2,136 have the tree of 1.x, from 2,148; in the 12 others 1.x prints a title or a box over a
hole and the native engine does not. Seven kinds of 200 random chapters with two seeds. Six kinds have the same counts as before. In chapters with holes 200 of 400
agree with 1.x, from 285: 87 no longer agree and two more do. In 81 of the 87, 1.x prints a box, a title or a table over a hole. The other six
are contacts with the edge of a hole, a hole of a page that does not exist in the end, or a wrapped picture that 1.x moves without need. 1.x
does not finish 16 of the 400 chapters. Chapters with such a block over a hole went from 123 to 1; 1.x has 118. With two more seeds they went
from 130 to 6; 1.x has 128. Of 228 new cases with a jump, a template, a spread and modules, 83 have the tree of 1.x, 134 have the same pages
with other values in the tree and 11 differ because of 1.x; before, none had the tree of 1.x. Of 200 random composed pages 133 have the tree
of 1.x, from 17, and 4 differ in more than values of the tree. 2,285 older composed cases did not change. After four edits each, the composed
cases equal fresh ones. In 28 runs of 200 random chapters five edits leave an old value in the tree; the same five are there without these
changes.

## 472. A paragraph keeps the lines that it gives

Status: accepted (2026-12-28), #2798.

**Problem.** A converter can write where the lines of a paragraph end: `{breaks="28,61-"}`. A number is a place in the text, in UTF-16 units. A `-` cuts a word there and prints a hyphen. A line can have a hash of its text: `28:a1b2c3`. 1.x keeps these lines. The native engine removed the attribute and divided the paragraph as any other.

**Decision.** The native engine keeps the lines as 1.x does.

**Rules.**

- The attribute is read at the end of a paragraph only. If its value has an error, it is printed as text. In list items, quotations, cells and verse it is also printed as text. A footnote does not use it.
- The hash belongs to each line. There is no separate `breaksHash` attribute.
- The lines are kept from the first one on. The first line whose hash or place does not fit ends the list. The words after it are divided as normal text.
- A place does not fit when it is out of order, outside the text, inside a word without `-`, or beside a space with `-`.
- A forced break in the paragraph cancels all given lines.
- Each line is set whole and then justified to its own measure. Tracking helps up to `maxJustifyTracking`. A line that is still too loose is left ragged.
- A line that is too wide starts at the start of its measure in every alignment, and leaves the column at its end. In right-to-left text it starts at the right and leaves at the left. The engine gives no overflow finding for it, because the author chose its width.
- An opening bracket at the start of a given line does not move the line into the indent.
- The engine does not make such a paragraph tighter to save a short last line.
- When the paragraph goes on in another column, page, box or linked frame, the lines still to set are kept. Beside a frame that pushes the text away they are not, as in 1.x.
- The hyphen is painted only. It is not in the text of the PDF, in HTML, in a copy or under the pointer. The document tree marks its line with `givenBreakHyphen`.
- Reflowable HTML, EPUB, Word, JATS, braille and reflowed IDML ignore the attribute.
- The space between an ideograph and a Latin word is not a word space when a line before a forced break or a given line is justified.
- In the document tree of a right-to-left page, a space without width stays after its word.

**Kept from 1.x, but it looks wrong.** With a drop cap, the places count from the letter after the initial. Places written for the whole paragraph normally do not fit, and the paragraph is divided as normal text.

**Not copied.**

- When a justified line is too wide even without spaces, 1.x lets its words overlap. The native engine sets them side by side.
- In columns of two widths, 1.x can move a paragraph to the wide column and leave its lines at the narrow measure, or the other way round.
- 1.x prints given lines over a frame that pushes the text at the left.
- 1.x can cut an emoji in two halves.
- 1.x gives a line a source place one unit late when a written hyphen follows the given one.
- After small capitals, 1.x prints a smaller hyphen. The native hyphen has the size of any other hyphen.

**Still different.**

- The source range of a box, a frame or a note ends after the attribute. In 1.x it ends before it.
- With extra spaces around the attribute, the source end of the last line is 1 or 2 units away.
- An underline or a strike also covers the hyphen.
- In a justified Arabic line with tracking, digits can stand up to 2.4 pt from their place in 1.x.

None of these changes where a line ends.

**Shared kernels.** The parser leaves the attribute in the text of the paragraph, and the engine reads it there. No kernel, dependency or public function changed.

**Checked.**

- 135 cases are stored with the values of 1.x: 39 in `chapter-rules.json` and 96 in `tree/breaks-sample.json`.
- 1,450 random documents in Latin, Arabic and Japanese were compared with 1.x, after a first set of 185. In 105 of the 1,450 the attribute adds a difference. All were sorted by class, and the classes are the ones above, a rounding tie, or small differences in the tree that move no line.
- 503 public chapters and 1,450 random documents without the attribute give the same bytes as before.
- After random edits, a document always has the pages of a new composition.
- The text taken from 150 PDF files has no given hyphen in it. Only text that runs off the page is lost, and 1.x loses the same.

## 473. An edit knows what the composition before tried and what each chapter asked for

Status: accepted (2026-12-28), #2444.

**Problem.** After an edit, the pages, the document tree and the findings must be those of a new composition of the same text. Documents made at random showed edits where they were not. Most causes were of one kind: the composition before had used something that its result does not show, and the edit did not know it.

**Decision.** Each composition keeps these things, and an edit reads them.

**Rules for a paragraph.**

- A paragraph that was tried at another measure is marked, even if the trial was not kept. An edit in it does not take the shortest way.
- The words of a box or a figure that has more than one measure are marked too.
- An edit that changes the indentation of a list item, its mark or the spaces after it does not take the shortest way. Other items count from that place.
- An edit that puts a colon at the end of a paragraph, or takes it away, does not take the shortest way. The colon ties the paragraph to the list, the poem or the formula after it.
- When lines are kept, the lines themselves are compared, not only their number.

**Rules for a chapter.** Each chapter keeps:

- what it asked of the balancing of the columns. Some steps are taken in the whole book as soon as one chapter asks for them. A chapter set alone takes the steps of its book;
- whether its last band left something to the cuts of the next chapter, and whether the next chapter reads it;
- the marks of its last title across the page, which the first text of the next chapter still finds;
- the rounds of balancing that moved chapters, and those that tried something in it.

When one of these changes for another chapter, the book is composed as a whole. It is also composed as a whole after every edit when one chapter cannot be told apart from the others. Examples are a figure without a place that may stand at the head of its page, and balancing that used all its rounds.

`headings.keepWithNextSpread` now counts as a setting that depends on left and right pages. A chapter with it is set again when it moves.

**Rules for pages and trees.**

- A page that looks the same is kept only if its frames also offer the same remedies.
- A note that no page shows gets the number that a new composition gives it.
- The tree of a reader (`HeldTree`) sends a page again when it tells something that stands on another page: the parts of a listing or of an exercise, the lines of a poem, or the page that a row of the contents leads to.
- It also sends a page again when the text or the marks of one of its blocks changed, although its lines are the same. This happens when a paragraph goes on over two pages and a term in its second part is now used for the first time.
- It sends the whole tree when a block changes its kind, when a stanza goes to another poem, or when a link or a reference leads to another page.

**An edit that does not end.** An edit that fails or is cancelled leaves nothing to the next one. With `citations.hyphenateNames: false` the names of the cited authors are not divided. These names are now again those of the revision that stays.

**Two faults of new compositions.**

- A cut of the columns is counted in lines. When the line was a part of a table a little deeper than the column, the cut was below the foot of the column, and the composition never ended. A cut now stops at the foot of the column.
- A composed page with a title of another section style outside its frames, or with titles of two sections in two frames, stopped the engine. The place where the geometry of the page changes is now found again when the page closes.

**Checks.** `random/run.py` has four new kinds (`mixed`, `books`, `settings`, `passages`) and the option `--wide`, which also removes, copies and repeats passages, changes fences and attributes, and takes edits back. The first 25 kinds with seeds 1 to 8 and 4 or 12 edits, and all 26 kinds with seeds 11 to 16 and 12 wide edits, have 0 wrong, with 200 cases each. A second search typed and took back words letter by letter, moved blocks, replaced whole chapters and cancelled edits, also in the Guide and the Cookbook. After the corrections it has 0 wrong. The trees of 10,400 random documents, the Guide, the Cookbook and 2,761 composed cases are the same as before when they are composed new. `tests/kept_state.rs` has a small book or a test for each cause.

**Cost.** A letter in a paragraph takes the same way, the same time and the same number of allocations as before. A sentence that changes the lines in two columns can take about 5 % more time. The other edits measured take the same time within the noise.

## 474. Braille has the citations and the list of works of the printed book

Status: accepted (2026-12-28), #2797. Changes ADR 464, which left them out. ADR 475 changes how citations in headings and cells, and a last chapter without text, are written.

- A citation in braille has the label that the print shows. Each engine takes it from its own citation processor, in the same pass that prepares the page. There is no second implementation.
- This applies to body text, quotes, lists, verse, notes and captions. A citation in a box title or a cell stays as written, with its emphasis. A key that no work has stays as in the source, as in the print.
- The citation of a note style is a note of the chapter, with a number in the text and its words at the end of the chapter.
- The list of works stands where the print sets it, with its title and its entries in the printed order. The title is a heading at cell 5. Each entry starts at cell 1 and continues at cell 3.
- A raised citation number goes between parentheses, like the call of a note. Braille writes it on the line, where it would join a number before it.
- The warning about characters without a sign never shows an empty name. A character that shows nothing is named by its code, such as `U+E1A9`. A character that prints nothing, such as a direction mark, is not counted.

**1.x changed too.** Both engines left the citations out, so both were corrected. The command and the Sandbox now load the citation engine for a braille edition.

**The native print changed in one case.** A book whose last chapter has no text lost its list of works. The list now stands after the last text of the book. 1.x opens a page for it.

**Still different.**

- 1.x prints a citation in a heading as it is written, and the native engine prints its label. Each braille edition follows its own print.
- The two processors do not write every label in the same way. Examples are an author repeated in one citation, the names of a narrative citation, ranges of numbers, and the punctuation of the GB/T 7714 notes. Braille shows the same differences.
- The native print of a cell shows the asterisks of the emphasis inside a citation. Braille and 1.x write the emphasis.

**The same in both, and not solved** (changed later: ADR 476). The words of a chip are lost in braille. The calls of the author's own notes in verse, and the note of a resource, are not written.

**Checked.**

- 546 Cookbook books without citations, and the 11 showcase books, give the same bytes as before in BRF and PEF, in both engines.
- In 31 of the 42 books with citations, both engines write the same file. The differences read in the other 11 are references to headings and equations, table numbers and formulas.
- The braille of those 42 books was turned back to text and compared with the printed PDF. No printed label is missing.
- 21 cases are stored with the pages and the warnings of 1.x in `braille-citations.json`. The script beside it writes them.
- 550 random documents in 22 styles and 12 languages were written by both engines. 196 are the same. 377 were also compared with the PDF of each engine, and the braille follows the print in both.

## 475. Citations and works are written as citeproc-js writes them, except for its faults

Status: accepted (2026-12-28). Issue #2800. It changes three points of decision 474.

### Context

The native processor wrote the citations of the public books as 1.x does, but not those of other works. In 12,000 generated cases, 27,833 of 97,238 citations and 25,227 of 75,247 works were different. The causes were names, particles, dates, numbers, the steps that tell works apart, the order of the works, and signs that meet.

### Decision

The native processor follows CSL 1.0.2. Where the standard leaves something open, it writes what citeproc-js writes. We only run citeproc-js and read what it prints. None of its code is copied, because of its licence.

- Works that read the same are told apart in the order of the standard: more names, given names, the condition of the style, and then the letter of the year. A name is added only where it helps. "J.K." and "J K" are one person where the style prints initials.
- Signs are kept apart from the text until the end. Only then are quotes, brackets, spaces and full stops joined. The characters that mark them inside the program (U+FDD0 to U+FDEF) are taken out of what the user writes and out of custom styles.
- A label in the place of a citation, such as "chap. 2", is read as in 1.x.
- Particles, "Jr", and names in Chinese, Japanese, Korean, Arabic and mixed scripts have the form that their own script asks for.
- A range of pages has no spaces around its sign. The short forms of a style also apply to pages such as "8n11564-8n1568".

Around the processor, these points are as in 1.x:

- a citation in a heading or in a cell is printed as it is written;
- `[@a][@b]` gives two works by name, and with a space between them they are two citations;
- `@key` in the words of a link is text;
- a last chapter without text gets a page for the list of works;
- emphasis inside a citation does not end the emphasis of the sentence around it;
- a citation that prints nothing in its style leaves nothing in the text.

### Not copied from 1.x

`CONFORMANCE.md` has the full table with a reason for each row. The main faults are:

- the prefix of a narrative citation is printed twice, and its title loses italics and quotes;
- error messages of the program are printed inside citations;
- brackets are missing, doubled or of the wrong kind;
- a year stands alone after the work of another author;
- works without author are joined with a comma in the place of the semicolon;
- the letter of the year, or the initial that tells two authors apart, is missing when the other work is only in the list;
- "ibid." is compared with the place of the wrong work;
- numbers that begin again in each chapter remember the chapters before;
- "van" is lost from "van Gogh" in numbered styles, and "and" is changed inside the name of an organisation;
- "AD" is printed only before the year 500. The standard gives it to years of fewer than four digits.

### How it is checked

- 241 stored cases have the values of citeproc-js and run with the tests. These values are never changed to hide a difference.
- In the 12,000 generated cases, 4,204 citations and 3,220 works still differ, and 3 lists have another order. These differences were not all sorted one by one. The causes that came up more than a few times were read. They are faults of 1.x or one of the open cases.
- 1,500 whole books were read as braille by both versions. 158 differ, all by a fault of 1.x.
- The 508 controls and the 48 editions of the Cookbook are identical.
- 17,280 random edits gave the same pages as a fresh composition.
- Random works and styles must end without a panic.
- The public CSL suite has 838 cases that can be run. 1.x passes 745. The native processor passes 671, and passed 513 before. The suite has no licence file, so it is not stored here.

### Still different

- 74 cases of the public suite pass only in 1.x. They use parts of CSL that no bundled style uses. A custom style that uses them can differ.
- A person with only a family name, first of several authors, can stand in another place of the list.
- In Chicago, three works by "Jane K.", "J.K." and "J K" can stand in another order.
- "freiherr von" and "Von", titles that differ only in their signs, and "p. 4" as the place of a time stamp in GOST can differ.

### Speed

The new steps cost 7 to 35 % more instructions in the benchmark workloads. With 1,000 works, IEEE costs 18 % more, Chicago notes 26 %, APA and MLA 34 %, GB/T 7714 author-date 57 % and ISO 690 author-date 73 %. The last two did almost none of this work before. Eight works that share 600 authors took minutes in a build for tests, and now take one second.

### Limits kept

There is no new dependency, no unsafe code, no change to the shared kernels or to TypeScript, and no break in the public API.

## 476. Braille has the words of chips, the notes of verse and the notes of figures

Status: accepted (2026-12-28), #2801. Changes ADR 464 and ADR 474, which left these three things out.

- A chip is written as its words, in their place. This applies to body text, headings, lists, quotes, boxes, cells, captions, notes, verse and right-to-left text.
- The emphasis written inside a chip is kept, and so is the emphasis of the text around it. The bold or italic of the chip's style is form, so braille does not write it. Verse has no emphasis in braille, so a chip in verse has none.
- A chip is read as assistive technology reads it in the tagged PDF:
  - A form field has its description and its value as the field shows it, such as "How you pay: Check". A field with no description has only its value. An empty field has its description, or its name when it has none.
  - The number of a code callout is written as the number. When the listings show no numbers, it is written as the lines, such as "line 3".
  - A chip without words writes nothing, and there is no warning.
- A formula, a reference or a citation inside a chip stays as written, as in the 1.x print.
- The call of a note in verse is written as in prose. All the notes of a chapter share one order, and their text is at the end of the chapter.
- The note of a figure or a table is a block of its own after the caption. It starts at cell 7 and continues at cell 5. In a table it comes before the rows. It stands outside the signs of the transcriber's note, because it is text of the book. Its citations are written as the print writes them. A figure with only a note writes that note.
- The heading of a column is repeated before each cell as it is written, as before. A heading with a chip is read first, so that the words of the chip appear.
- A reference that shows the title of a heading does not repeat the chips of that title.
- A bundle that holds only a design has no chapters. The native engine stopped with a panic there. It now writes the title page, as 1.x does.

**1.x changed too.** Both engines lost these words, so both were corrected in the same way.

**Not changed.** The gap of an exercise is a chip inside the engine, and its words are the answer. Braille must not give the answer away, so the gap still writes nothing and gives the warning about `U+E1A0`.

**Not solved here: figures and tables that the text only refers to.** ADR 477 corrects this. The print places a figure or a table when the text has a `:ref` to it. Braille writes it only where `::resource` stands. So these figures and tables are missing from braille in both engines, with their captions, rows and notes. This was so before. Correcting it changes books that have none of the three things of this decision, so it needs its own issue.

**Still different.**

- With a note style of citations, 1.x can write two full stops when a caption or a note of a figure ends in a citation and a full stop. The native engine writes one. This was already so in captions.
- A chip or a note call inside the base of `:ruby` is written by 1.x. The native engine loses it when it reads the text, in print and in braille. A chip inside an `:icon` that has no picture is written as source by the native engine. ADR 477 corrects both.

**Checked.**

- The 602 stored books were written by both engines before and after, in BRF and PEF. 115 changed, the same 115 in both engines, and each has one of the three things in its source. All 419 books without them have the same bytes and warnings in 1.x. In the native engine 410 do, and the other 9 are the designs that stopped before. No book that was equal in both engines is different now.
- In the changed books, one new kind of difference between the engines appears: the place of one space after "arctg" in a formula, in one book in three languages.
- 183 books that could have these things were printed by 1.x, and 181 by the native engine. Two need a press profile that the test build did not have. The words of the chips in text and lists, of the notes called in verse and of the notes of placed figures were looked up in the braille of both engines and in the PDF. None is missing in braille.
- 2400 random documents with chips, verse notes and figure notes, without formulas or references, gave the same bytes and warnings in both engines. In 400 of them each chip was also replaced by its plain words, and the braille was the same.
- 400 random documents without these three things gave the same bytes before and after, in both engines.
- 25 cases are stored with the pages and the warnings of the corrected 1.x in `braille-words.json`. The script beside it writes them. The 21 cases of ADR 474 keep their values.

## 477. Braille has the figures and tables that the text refers to, and a reading keeps its chips and notes

Status: accepted (2026-12-28), #2802. Changes ADR 464 and ADR 476, which left these things out.

**Figures and tables placed from a `:ref`.** The print puts such a figure or table in the first free place after the text that cites it. Braille has no free places of that kind. Both engines now write it in BRF and PEF by these rules:

- It is written once in the whole book, after the block with the first reference to it. It has its label and number, its caption, its description or its rows, and its note.
- One that has a `::resource` anywhere in the book, also in a later chapter, is written there and not at the reference.
- A second `::resource` of a figure or table that floats writes nothing, because the print sets it once. A second one of position `here` is written again, as in the print. One of position `paragraph` that the text cites before its `::resource` is written at the first citation.
- References count when the print sets them: in text, headings, lists, quotes, boxes, verse, exercises, frames, and the text panels of a comic. References in captions, cells, chips and the notes of figures place nothing, as in the print.
- "After the block" means:
  - after the whole list, for a list item;
  - after the outermost box, for text in a box;
  - after the text that a heading opens, for a heading;
  - after the rest of the paragraph, when a formula stands inside it.
- A note places its figures only when the notes stand at the end of the chapter. The figure follows the note. A note at the foot of a column places nothing.
- A figure with the position `here` needs a `::resource`. A `:ref` or a link to its address does not place it. A figure with the position `paragraph` is not placed from a note.
- Every kind of resource that has a number is placed: pictures, vector figures, tables, diagrams and videos. A score gives its caption and note, and the warning about music.
- Hints, solutions that are printed nowhere, and exercises laid over a page place nothing.
- Numbers follow the order of the source, as in the native print.
- A `:::figure` that gives its own caption, description or note has those words in braille. 1.x wrote the words of the resource, and the native engine did so when these cited a work.

**Other things that the print shows.**

- 1.x now writes the images and the diagrams of the Markdown, which braille lost without a warning. The native engine already did. It now uses the description of the Markdown image, not that of the file.
- 1.x now writes the label of a short reference such as `@fig:map`, and both engines write the references in verse.
- 1.x now writes `?` for a reference to a resource whose type the book does not have, as the print does. It wrote nothing.
- `braille.skipped` now names more things that braille leaves out:
  - a picture with no caption and no description;
  - the title and the label of a `:::frame`;
  - the labels on a picture;
  - the described pictures in the cells of a table;
  - the described pictures in the design of a heading, a part or a composed page. A picture without a description in a design is an ornament, and gives no warning;
  - the words that a composed page takes from its attributes.

**Readings and signs, only in the native engine.**

- A chip, a note call, a reference or a formula inside the base of `:ruby` is kept, in print and in braille. This is also so in the short form `{base|reading}`. A reading for the whole base stands over the first piece of text. When each sign has its own reading, an object counts as one sign, as in 1.x.
- An `:icon` with nothing to draw is still printed as it is written. The chips, notes and emphasis inside it are now read, and several spaces together count as one, as in 1.x.

**Still different.**

- When a `paragraph` figure is cited only in a note, 1.x writes its number in braille and the native engine writes nothing. The two prints differ there too.
- 1.x writes nothing in braille for `:ref{id="#b"}`, or for a reference to an address that the book does not have. The native engine writes what its print shows.
- 1.x writes the title of a heading whose number replaces it. The native engine writes only the number, as the print does.
- In the short form `{base|reading}`, the native engine prints emphasis and references as they are written when the base has no chip or note. A Markdown link inside an `:icon` without a picture is broken by 1.x.
- The 1.x print orders some numbers in another way when exercises are shuffled, when solutions are moved, and in notes at the foot. It also loses a table cited in a text panel of a comic, and a figure first cited in a foot note of an earlier chapter. The native print loses some figures cited only in the notes at the end of a chapter. Braille has them all in both engines.
- The native print shows the caption of the resource, and not the one that a `:::figure` gives, when the caption of the resource cites a work. Braille has the caption of the `:::figure`.
- A citation inside the own words of a `:::figure` is in braille as it is written.
- The number and the title of a `:::part` are not in braille, and there is no warning. This is older than this change.

**Checked.**

- 2433 whole books, all the public bundles in all their languages, were written in BRF and PEF by both engines before and after. The 170 that have a figure or table with only a reference changed. The others that changed have Markdown images, diagrams, short references or figures with their own words, and one of them is native. The rest have the same bytes, or only a new warning. The number that is equal in both engines went from 2048 to 2259, and none that was equal is different now.
- A mark was put in every caption, note, row and description of the 1922 books with resources. No mark is missing or repeated in braille. Every mark that the PDF of either engine shows is in braille. The native engine could not print 37 of the books here, because a press profile is not on the computer.
- 4000 random documents were compared. 3980 give the same braille and warnings in both engines. The other 20 have the `paragraph` figure cited only in a note. 1000 of them were also printed by both engines, and braille has every figure and table that a print shows.
- 1000 random documents with readings and signs were compared with 1.x. 854 are equal, and 70 were before. In the others, emphasis in a reading starts with a space, as before this change.
- The document trees of 647 public books have the same bytes before and after.
- 36 cases are stored with the pages and the warnings of the corrected 1.x in `braille-placed.json`. The script beside it writes them. The cases of ADR 474 and ADR 476 keep their values.

## 478. The print has the figures that only the last notes name, and braille has the title of a part

Status: accepted (2026-12-28), #2803. Corrects the points that ADR 476 and ADR 477 list as still different.

**Figures and tables named only in the notes at the end of a chapter.**

- The native engine measured these notes after it had placed the figures, and nothing looked for the figures they name. The figures were numbered but not printed.
- They are now placed as 1.x places them: after the note that names them first, in the first free place. This holds for one or more columns, for a chapter in the middle or at the end of the book, after a composed page, and for every position. A figure with the position `paragraph` is counted by the note, but a note has no paragraph to hold it, so it is printed only if the text names it.
- A note counts what it names where the note is printed: after the text of its chapter, in the order of the calls. The number, the list of figures and the chapter after it use this order. 1.x used the order of the source in lists, in braille, in Word files and in the count that goes on to the next chapter. It now uses the printed order everywhere.
- A figure named only in a note at the foot of a column is still not printed, as in 1.x. A reference to it shows "Fig. ?". The same is so for a figure named only in a note that another note calls, and for one named only in a caption or a cell. Native printed a number, or `?` alone. Its warning about an unknown name no longer appears when the book has the figure.

**The own words of a `:::figure`.**

- The citations of captions were prepared once for each resource, from the words of the resource. They were then printed in the place of the words of the figure.
- The citations are now prepared from the words that are printed. The own caption, note and description of a figure win in the print, the tags of the PDF, HTML, EPUB, Word and braille, also when they cite works themselves. Each chapter can have its own words.
- 1.x printed citations in the own words of a figure as they are written, and the works they cite were missing from the list. It now sets them. JATS and BITS write the words of the resource in both engines, so there the citations are still those of the resource.

**Readings.**

- The short form `{base|reading}` was read before the text around it, so its base stayed as written. It is now taken out of the text as a link is. Emphasis, references, code and formulas in the base are read, and emphasis can start inside the base and end outside it.
- `:ruby` follows the same way. A star with a space after it opens nothing, as in 1.x.
- In a short base, `\|` is a bar.
- As in 1.x, a short base needs a letter of its own to read. A letter in a chip, a reference, a formula, a citation or the call of a note does not count. Without one, the braces are plain text.
- Braces right after the words of a `:mark`, a chip or an icon are its attributes, and never a reading.
- A base is never joined to the run before it. After code, or after a link with the same address, native printed the words of the base twice.
- 1.x counted the marks of a link, a highlight, or struck or underlined words as characters of the base. A reading for each character then became one reading for all. It now skips them.

**Citations of a caption before the first note.** Such a citation has no note number. With a note style, 1.x lets it refer only to others outside the notes, and the notes only to notes. In native, a work cited first in a caption had the short form in its first note. It now has the full form, as in 1.x.

**A file without chapters.** A design file has only settings. Composing it stopped the native engine. It now gives the error "the book has no chapters", as the command of 1.x does.

**The same Markdown image twice: native is kept.** 1.x prints it once only when both lines are equal and have a title. It makes the name of the image from the text of the line, so two equal lines become one figure, and a figure that floats is printed once. With another title or another description, both are printed. Without a title both are printed too, because they stand in the text. The author wrote two images, so this is an oversight of 1.x. Native prints both, each with its number. The same is so for two equal Markdown tables with a caption.

**The number and the title of a `:::part` in braille.** These words are attributes of the fence, and the design of the page draws them. Braille reads the blocks, so it did not meet them. Both engines now write them where the part starts:

- They are written only when the part has a page of its own. A part without a page, or inside another part, prints nothing.
- Without a design, the number and the title are one centred line, with the separator of the first heading level.
- With a design, each text that shows the number or the title is a centred line, in the order of the design. Other words of the design are left out, as in the design of a heading.

**A rule for closing pages is removed.** The native engine had a rule of its own about the room that notes leave under the last columns. With the notes placed as above it is not needed. In about 5900 random documents 5 change without it. One of them is now equal to 1.x, and none is further from it. No public chapter changes.

**Still different.**

- Raised, lowered or small capital words in a base lose that style in native. When one reading covers a base of which only some words are highlighted, struck or underlined, native looks only at the first word. Both are older than this change.
- 1.x breaks code or an address with a bar in a short base, and counts a lost space at the start of a base. Native does not.
- A figure set again in a later chapter, with the same words and a note style of citations, has the short form of the citation in 1.x and the full one in native.
- 1.x sometimes sets a note at the end of a chapter to the width of the narrow column inside the wide one. This is an oversight of 1.x, and it also happens without figures.
- A space at the start or end of a base, and runs of three stars around a base, can give another reading.
- With a note style, 1.x writes two full stops when a caption ends in a citation and a full stop (ADR 476).
- `emptyCaption` points to the first reference in 1.x, and to the `::resource` in native. The figure is the same.
- Some closing pages of chapters with many notes and figures, or with a list of works, balance in another way. This also happens without figures in the notes.

**Checked.**

- The document trees of 1029 public chapters are the same before and after, in both engines: 252 of the guide, 630 of the Cookbook in 12 languages, and 147 of the 11 public books in their own fonts. No public book names a figure only in a last note.
- The braille of the 601 bundles changed in 7, all with parts. 6 of them are now equal to 1.x, and the seventh differs only in formulas. The bundles equal in both engines went from 550 to 556.
- 500 random documents with figures in their last notes were compared with 1.x. 448 trees are equal and 29 more look the same. Of the first 200, 45 were equal before and 179 are now. The kind is `note-figures` in `random/documents.py`.
- 1000 random documents with notes, figures, tables, citations in captions, readings, boxes and parts together were compared with 1.x. 342 trees are equal and 328 more look the same. Before, 161 were equal and 188 more looked the same. None is worse than before. The kind is `medley`.
- 750 random documents of three kinds were edited 6 times each. Every revision is the same as a new composition.
- 6000 random readings with Chinese letters were compared: 5828 are right, and 4298 were before. One that was right is now wrong, with three stars in a row.
- The braille of 200 random books with several chapters and parts is equal in both engines. So is that of 393 of 400 random documents with parts, notes and citations. The other 7 have the note style above.
- 454 cases of readings, written by hand, were compared: 422 print the same words with the same style, and 195 did before.
- 3000 random lists of citations that begin in captions, 524 in the four note styles, were compared with 1.x. Of 4888 citations in these styles 192 differ, and 815 did before. Two that were right are now wrong, both in OSCOLA. Four cases are stored in `csl-cases.json`.
- 27 cases are stored with the trees of the corrected 1.x in `tree/named-sample.json`, and 27 with the braille pages in `braille-parts.json`. `braille-placed.json` changed only for three reasons: the numbers of figures in notes, "Fig. ?", and a citation in the own words of a figure.

## 479. Frames end, and tell what they hold, as in 1.x

**Context.** 3000 random documents with frames (the kinds `frames`, `frame-content`, `frame-stories`, `frame-columns` and the new `frame-titles`, seeds 1, 2 and 3) were compared with 1.x, and each group of differences was looked for in both engines. `frame-titles` gives frames a style with a title, sends stories to named pages with frames of other widths, and puts several things without ink in one frame.

**Decision.** These things were wrong in native and are corrected.

*What a frame takes and tells*

- A frame that places nothing sends its story on from where it began. A break, room or a rule before a picture that does not fit is not text. Before, the next page printed the mark "From page N" with nothing before it, and the picture stood a line too low.
- A frame that holds only room, a break, `:::numbering` or `* * *` has the source range from the first of them to the last. A list without rows next to them, such as an empty `:::toc`, does not extend it. The frame has its box, in which nothing is drawn.
- Room asked for at the end of a frame of several columns takes no height, as in a frame of one column. In a frame that can go on, room at the end is not an overflow.
- A break with nothing with ink after it takes no other frame and prints no mark.
- A frame of automatic height whose whole story goes to another page has the height 0, and the log of the page does not say that it grew.
- The rest of a story that is at most half a pixel too deep is not divided. 1.x gives no message for so little either.
- A notice about something that draws nothing has the page of the frame that holds it, or else of the next frame or text.
- A formula adds no family to `centralBaselines`. The mark that stands for it in the line is not drawn.
- `spaceBefore` does not count a contents list, an index or a glossary without rows as text before a block.

*Titles, labels and marks*

- The title and the label of a frame are printed over the first piece of the story that is placed, in the first frame, a linked one or one on another page. A frame that takes nothing draws no box.
- The mark "From page N" stands in the first frame of the receiving chain that takes something, and not only in the first one of the chain. Its number is the label of the page that sent the story. 1.x prints there the number that it guessed before the pages had their labels.
- The title of a frame, its marks and the marks between linked frames are set across all the columns of the frame, as in 1.x, and not in the width of the first column.
- The title of a linked frame is set again when the text of the frame gets smaller, as the marks are.
- With `repeatTitle` the title is printed again, with "(cont.)", where the story goes on.
- Room at the head of a story stays under a title, and in a frame that holds nothing else than boxes without text. In a group of columns it is dropped.
- The gap under a title counts only over something with ink. A frame with a height of its content counts its title, the gap and its marks, also when it receives its story from another page and a `:::columnbreak` sends on the rest.
- A style with `continuesMarkerEnabled` prints its mark between linked frames too. A mark over text that was set smaller stands at the edge of that text.

*Stories that go on*

- When a paragraph of a box is cut between two frames, the rest of it stands in the writing mode of the frame that receives it. Before, its lines were right but its box was turned the wrong way, and it was printed over what follows. This was also so in linked frames.
- Pictures, boxes, tables, code and formulas take the width of the frame that receives them on every way there: a linked frame, a named page, a named frame of a page, or a template. A box can be divided on the page that receives it. When only one of the two pages is composed again after an edit, the result is that of a new composition.
- A box can also be divided in the last frame of a chain that received its story and sends it on.
- A chain of frames whose last one goes on to another page does so before its text gets smaller, unless `preferContinue` is `false`.
- There is one exception, as in 1.x. When the story came from another page and the last frame takes nothing of it, the pictures and then the text are made smaller first, and the story ends on that page if a size fits. If none does, it goes on at its own size. 1.x prints it past the foot in that case.
- The steps and sizes offered for a frame that is too small count the story that it received.

*Automatic heights*

- Every frame of a chain with automatic height takes the height of the text that is left when the story comes to it, on the page of the story, on a named page and on an added page. One that the story does not reach has the height 0. Before, only the first frame of a chain that receives a story did so.
- A vertical frame on a horizontal page, or the other way round, has its height along its lines. With automatic height it takes the least height, to 1 px, at which its lines have room in its width, and the height of the page area when none is enough. This is the search of 1.x (`turnedNaturalOf`), and the mark over the text takes its room in it, set again in the lines of each height that is tried. As there, an object in a box counts at each height with the depth that it has lying, also when that is deeper than the frame. So a frame that holds only a box with a table or a picture has a real height. The same holds for an object in a group of `:::columns` or in one of the columns of the frame. The object can still be small. When text stands before it, the least height leaves it only what the formula of 1.x gives: 5 px for a picture after three sentences in a frame 63 mm wide, as in 1.x, and 3 to 24 px in some groups and columns, where 1.x has 1 px. The unchanged engine made such frames higher, and these objects 200 px or more. When the lying object fits even at the least height, the frame has that height in both engines, 32 px in the cases of the review, and the object is 1 px long. This is so for a group with only a table in a frame without a style and without a mark. When a mark stands over the table, for example on the page after the one where the group was divided, the lying table does not fit and the frame has a real height in both engines. A group of two objects alone can still have the least height under a mark (`xhpage` 2/41: 21 px, with one object 1 px long). The search for the height takes time: 250 documents with such frames need 6.5 to 8 s of computing, against 2.3 to 3.6 s before. Before, native took the depth of the text for the height, or set the text 1 px wide.
- The columns of such a frame keep their gap at every height that is tried, and are at least 1 px long, as in 1.x. So a frame with a line of text and three columns can be 32 px high in both engines, with one letter in each line and the last column past its end. The unchanged engine made such a frame higher.
- Such a frame has its height before it decides whether the story goes on or its text gets smaller. This holds on the page of the story, on a named page, on a template and on every added page.

*Pictures and tables upright in vertical frames*

1.x turns them with the text, and native stands them upright (454). The room that each one gets across the lines is now that of `childPlace.ts` in 1.x, in the first frame, a linked one and one that receives the story, and at each size of the text that is tried.

- One that stands in the frame itself has what is left there: the room of the frame less the text before it, the space above it and, unless it is the last block, the gap under it.
- One in a box takes nothing from the text around it, and the text takes nothing from it. It is as deep across the lines as 1.x makes it when it lies in the same box. When the box does not fit it goes on to the next frame, as in 1.x. The rules of our own that shared the room between the text and the boxes are gone.
- In a frame with several columns, and in a group of `:::columns` in the frame, the formula of 1.x counts from the head of the first column: the whole room less what comes before in all the columns, and less the gap under the object. The title of the frame and the mark over its text come before too.
- On a vertical page a vertical frame with automatic height grows only as far as the page area goes from the place where the frame starts. What stands upright in it has that room, and not that of the whole page area.

Three things depart from 1.x, because it prints there past the foot or makes an object 1 px wide:

- In 1.x an object in a box can be deeper than every frame, and is then printed past the foot. In native it is at most so deep that it and the edges of its box fit an empty frame, and it has the room of at least one line of text. Only a frame that is itself lower than a line makes it smaller. This limit holds only when no later frame of the story is deeper: a linked one, or one of the next page that takes it. Otherwise the box goes on as it is, as in 1.x. The limit does not count the other text of the box. When several objects of one box do not fit the last frame together, they share its room if each one gets at least a third of it. Otherwise each one keeps the limit of a single object. A box whose text and objects together are deeper than the last frame is printed past the foot in both engines.
- An object in columns is never deeper than one column. A group of `:::columns` with text after it, whose first object has less than a line of room, goes on to a later frame when that is deeper, as in 1.x. A group that ends its story stays in the first frame, also as in 1.x.
- An object for which that formula of 1.x leaves 1 px or less stands in a later column. 1.x makes it 1 px wide. In native it has the room that is left in its column. In the last column of a story that ends in the frame, it also leaves room for the text after it, when at least a line is left. When its column has less than a line, it has the room of the next one. Lines cannot be divided, so a column is seldom full, and such a story can still go past the foot by less than a line. Then the objects in the later columns get smaller by what is missing, down to a third of the depth of the column, before the text does. This is not done when it is not enough, or when an object of the story has less than a line of room. An object in the first column has what the formula leaves, which can be a few pixels (`vp` 2/24: 2 px, and 1 px in 1.x).

**When a piece does not fit.** The first piece of a story can be deeper than the first frame. 1.x then prints the rest on the next page past its foot, or adds up to 16 empty pages. Native goes on page by page, and each page takes what fits. The title waits for the first piece that is placed. In one document of the review 1.x gives 2 pages with about 1008 px past the foot, and native 12 pages with 16.5 px.

On a page that receives a story, the repeated title and the marks can leave too little room for any piece. The same happens with a piece that is deeper than every frame. Then, except in the cases of the next paragraphs, the rest of the story is printed there past the foot, as in 1.x, and the overflow is told. A `:::columnbreak` is still obeyed: the rest goes only as far as the break, and what follows it goes on to the next page. In `frame-titles` 1/65 and 2/197, and where a break follows, 1.x adds 16 empty pages.

A vertical frame that receives a story can take nothing of it when no frame before it took anything. As in 1.x it then stays empty and sends the story on, if the next page has a frame that is deeper than all those of its own chain. When a `:::columnbreak` follows in the story, a frame that received it and takes nothing does the same, in any writing mode. Without a deeper frame the rest is printed there, because the story would go on for ever. 1.x adds up to 16 empty pages.

Each part of a story has at least `splitMinLines` lines or an object. So one short line before a box does not stand alone in a frame. When the box and the mark "Continued" do not fit beside it, the frame takes nothing, and the rest can go past the foot of the next one although each piece would fit. 1.x does the same with horizontal text. In a vertical frame it does not always, because it prints the short line with one letter in each line in a frame of height 0.

When the rest of a story in linked frames is only pictures and tables, and the mark "Continued" does not fit under them, each one gets the room of its frame less the mark, and one frame holds one of them. So did the engine before this decision, with objects as deep as the frame allows. 1.x gives there 1 px to the second one, or goes past the foot.

The same is done for a story with text or boxes too, when a frame that receives it has several columns, or when the first picture or table that is left stands in a group of `:::columns`. An object takes there the whole depth of a column, so the mark at the foot can leave no room for it, and the frame would take nothing. Then what stands upright leaves room for the mark, in a single frame as well as in linked ones, and the story goes on page by page. 1.x makes most of these objects 1 px wide, and so it needs fewer pages. When linked frames would go further past the foot on that page with this room, they keep the old one. Nothing of this is done where the text flows around something.

In frames of one column it is not done, because 1.x does not do it either. So in linked frames with a title and marks, a picture can miss its place under them by a few mm. Then the first frames of the added page stay empty, and the rest stands in the last one and goes past its foot. This is as in 1.x: 728 px in an English document with three frames, 103 to 702 px in four Japanese ones and 124 to 235 px in seven with titled frames. The unchanged engine had 0 px there. It set three of the Japanese ones with an object 1 px long and the fourth with one of 26 px, but the others well. The same holds for a single vertical frame of one column whose story goes on to the next page, also without a title: when a picture or a table follows some paragraphs, the rest can go 757 to 1148 px past the foot in the documents looked at (228 of 368 with one column), as in 1.x. The unchanged engine had 0 px there, with an object 1 px deep in all of them. A rule of our own for these would lose trees that are equal to those of 1.x.

**1.x is at fault, and native stays as it is.**

- 1.x ignores `:::columnbreak` before a box when a later cut also fits (`opensPage` looks only at text blocks). In some documents it then adds empty pages up to its limit.
- 1.x divides a heading of several lines between two frames.
- `:::space` between two lists in a frame or box loses the margin of the list in 1.x. On a page it does not.
- 1.x leaves no gap under a table in a vertical frame when an empty box follows, and then prints the box with the gap.
- `columnsTooNarrow` is not told for a group in a frame.
- `raggedLine` points to the fence of an exercise and not to its line.
- An empty frame of automatic height with a title has the height 0 in 1.x, and its title is printed past its box. In native the box holds the title.
- In a frame of automatic height, 1.x counts the room beside a `:::columnbreak` though it is dropped there.
- In some paragraphs that go on in another frame, 1.x repeats or loses letters or words at the cut (`frame-titles` 1/118, 1/193, 2/56, 3/71, 3/186).
- `slotEmpty` names the page after the one with the frame in some documents.
- Marks and columns in frames from right to left follow the direction of the text in native, and not in 1.x.
- When nothing of a story fits in a vertical frame, 1.x gives the frame the height 0 and then prints the first paragraph in it with one letter in each line. In native the frame takes nothing, as it does in both engines with horizontal text.
- 1.x keeps the lines of a listing from the first frame when it goes on in a narrower one, and prints them past its edge.

**An edit.** The tree of an edited book is brought up to date without being written again as a whole. That update lost the finding `wordDividedByCharacter` of a mark, a title or a label of a frame, when the edit left its page as it was. It keeps it now. The fault was older than this work.

The size of a picture or a table that stands upright follows from the text before it, in columns and in a frame that grows with its text. An edit of that text kept the old size. Now such a page is composed again when the edited paragraph gets another number of lines or another depth. In columns this work had brought the fault. In a frame with automatic height on a vertical page it was older.

**What stays different in vertical frames without a fault of 1.x.** All of it comes from decision 454, by which objects stand upright.

- An upright object stands in the depth that it has lying, and its caption goes along the lines. In 1.x the caption goes across them. So a picture that both engines put in the same room is smaller here by the depth of its caption: 119 px and not 130 to 133, or 147 and not 170. This is 14 % in the largest case seen, and more in a lower frame.
- The limits above make an object smaller than this where 1.x prints it past the foot. Where a picture follows a box, it has only the room that is left there by the formula of 1.x, which can be a few pixels (`ver` 168: 5 px, where 1.x prints 1367 px past the foot). Raising it to a line would lose trees that are equal now.
- Native can put an object in an earlier frame than 1.x does, and it has the size of that frame. By the same formula it can be 12 to 25 px there (`ver` 55, 280 and 311, `mix` 50, `m11` 178 and 403, where 1.x has 24 to 504 px; in `m5` 27 and 31, 20 px as in 1.x).
- In `few2` 113 a frame of three columns is narrower than the edges of the box in it, and the table in the box is 1 px long. 1.x puts it on the next page and prints 958 px past the foot. The unchanged engine kept the width of the frame before.
- A vertical frame with automatic height and several columns can be lower than in 1.x, because an upright object can take a narrower column than a lying one.
- When the text of a frame with automatic height gets smaller on the page where it is placed, the frame keeps the height that it had at full size.

The other differences are those of decisions 313, 360, 390, 391, 392, 454 and 457. When a vertical frame is too small, 1.x says that it makes the pictures smaller, but `childPlace.ts` leaves out turned pictures. A picture that does not stand in a box or in columns has the same size in both engines.

**Still open.** A vertical frame of two columns whose story has a `:::columnbreak` can keep its text at full size and print past the foot, where 1.x and the unchanged engine set the text at 0.6 (`auv` 6: 176, 176 and 760 px). The reason was not looked for. The height of such a frame is not looked for again when its text gets smaller. A heading that is a few thousandths of a pixel wider than its line is set in two lines in native and in one in 1.x (`frame-titles` 3/7). For the same reason a cell of a table can divide a word that 1.x keeps whole (`few` 197, `hor` 55), which makes the table one line deeper. The tolerance belongs to the paragraph and table kernels. After an edit that changes the number in a mark as long as its line, the mark can stand up to some pixels from its place in a new composition, or have another number of lines. The engine did the same before.

**Checked.**

- Of the 3000 trees 1919 are equal and 576 more look the same. In the four older kinds 1528 of 2400 are equal, against 1516 before. No equal case is lost. In one document of `frame-stories` the box without ink of a frame with only room stands in another frame than in 1.x; nothing that is drawn differs.
- With seeds 4 and 5, 1290 of 2000 trees are equal, against 1118 before.
- With seeds 14, 15 and 16, which were not looked at before, 1981 of 3000 trees are equal, against 1712 before, and no equal one is lost. Three are worse than both before and 1.x: `frame-titles` 16/59 and 16/126 have one page more, and 15/11 goes 453 px past the foot, against 405 before and 430 in 1.x. The text of the last one keeps its size on the page before, where 1.x makes it smaller.
- 1178 documents of the first two reviews and the 2000 of seeds 4 and 5 were set with both versions. None has more pixels past the foot, fewer words, fewer objects or a thinner object than before, unless 1.x has the same or worse. 2084 are equal to 1.x, against 1296 before, and no equal one is lost. 10 have more pages than both before and 1.x. In 5 of them 1.x prints listings past the edge of a narrower frame (`chain` 77 and 79, `recv` 111 and 117, `frame-titles` 4/66). In the other 5 it prints the rest past the foot, by 93 to 444 px (`chain` 115, `jump` 118 and 119, `frame-titles` 4/81 and 5/129). Native goes on page by page, each with its title and marks.
- The 1350 documents of the third review have 766 equal trees, against 237 before, and no equal one is lost. 17 have more pixels past the foot than both before and 1.x, most of them by the depth of the title and of the mark "From page N" on an added page: `mark` 72 (1.x 498, before 498, now 534), 141 (916, 0, 952) and 199 (0, 0, 41), `past` 23, 30, 38, 42, 92, 99, 111, 114, 126, 141, 142, 148 and 242, and `blank` 65. 9 have more pages than both, and in 11 the smallest size of a picture or a table is less.
- In the 5000 documents of seeds 1 to 5 the same check gives 10 exceptions: 9 with more pages, for the two reasons above, and one table 167.4 px wide instead of 170 px where 1.x prints 65 px past the foot.
- The 4190 documents of the fourth review, most of them with vertical and mixed frames that are too small on purpose, have 1725 equal trees, against 1278 before, and no equal one is lost. None has fewer words or objects. 11 have more pixels past the foot than both before and 1.x. The amounts are those of 1.x, before and now.
  - In `mix` 47 (2882, 0, 2918), `hor` 115 (2534, 2534, 2570), 168 (1010, 1032, 1068) and 215 (2652, 2534, 2688) the difference from 1.x is the mark "From page N", 36 or 58 px deep. The rest of the story is deeper than the page, and the mark stands over it. 1.x puts it in the same place when a page is composed so, but here it had divided the story in another way.
  - In `few` 197 (339, 0, 350) and `hor` 55 (1318, 728, 1354) a cell of a table has one line more, by the tolerance named above.
  - In `ver` 122 (1242, 989, 1274) a paragraph has one line more, because native takes the gap between the columns from the frame that receives it, and 1.x from the one that sends.
  - In `mix` 211 (3508, 3501, 3535) 1.x prints an object about 1 px wide. In `ver` 179 (672, 0, 1426), 301 (160, 648, 918) and 374 (42, 68, 386) the engine before this decision did so. With a size that can be read, the object takes that room.
  - 77 have more pages. In all but two, 1.x prints past the foot or past the edge of a listing, one of the two engines prints an object about 1 px wide, or 1.x ignores a `:::columnbreak`. In those two (`fewh` 65 and 103) the box is divided at a place that 1.x does not use, and its first lines stand on a page of their own.
  - In 86 the smallest size of a picture or a table is less than both before and in 1.x. In most of them 1.x prints past the foot. In the rest the reason is the caption, or the frame where the object stands, as said above.
- 6533 documents of the fifth review, most of them with several objects, groups and columns in vertical frames that are too small on purpose, have 2801 equal trees, against 1585 before, and no equal one is lost. None has fewer objects. One (`few2` 0) has fewer letters, because 1.x and the unchanged engine print four words twice at a cut. 19 have more pixels past the foot than both before and 1.x (1.x, before and now):
  - In most of them the rest of the story is deeper than every frame, and the mark or the title of the page stands over it, or an object has a size that can be read where one of the two engines makes it about 1 px: `auh` 147 (1268, 1219, 1304), `aum` 141 (2181, 1424, 2311), `auv` 55 (984, 550, 1449), 148 (85, 162, 177), 165 (945, 896, 1002), 191 (178, 0, 570) and 287 (256, 191, 290), `big` 109 (149, 0, 166), `frame-titles` 10/26 (187, 235, 254), `mix2` 2 (2307, 2748, 2932), 13 (1881, 1658, 1887), 21 (1370, 830, 1413), 73 (625, 1114, 1163) and 106 (747, 0, 783), `vpg` 99 (2692, 1514, 2728) and 104 (1360, 935, 1395).
  - In `aum` 106 (1321, 1991, 2346), `mix2` 266 (1013, 1013, 1158) and `auv` 6 (176, 176, 760) the story has a `:::columnbreak`.
  - 96 have more pages. In 88 of them 1.x prints past the foot or past the edge of a listing, one of the two engines prints an object about 1 px wide, or 1.x does not obey a `:::columnbreak`. In the other eight (`aum` 23, 43 and 157, `big` 282, `few2` 2, `vpg` 111, 139 and 248) native takes one page more than 1.x. It sets what fits at full size and leaves a piece that is deeper than the frame, or a group of columns, for the next page. 1.x puts both on one page, with the text at 0.9, and in most of them goes as far past its foot as native on the added one.
  - In 147 the smallest size of a picture or a table is less than both before and in 1.x, for the reasons given for the fourth review.
- The 2192 ordinary documents of the sixth review (English and Japanese pages in mm, most of them with vertical frames, tables and pictures) have 962 equal trees, against 315 before, and 642 more look the same, against 161. No equal one is lost. None has fewer words than both before and 1.x. 12 have more pages: in them 1.x prints past the foot or an object 1 px wide. One (`mx` 127, whose frame is too small for its text) has more pixels past the foot (1.x 95, before 658, now 701), and in 27 the smallest size of a picture or a table is less, by the depth of the caption, the room of the mark or the frame where it stands.
- The 8276 documents of the seventh review (Japanese pages in mm with frames of every kind, 2000 of them from seeds 21 and 22 of the five kinds) have 2327 equal trees, against 1711 before, and 1445 more look the same, against 640. No equal one is lost. In the 608 with one vertical frame of several columns nothing goes past the foot; 304 did before, and 20 do in 1.x. 104 have more pixels past the foot than both before and 1.x, and in each of them one of the two is past it as well. In 68 it is at most 128 px more, about the depth of a title and a mark. The most, up to 1527 px, are chains of linked frames that are too small for their text or stand outside the page area. 556 have more pages than both; in all but nine, 1.x prints past the foot or ignores a `:::columnbreak`, or one of the two prints an object about 1 px wide.
- These documents were edited 12 times each, with wide edits: seeds 1 to 5 and 8 to 16 of the five kinds (14,000 documents), the 6723 made for the fourth and fifth reviews, the 1178 and 1350 of the first three, the 2256 of the sixth, the 8276 of the seventh, and 428 more in which text before a table or a picture is edited, many of them in frames of several columns. Every revision is the same as a new composition.
- In the 24 other kinds, seeds 1 and 4, no equal case is lost. `books`, which holds composed pages, gives other trees in 20 of its 400 documents, and three more of them look the same as in 1.x than before. One of them (4/86) has 2165 px past the foot, against 2123 before and 2120 in 1.x: native breaks the lines of a listing again, and 1.x prints them past the edge. In the rest only one `settings` and one `passages` document change, by the `spaceBefore` above.
- The tests are in `tests/frame_ends.rs`, `tests/frame_titles.rs` and `tests/frame_upright.rs`.
- In 384 stories of plain text whose end comes under a mark to an automatic vertical frame, none goes past the foot, as in 1.x. 128 did before. In 42 of 1440 stories with a picture or a table in columns the object now goes to one page more than in 1.x, which makes it 1 px long.

## 480. Spaces, titles, boxes and words of random books are set as in 1.x

Status: accepted (2026-12-30).

All kinds of `migration/random`, the small documents of `random/small.py` and those on a grid of `random/grids.py` were compared with 1.x, with many seeds, and the differences were read in groups by cause. The rules below were wrong in the native engine. Each one is now the decision that the pass of 1.x takes, with the same inputs, except where "Differences kept" says that 1.x is at fault.

**Spaces.**

- A `:::space` stays where it is written and takes its room from the column at that point. It takes none at the head of a column. An object that is written or named before it is placed first.
- A space that does not fit ends the column where it stands, and does not go on to the next one. Several spaces after a block that is deeper than its column count once.
- Blocks that leave a column leave the spaces written above them there. The space over titles that leave is spent and counts once, from the text over the titles, also when that is a box.
- A space at the end of a chapter counts in the closing cut, with or without a note on the page. A closing cut over a written space is sought line by line. A space above a section counts once.
- The space under a paragraph that fills its column is no part of its height.
- The space under a title that opens a page, when the title goes across it, is not shared by the columns beside it.

**Titles, parts and breaks.**

- What is written between two titles parts them: a space, an object that floats, or an instruction such as `:::numbering` or `:::terms`. A fence, a note, or a list of the book that prints nothing does not.
- `:::numbering` and `:::terms` also part a paragraph from the poem, the formula or the list that it introduces. A list that opens a box or a group of columns is a list too.
- An instruction for the page numbers belongs to the block after it. It is dropped when the next page is another chapter's.
- A title stays with the text under it across a space and an object that floats.
- Titles that are all a short column holds go on with a box or a text that does not fit under them, the space over that text included, if a longer column takes it. They do so also after a part page, with an undivided box that comes later, and when the column is short only for the sheets of their own section. A column that a cut makes short does not count, nor one that the title across the page heads. At most four such moves are made, and those on the pages before count.
- Titles over a box count their lines at the measure of their column.
- A box takes its titles along also where `keepWithNextSpread` lets a title end a page. A figure set in the text never takes them, nor does a box that text runs beside.
- A title goes on with the first group of an index. A run of titles comes to the grid as one.
- A title across the page counts its text from the grid line under it, with the notes of the first lines. It goes on with the titles after it when their text or box has no room. Over a space it needs the room of that space and of the first lines, or it does not enter. With only spaces under it, it needs only its own cut, unless a box shares its page.
- A title across the page that starts its page leaves it with the titles after it when an object between them takes the room of what follows. It does not leave for a box alone: there the box goes on and the titles stay. An object before one of those titles stands under the titles before it only, and takes its place on the page that they leave.
- What is written between titles takes its place before the box under the titles is judged. The space over that box counts in the room.
- A title across the page in one column gives no object the head of the page under it. A box across the page is an ordinary one there.
- A break written as a word, such as `"breakBefore": "page"`, is not read. The default of the level stays.
- The break after a part waits for the next text, also when that is in another chapter. The text that goes on from the page of a part leaves level columns when a box leaves the next page.
- A manual page break before a title with its own sheets belongs to the text before it whenever an object stands on the last page of that text.
- A chapter leaves nothing to the next one but its page.

**Boxes and figures.**

- A floating box is judged in the column where its titles first came to. It waits from the page that asked for it. The book is placed again until every box is measured for its column. A box carried to another page is measured for the main column and keeps floating. A floating box that begins in the text is an ordinary box, and stays there.
- A floating object is parted from the box in the text by the other objects between them.
- Objects that wait are offered their places again at each title that leaves. An object that another one keeps back is free once the text that names it is set.
- Objects take the measure of a side column that is wider than the main one.
- A note stands clear of a figure at the foot of its column that the text runs beside. The native engine printed one over the other.
- The rest of a stanza from right to left keeps its distance from the right side of the column that it goes on in. Its lines are not broken again, as in 1.x, unless one of them would leave the sheet. 1.x prints such a line off the sheet, and here the column breaks the rest of the stanza for its own width.
- A box tries longer columns a limited number of times. Columns that objects take whole do not use up these tries.
- A wrapped figure in the text stands under a wrapped one at the head of the column.
- The titles of a page end at an object at the head of the first column. Other objects written between the titles count in the room.
- A cut column without room under a floating box gives text no place over the box.
- A figure across the page under a closed band stands under the cut of the band. The way of the last box to the grid, which passes the cut, does not count.
- A figure that is set where the text cites it takes the words of a later `:::figure` fence.
- A figure that a box names is placed before one that is written after the box.
- A figure in the text that opens a page keeps its room there from the objects that wait, also when the band is set again under another cut.

**Closing cuts and balancing.**

- A cut belongs to the block that opens its band, to the part of that block and to the visit, not to a page. What stands there at the first turn, and what is placed before the first text, limits how low it may stand.
- The cut of a band counts from the head of the page, also for a listing, a box, a table or a `:::columns` group under an object. One function gives this depth, for the cut and for the trim of the foot.
- A cut is raised by the lines that each column leaves empty above its notes and the objects at its foot. Balancing counts the free lines in the same way.
- A band that is level closes there, also when no column reaches the cut that was asked for.
- Nothing that waits goes over or under a closing cut.
- The cut before a section keeps the measure from before balancing, unless the pages after it were balanced or another cut is sought in the chapter, also one further on.
- A band tries its own higher cut, unless a box left the band before.
- Lines of another leading count from the title that opened the page.
- A balancing round that moves the band takes the cut along. It is refused when the band still opens and its cut is lost, when the next text starts on another page, or when an object goes past the pages of the text, or past a break that follows it. It is placed again when the text before it moved.
- A cut does not hold if a title ends its column and the text goes on in a later one. A box that text runs beside is no part of that text. Nor does it hold if another box would float under it.
- Notes are no part of what the first cut shares. A band that was level before balancing is not cut, unless another closing cut was sought in the chapter. The rest of a box ends level with its first part.
- A paragraph with more lines in the narrow column counts by those lines when a cut is tried.
- A note is not divided when the text and the whole note fit in another way. A note too deep for a whole column is divided, also under a cut.

**Words and recorded values.**

- The text and the segments of lines with a tab at the end, of note numbers with a space in front, and of readings over marked, struck, code or raised text.
- `contentIndex` of the rows of a list of works, and `spaceBefore` after `:::terms`, `:::references` and `:::space`.
- `resourceMoved` past the definition of a note, `designTextTruncated`, and the notes of figures on composed pages. A running head that is cut is told once for each chapter, and the title of a part does not count as another chapter.

**Edits.** A session could use a placement whose lines were set for another column, and the revision stopped with a panic, in the text or in a box. After an edit in one chapter, the findings and the height of a column in the next one could be those of the former text. Lines set again for another column are no longer taken as the start of a new placement. A placement is used again only with figures at the size they had. A figure that takes another size after the columns are cut makes the whole book be placed again, so an edit in another chapter knows it. A book with floating boxes that were measured again is set as a whole after an edit. A balancing round that changes nothing does not set the whole book again.

**Differences kept: 1.x is at fault.** `random/as-1x.patch` gives the engine the first five faults of 1.x again. A build with it tells whether a document differs only for them.

1. Two objects at one side of the text take the room of the wider one, because each inset counts from the side of the column. 1.x adds them (`lineInsetsAt` in `measure/types.ts`), which leaves an empty strip and once put words at x = 917 on a page 900 px wide.
2. A paragraph whose first line has less room than one em goes on below, at the nearest foot of an object that gives it room. 1.x prints one word a line there, or prints over the object. If the room ends in the middle of a paragraph, the words still go over the hole as in 1.x, because the pagination kernel cannot stop at such a line.
3. A box too tall for a short column goes on when a full one can divide it. 1.x prints it over the head or past the foot.
4. A floating box that is too tall for its column goes to the one that holds it. 1.x prints it over the head.
5. A figure across the page stands clear of a box at the foot and of a tall figure. 1.x prints one over the other.

Other faults of 1.x that are not followed:

- In columns of two widths it does not measure listings, paragraphs, tables and pictures again for the side column (454), so lines stand past its side, and it sets the last line of a divided box in the body size.
- It can print a figure for the whole page at the width of one column.
- It lets a listing, a box or a wrapped box run past the foot of the page. It leaves a box without its title, or a title alone at the foot of a column (467).
- It prints a box twice in some documents, when the box begins in the text and goes on under deeper sheets. Here it goes on once.
- It prints titles, boxes, tables, lists and groups of columns over a hole or a wrapped object (467, 471).
- A box that floats to the head or the foot of a page ends the wrapping beside another object, against the comment in its own code.
- It loses the closing cut of some chapters, or sets it one line lower (456, 460). It can also drop a cut that it had delivered when it raises another one (`settings` 8/144, `wide-titles` 29/50).
- A section with its own sheets ends with the file of its chapter. Here it lasts until the next title of the same or a higher level.
- A term defined in a later chapter is not known: the text shows its name in the source, or the glossary is empty. The documentation says that a use may come before the definition.
- A figure named only in the text of a part with `parts.page: false` is printed, though that text is skipped.
- With `:tab` in a column that is cut level, it loses the tab and prints the number alone on a new line.
- A figure across the page in a page of one column is put in an inner box that the author did not write.
- It does not end in some documents: 13 of 300 of `mixed`, and on a grid `grid-sections` 1/106, 1/165, 1/260, 2/39, 2/290 and 14/271, `grid-gutters` 2/161 and `grid-across` 1/218. In `mixed` a paragraph goes on beside a hole that begins below the cursor: `measureLineRoom` rejects the new lines and calls `settleColumnWraps`, which keeps the hole because it is still below. The native engine gives those books.

On the page of a part, a hole is measured against the text column of the part. The native engine used the columns of the body.

Seven cases of `openers/chapter-rules.json` differ from 1.x for the faults 1 and 2. The result of 1.x stays in the file, with a `fault` that says what is wrong and the `own` result of the native engine. The test requires that the native result is the stored one, differs from 1.x and has no line over a hole.

**In the tools.**

- `random/no-loss.py` compares two builds of the native engine with 1.x, in all kinds, in the small documents and in those on a grid. It fails when a document that was equal is not any more, when one has no tree or other words, when it has more lines one over another, more lines off the sheet, more titles alone or more pages than both 1.x and the engine before, and when an edit gives another tree than a new composition. More pages are no loss where 1.x and the engine before both print more over other text, off the sheet or alone. Every change of the native layout has to pass it.
- With a build that has `as-1x.patch` as `--trial`, a document that is lost only for one of the five faults is excused. A document is excused too where the pages of 1.x show a fault: a figure for the whole page at the width of one column, a figure in the text wider than its column, or words that 1.x prints twice.
- `random/accepted-losses.json` has the few cases that this does not show, each with its reason: 15 documents in seven groups. In the last group 1.x is not at fault.
  - The last column is recorded with more height than its text needs, because 1.x drops the closing cut when it sets the cut before it at another depth: `wide-titles` 29/50. The lines are the same.
  - 1.x prints a listing or a box past the foot of its column, off the sheet or over the object at the foot. Dividing it takes a page more: `settings` 33/87, 42/73, 43/51, 45/36, 47/44 and `grid-rtl` 41/169.
  - 1.x breaks the lines of a listing for the first column and prints them past the side of a narrower one: `settings` 35/83, 42/127, 43/24 and 45/99.
  - 1.x keeps a figure in the text at the width of the narrow column that it left: `grid-floats` 42/49.
  - 1.x cuts two bands in one pass, and drops the good cut of the second one when the first one sends a box on: `wide-titles` 38/11.
  - 1.x tries at most four cuts of the closing bands. They all go to the first page, and the band that ends on the second one is left uneven: `small` 51/1068.
  - The native engine sets a section with its own sheets after the text before it, and does not know that the pages of the section were balanced. 1.x measures the cut before the section after balancing then. The recorded height of one column differs, and no line does: `grid-sections` 51/67.
- `random/run.py` also takes the kinds of `small.py` and `grids.py`.
- `tree/compare.py` joins the `calloutOverflow` notices, which 1.x keeps in another list, to the content findings.
- `openers/even_columns.py` writes the places of 1.x into `tests/even_columns/cases.json`, and the heights of the columns for books that ask for them.

**Still different.** Nothing here was followed to its cause, unless it says so.

- The lines of a stanza from right to left that leave the sheet are the only ones that are broken again. Those that only pass the side of their column stay as in 1.x.
- A paragraph whose room beside two objects ends in the middle can print two words over a box: `holes` 63/91. 1.x adds the room of both objects there and prints one letter on each line. This is the limit of fault 2.
- `note-figures` 61/123 is equal to 1.x, and both print six lines over others. The engine before printed three.
- Four documents were equal and are not: `mixed` 63/41 and 64/12 (the first notes go to the next page; 1.x prints two and three lines over others), `note-figures` 63/190 (the height of two titles) and 64/135 (one more notice that a figure moved).
- Four have one or two pages more than both 1.x and the engine before: `grid-across` 62/17 and 64/45, `grid-keep` 62/5 and `settings` 62/106.
- Nine have one title more alone at the foot of a column: `grid-across` 61/119 and 62/176, `grid-floats` 61/38, `grid-keep` 62/130 and 64/96, `grid-sections` 62/95, `mixed` 62/153, `note-figures` 64/55 and `settings` 62/128.

**Checked.**

- `random/no-loss.py` with seeds 61 to 64 over all kinds: 40,000 documents, of which 23,658 had the tree of 1.x with the engine before and 32,489 have it now. Seeds 61 and 62 were used once before, and one fault that they showed was corrected. No document is left without a tree or with other words, and none has more lines off the sheet. The 19 documents that fail are the ones above, and in 90 more 1.x or the build with `as-1x.patch` shows the fault.
- Each of the 40,000 documents was edited 12 times. Every edit gives the pages of a new composition.
- 8,917 documents became equal and 86 are not any more. 82 of these are equal, or lost nothing, with a build that has `as-1x.patch`, or 1.x shows the fault. Most are of `holes`, `mixed` and `foot-boxes`, the three kinds with fewer equal trees than before. Eight documents of `holes`, eight of `mixed` and six of `foot-boxes` were looked at one by one, and all are equal with the patch.
- Of the 3,306 cases of `openers/chapter-rules.json` 3,149 have the tree of 1.x, against 3,156 before. The seven others are those with a `fault`.
- Of the 630 chapters of the published recipes 568 have the tree of 1.x, against 567 before, and none is lost.
- The tests are `tests/even_columns.rs` (120 small books with the places of 1.x), `tests/text_by_holes.rs`, `tests/chapter_seams.rs` and the cases of `openers/chapter-rules.json`.

## 481. The chapters of a book are joined, and each counts its own pages

Status: accepted (2026-12-30).

**Context.** 1.x sets each chapter of a book as a document of its own and hands the next one the counters that go on. The native engine sets the whole book. `tree/reference.mjs` took only the first chapter of a case, so the kinds `books` and `settings` of `migration/random` compared one chapter of each book. It now sets all of them with `buildBundle` and joins the trees: the pages, boxes, blocks, exercises and findings are counted on through the book, and each page says its chapter. The comparison found the rules below.

**Decision.** These are as in 1.x, as its guide says:

- `{totalPages}` prints the pages of the chapter and `{bookTotalPages}` those of the book, with the blank pages. A blank page before a title belongs to the chapter that it opens. When an edit gives one chapter another page, `{bookTotalPages}` changes in all of them.
- `{firstMark}` and `{lastMark}` start again in each chapter. A chapter without a mark prints none, and not the last one of the chapter before.
- A chapter does not go on under the part that ends the chapter before it, also when `parts.breakAfter` is off.
- A term that is written twice is told of when both are in one chapter, and not when two chapters have it.

These differ from 1.x on purpose:

- **The title of the chapter before.** `{chapterTitle}` is the title of the last chapter title on the page or before it, and the guide says that it stays right from one chapter to the next. In a chapter that has no title, or before its first one, 1.x has forgotten it and prints nothing. The native engine prints the title that the book has there. `random/run.py` puts a case that differs only in this in a group of its own, "a chapter without a title of its own (decision 481)", and does not count it as equal.
- **A break at the end of a chapter.** The next chapter starts a page anyway, so a `:::pagebreak` with nothing after it adds no empty page. With "Words." and a break in one chapter and "Words." in the next, 1.x gives three pages, and the second one is empty. It gives two for the same text in one document, and the native engine gives two in both. Before a title that opens on the right it is two pages more: 1.x gives five for a page of text, a break and the next chapter, and three in one document. A break that ends the last chapter leaves its empty page, as in 1.x.
- **The list that a term links to.** Where several chapters print a glossary, 1.x gives each chapter an anchor for each term. The tree of the native engine has one, in the first list. The PDF of a whole book of 1.x has one place for each name too, and it keeps the first one. So this differs in the trees and not in the PDF.

The tree of a chapter in 1.x says nothing of the book, so the joined tree has the anchors in the order of a single document, and one place for the contents, that of the first list.

The tests are in `tests/chapter_seams.rs`: the counts, with an edit in the last chapter, the title of the chapter before, the marks, the breaks, the part, and the findings.

**Notes after a split box.** A retry can still hold the previous page's
column widths. A cut taken from those columns gives the new page the wrong
space for its notes. Only take that cut on the live page. In 174 variations
of a box with a note, 25 had text over the note before the fix and none
after it. The published chapter comparison ran all 630 chapters again,
including the fourth cached partition when run with three workers.

## 482. The editor loads composition separately from publication

Status: implementation in progress (2026-12-30), #2451 and #2805.

Opening a chapter needs the parser, font handling, citation styles, layout,
the document tree, diagnostics and the editing operations. None of those
needs the output writers. The editor can load a session built with
`--no-default-features --features layout-ffi`. It uses the same protocol and
engine as other sessions. It lists no export formats and rejects an export
explicitly. A host that needs writers loads a publication build on demand.
The usual session, Node adapter and C library keep their existing formats,
including the smaller build with `--no-default-features --features ffi`.

A separate file is useful only if it reduces the first transfer and keeps
the same pages, font matching, warnings and edits. The worker comparison uses
both builds on identical inputs. The interactive module must not be used as
evidence that a publication was written by Rust.

## 483. Ship the native command under the existing executable names

Status: implementation in progress (2026-12-30), #2451.

The six release binaries are built from the Cargo target `postext-native`.
The GitHub release assets, package managers, npm launcher, container and
Python and Rust command clients continue to look for the same file names
and SHA256SUMS. A release must have a verified executable for each target,
all with its version. No installer may silently substitute the 1.x command.
The source of 1.x remains a comparison tool while the public contracts are
being checked. A 1.x rollback uses the previous tagged artifacts.

## 484. Keep the 1.x engine in a source checkout only

Status: accepted (2026-12-30), #2451 and #2805.

The first 2.x distribution must use Rust for composition. Keep the
reference implementation available to developers who clone the repository.
The reference has no place in an npm tarball, installed executable, SDK,
container or production web chunk, even behind an environment variable or
a lazy import. Retain the public JavaScript functions, types, host adapters
and viewers. They call the Rust engine. A missing capability must be
visible and must be fixed before switching a supported host. It cannot
silently select 1.x.

Check the artifacts as shipped. A passing test run from a checkout can
still import files that are missing from the package, and inspecting the
entry point alone misses unreferenced files copied into a tarball. Use
isolated consumers and compare the files they install with the contents
and import graph of the release build. Do not publish a 2.x package with
an incomplete engine switch.

## 485. Opt-in external PDF validation stays at the command boundary

Status: accepted (2026-12-30), #2451. Updates the command exception in the
earlier migration decisions.

A normal composition or export must run entirely in process. The explicit
1.x option `--validate` asks the command to run an independently installed
veraPDF after writing the PDF. Keep this option for existing users and the
container. Only the executable can invoke the validator, never the Rust
library or a WASM session. No document setting can request execution.
Reuse the writer's resolved conformance targets. Document missing tools
and missing targets as informational notices and report failed checks to
the existing warning policy. Do not download or bundle a validator.

## 486. Resolve the child IDs of a frame after assigning the final block IDs

Status: accepted (2026-12-30), #2805 and #2451.

The screen editor climbs from a selected block to the enclosing frames using
`callout.childIds`. The visual comparison groups frames by their style and
split state, so drawing the right text at the right coordinates did not catch
a missing relationship. Keep the compact fragment ranges in Rust. When
exposing a tree, record each frame's inner rectangle, span and placement,
then resolve the IDs after merging lines and naming each facing copy. Link
all descendants in their reading order within that column or floating layer.
A continuation owns only the children printed on its own part of the frame.

Check the names against the actual blocks in the tree. Include nested boxes,
splits and the other half of a spread after an edit. Run the existing
Sandbox selection tests against the installed engine as a separate check.

## 487. Keep editable whitespace on the original source axes

Status: accepted (2026-12-30), #2805 and #2451.

Publication layout can omit whitespace that an editor needs for a selection,
a caret or the next keystroke. A view flag on the Rust document enables
this distinction in the same parser and composer. The session advertises
`editingLayout`. Switching the flag opens a new document revision. The view
does not change project files, the author's line endings or print layout.

Recover omitted characters at the parser's source boundaries. Keep blank
paragraphs, explicit empty lines and their indentation, while excluding
Markdown delimiters. Record unprinted trailing spaces separately on a line.
The drawing width stays fixed. Hit testing and the tree use the same source
range and space advance in either writing direction.

Keep the identities of the two items in a shuffled matching row. A label
search would select the wrong answer for two identical labels. Bank words
are relative to the exercise, which may span several bank directives.
Only authored words get a character map. Answer copies lead back to the
question.

## 488. Forecast keystrokes with the same Rust layout as the worker

Status: accepted (2026-12-30), #2805 and #2451.

Keep the synchronous editing session separate from the authoritative worker.
A no-op edit warms the chapter and compares its pages against the worker.
A refused prediction leaves the visible document alone. Retain the timing
budget for larger reflows. For an edit too expensive to forecast as a
chapter, ask the session whether the paragraph preserves the flow.

For an ordinary column bounded by the start and end of the document, a split
or a join can reuse the measurements on both sides. Read the bounded source
again to detect structural changes and use the normal column solver. Rebuild
the location index because the split can change every subsequent block ID.
If the solver needs another page, the regular publication pass takes over.

The worker client consumes its previous compact reading. Synchronous reads
may coexist during a repaint. Copy only the paths to shifted source offsets
in these reads and reuse unchanged pages and shaped segments. Test the
installed tarball against fresh readings after letters and both kinds of
line break. Keep the 1.x slice compositor and its balancing code in the
checkout only.

## 489. Keep reference placement out of installed diagram previews and edits

A standalone diagram used the reference figure builder to determine its
scale. That kept table layout and caption placement alive in the installed
module. The session now draws a diagram on one sheet with the host's fonts,
using the same Rust function as `Engine::draw_diagram`. The reader receives
the score representation used for a page. An explicit host measurement
callback can supply the drawing while the publication retains its own scale.

The checkout owns its placement checkpoints. The installed worker and book
runner have no checkpoint implementation to call. Keep helpers used for
source offsets and page renumbering in view updates, as well as the public
measurement, parsing and output APIs.

Record both the assigned modules and those with a nonzero rendered length.
A re-export can appear in the former with no executable bytes. Reject
reference drivers even in the assigned list and reject emitted reference
figure, table, block, composed-page and checkpoint implementations.
Declaration files for shared public types are allowed. Exercise the guards
on deliberately contaminated graphs before testing the packed artifacts.

## 490. A host can place a story across sessions

A chapter host knows which later chapters contain named pages. Supply that
map to the Rust router after it has considered local targets. The sender
fits the story once. Its exchange tree carries the source of the page
fence, the definitions of notes it calls, the original UTF-16 offsets,
numbering state, frame metrics and the first row that did not fit. The
first call of a note determines which side sets it.

A receiver stages the source in a separate file for each incoming story.
Rust measures the fence in the sender's numbering context and gives the
remaining rows to its normal frame queue. It rejects a mismatched file
count, additional text outside a fence and invalid cursors. The original
editor addresses survive another hop. A receiving chapter reports the
reading page of a heading, anchor or index entry while the entry still
belongs to the sending chapter. An absent destination reports each page
where the rule sends the remaining words to the next leaf.

This is working state between *matching builds* in the same book pass.
It is not a new project format. Use the same resources and font files
and rebuild from the sender if they change. A changed set of story files
opens a fresh session document. A reader of the public TypeScript tree
can still inspect the parsed story blocks. The TypeScript adapter does
not measure, split or place them.

Check the Rust session transfer in `book_jumps.rs`. Run the existing
35 chapter tests against the distribution with `pnpm --filter postext run
test:packaged`. A tiny fixed-advance test font reproduces their stub
measurement. The offline npm test also follows 900 words over multiple
pages in the bundled font, checks a note and anchor and counts every word.

## 491. Keep a placed object distinct from the paragraph that cites it

A paragraph can refer to several objects and continue over several pages.
Both its first piece and an illustration used to have the same interchange
ID. A reflowable reader collecting pieces of the paragraph could discard
the picture, video or table, even though its box was on the page.

In the interchange tree the first piece keeps `block-{chapter}-{index}`.
Later pieces append `-cont-{first_line}`. The single numeric suffix lets
the existing readers recover the paragraph key. The first line is counted
in the original paragraph. Each placed object has its own address
`object-{chapter}-{index}-{page}-{at}`. An address names a placement
within a composition. The editorial resource ID stays in
`resourceBlock.resource.id` and the original source location is unchanged.

Exercise this relation with two objects and a split paragraph in
`document_tree.rs` and with the existing reflowable EPUB tests (#2448).

## 492. Keep the requested CSS family available to the painter

A CSS host can supply a file to a PDF font provider after composition.
If an inherited family was absent during layout, putting the proof's
substitute in every segment overrode the family's four block faces. A
provider then got no request for the intended italic or bold face.

For CSS matching, inherit the block face when the requested cut, size,
slant and figures agree and the family is missing. Preserve explicit
named styles, declared substitutes and fallbacks used for missing glyphs.
The actual glyphs, metrics, substitution warnings and native face selection
stay as measured. Supplying the files *before* composition remains necessary
for accurate breaks. This is how the Arabic and Hebrew tests provide the
same cuts to the native shaper and the PDF writer.

The default SDK matching policy keeps its physical face even on a proof
with missing families. Check both policies in `document_tree.rs` and
request and rejection of the late faces in `fontFaces.test.ts` (#2448).

## 493. Fingerprint resolved frames for the viewer's paint cache

The canvas can reuse an unchanged template page across two layouts. In a
native composition its `layoutKey` is computed in Rust over the resolved
frames and their blocks, including labels, ink, glyph families, positions
and geometry. Walk the existing interchange values once. Omit source
addresses that move when an earlier page gains words. Preserve text,
colours and the attributes that can affect a frame. A placed file or
resource that could change outside the snapshot prevents reuse.

Include the registered font cuts and their bytes. Compute the identity
of each immutable cut lazily, once, and discard that identity when the
font catalogue gives a copy a new family name. A viewer still incorporates
the paper, page number, running heads, loose notes, see-through layer and
rendering options. The key is an opaque local cache hint for the same
engine build, with no stability promise across versions or toolchains.

Exercise source shifts, a new insertion, an independent side frame,
font aliases and a colour change in the engine tests. The original canvas
tests cover three pages, the scale, finish and form options, and clearing
the bitmap (#2474, #2805).

## 494. Share the language tables of a WASM instance

The public word boundaries and hyphenation calls use the dictionaries of
the Rust paragraph composer. Compile the built-in tries lazily. Several
sessions on a single WASM instance can refer to them through `Arc`. A weak
reference to each pool lets the last session release it. Font choices,
exceptions and names remain private to a session. The standalone
language API uses a separate handle so that changing an exception cannot
change a book that is already open.

Keep the per-language minimum lengths available before browser startup.
Generate the nine exceptions to the 2/2 default from the same data as
the Rust dictionaries. The JS package also includes the attribution
text. It excludes the packed word lists, Liang patterns and the former
dictionary implementations. During asynchronous startup, a synchronous
`wordListBreaks` can still use the host's `Intl.Segmenter` provisionally.
Call `loadWordLists` for final breaks. Synchronous hyphenation in a browser
requires a ready engine, as does synchronous layout.

Run `python3 rust/migration/language-data.py` and
`pnpm --filter postext run test:packaged`. The comparison disables the
old WASM accelerator and checks the public entry against the checkout for
every supported dictionary, three limit sets, exception precedence and
1,100 mixed-script strings. The isolated package test additionally checks
that matching exercises do not need a browser to reconstruct their styles
from a completed layout (#2444, #2451, #2805).

## 495. Give each printed line number an address

Preserve the association made by the counter while it chooses lines to
number. A `Page` owns its `line_number_marks`. Each mark holds the
printed label, the counter value and the column, fragment and placed
line indices on that page. Initialize the new field to an empty slice
when constructing an unnumbered page from a Rust struct literal.

HTML and EPUB can follow the same association across column breaks and
continuations. In the exchange tree, `lineNumberMarks` addresses a row
of the block by its exported ID and zero-based line index. Skip list
markers and other non-body rows when translating these indices. Keep
the existing margin decorations for painting and fixed layout.

Exercise a poem spanning several pages in `line_numbers` and `reader`,
and check both kinds of EPUB with the installed engine (#2448, #2805).

## 496. Use the book's CSL processor for the citation package

Expose the Rust processor through `formatCsl`. An application can describe
a style, render all the clusters together and request its choice of works
for a bibliography without opening a dummy document. A catalog request
passes only identifiers. Independent CSL styles and locale overrides can
supply their own XML. Keep access to the XML records for callers that
read them synchronously, including before a browser has started WASM.

Build `postext-citeproc` against its peer. The checkout can still run the
reference suite with citeproc-js installed as a development dependency.
The package check requires the Rust adapter and consumes its archive
alongside the installed `postext`, with no copy of citeproc-js resolvable.
Check `format_csl` in the session protocol suite, the four existing
citation suites and `node rust/migration/package-check.mjs --all` (#2451).

## 497. Keep the application citation hook

When an application registers its own processor, send its formatted
runs in the book context. Keep links, emphasis, numbers, chapter lists
and narrative names. Rust still places each occurrence in the text,
footnotes and captions, and owns the coordinates and the bibliography.
Do not pass callbacks or arbitrary HTML to the layout engine. The
bundled catalog needs no host formatting. An edited catalog, including
a changed locale file, has the same privileges as a custom processor.

Key the short formatting cache by the registered engine too. Switching
processors on a previously composed book must invalidate the affected
pages. Test this in `book_context`, in the isolated npm consumer and in
the original EPUB citation tests (#2444, #2451).

## 498. Keep wrap ownership and box semantics in the public tree

A column retains the objects that shorten its lines, including the
clearance, the logical side and the optional bands of a cropped image.
Record them when assigning the fragment to its final column, including
an earlier band. The width includes the gap. A refused wrap has no
exclusion. The Rust bands start at the column edge and the top of the
owner. The exchange tree adds the offsets once. When constructing a
`Column` from a Rust literal, initialize `exclusions` with
`Default::default()` for an ordinary column.

Retain a box icon's resource key, read the first title even if it came
from the style and mark repetitions as artifacts. A browser can resolve
a missing running face at paint time, just as for paragraph text.
Preserve the accessible term and definition structure of glossaries that
link to a printed page. The reflowable writer coalesces code of the same
style across the shaper's space boundaries.

Run `text_beside`, `document_tree`, `callouts` and the EPUB tests. Their
fixed half-em fixture now supplies the font for native measurements as
well as the original canvas for the checkout (#2448, #2451, #2805).

## 499. Pass measured joints through the exchange tree

A letter can kern against the other side of a word joint. The joint
can also lie inside a single ligature. The intervals in decision 158
already record the advance before each joint. Reuse those intervals
when writing the segments of an intact run. Counting the advances of
the glyphs on each side disagrees with the breaker in both cases.
Keep the narrower boundaries of links, readings and inline marks.
A formatted paragraph that falls back to word-by-word layout for an
overwide word still keeps intact words as one measured box.

Check both trees against one another for soft hyphens, a hard
compound, a ligature and a kerned pair. Keep the existing narrow
three-column list fixture and the Catalan PDF placement tests.

## 500. Preserve positioned runs in designs and the language of an edition

The public tree carries design text in logical order. To draw it, a
reader needs the order on the page, the direction of each run, and the
offsets and scales of positioned ink. Use the same visual ordering and
ink data as a body line, including on a mirrored page. Only join words
of one look and embedding level. A formatted heading can also carry a
chip through a `{titleText}` field. Keep its span through fitting and
pass the measured box to the reader. A plain field and a cross-reference
continue to omit the chip.

The edition chosen by a caller belongs on the resulting document.
Attach it outside the retained layout and resolved settings, as in the
reference API. A subsequent call can reuse those pages while publishing
a different language. Test this in the parallel bundle, the isolated
package and the PDF catalog and XMP, with independent choices for the
shaping language and the hyphenation dictionary.

## 501. One foreground layout for measurements and editing

Passing a 1.x `MeasurementCache` to `buildDocument` should avoid a new
composition when the settings and most of the text stay the same. In the
web engine use its identity to keep the last Rust session. Do not copy
measured paragraphs to the JavaScript block map. The session, face
revision and measurement generation determine whether to keep the work.
A different cache or a changed face discards it. An explicit editor tape
takes priority, so a background build cannot replace the edited chapter.
Keep at most one session between builds. Return fresh pages to a cache
caller, even if the caller changed a previously returned page. Only
explicit tapes share pages across results.

Keep the prior Markdown and configuration as values so a caller can reuse
and mutate an input object. Use the existing configuration fingerprint.
Read resource descriptions once per ordinary build. During a tape edit
the same list means the same assets. Discard these values with the layout
instead of retaining a global manifest. Host resources and fonts remain
under the host's control.

The public dictionary, exceptions, author names and hyphenation limits
follow the last completed build. Keep paragraph-local settings scoped to
that build. Query the edition for the names when the book keeps them
whole, including authors read from front matter. Leave both the layout
and the host's independent language session available.

Test the reference block keys in a checkout and observe actual session
edits, document opens and invalidation on the WASM adapter. Also test
mutation and the public language queries outside the checkout. Compare
fresh, cache and tape calls with `node rust/migration/measure-build-cache.mjs`.

## 502. Limit inlining for the browser session

Larger WebAssembly functions increase the cost of the host's optimizing
compiler. In a short editing workload the process continued to grow after
linear memory and the JavaScript heap had levelled off. Compiler traces
located the largest requests in block measurement and tree emission.

Set the LLVM inlining threshold to 65 for the pinned web build. Keep the
native and other session profiles unchanged. The [measurements](BENCHMARKS.md#limiting-llvm-inlining-in-the-web-build)
compare output digests, host memory, composition and download sizes on
the same books. Repeat them when changing toolchains. Host flags, source
annotations across the layout engine and a second binary are unnecessary.

## 503. Resolve press separations before linking swatches

The exchange tree and a number of output consumers identify an ink by
its preview colour. Two spot inks with the same preview can otherwise
reach one plate. Overprinting a colour and knocking it out can also
become indistinguishable.

Reserve authored preview colours first. When a collision needs a unique
key, give the paint the closest unused single-channel neighbour in a
fixed order. Reuse that key for repeated occurrences. Keep the ink
specification, name and overprint setting. A linked colour takes its
key from its palette entry. Ordinary process collisions retain their
existing first-match interpretation. Copy the settings only when
a collision requires it.

An explicit transparent fill overrides an inherited one. Keep the
opacity of individual gradient stops through the tree and preserve
the CSS alpha of cell fills when available. Check both the Rust print
policy and the resulting PDF separations and masks (#2448).

## 504. Preserve source and placement details for output consumers

Keep an authored heading break as a UTF-16 position in its plain
title. Do not introduce a word space between adjacent ideographs.
Use the same boundary for bookmarks and the running title. In the
running text keep the measured orientation of upright groups and
combined digits.

Pass the PDF master of a drawing, its accessible label and any
caption fallback along with its placement. Keep decorative content
out of the fallback. Preserve rule geometry, small-cap size changes
and the bottom of full-width floats in the exchange tree. A writer
can consume these directly without parsing markup again or estimating
where the next columns start. Test the tree in Rust and exercise the
actual output through the PDF package (#2444, #2448).

## 505. Distinguish a missing glyph from a missing family

An installed layout can have access to several bundled families that
the author did not request. Taking the first matching glyph in that
library can move every word after a missing character. It also stops
the PDF provider from supplying the declared symbol face at output.

Add the `requested` font fallback policy. When a text family is
available, the named stack and symbol family determine coverage. When
no text family in the stack is present, let a permissive proof use the
available registered faces and report the substitution. Strict font
checking remains independent. The default SDK policy and the fully
declared policy keep their contracts. Advertise the choice through
`requestedFonts` and request it for packaged builds using defaults.

Exercise the compact stack, long cascades, the session open protocol,
the no-file proof and the PDF's visible positions and embedded faces.
Keep multiple styles in one grapheme in the exchange tree. The base
and a styled vowel sign share a shaped cluster and one advance (#2448).

## 506. Resolve the script of punctuation before dividing a font into files

An Arabic quotation can begin with a guillemet from a Latin subset.
Use the word's script before selecting glyphs from the individual files.
Apply the same rule to the cached measurement and to the final run.
Keep the legacy staged run convention for callers using its wire format.

Measure isolated Latin-1 cells inside horizontal CJK text with the
script of a standalone Latin run. Include that choice in the width cache
so that measuring the same character with a different context stays
independent. Keep a closed dash with its prefix in optimal ragged text
and allow the script-aware breaker to measure the formatted word. In
plain justified and greedy text keep the measurement seams on both sides
of the mark, independently of whether a line can end there. This affects
kerning as well as the segments in the exchange tree.

Check Arabic and Persian widths with the same subset files, a quotation
between ideographs and a dated reference in Chinese. Exercise both the
requested size and a browser's cut size at the PDF writer. When the
composer runs without Canvas, create the latter input by measuring at
the cut size and giving the writer the original CSS request. Keep the
word, glyph and placement assertions for both engines (#2444, #2448).

## 507. Use the book composer for standalone line measurements

The public `measureBlock` and `measureRichBlock` calls used to ship the
plain and styled TypeScript breakers even when every page came from Rust.
The distribution now redirects their entries, and the unbounded design
line classifier, to the installed session. A checkout can still run the
old entries for comparison. Reject a release graph which renders either
former breaker, the old CJK composer or the text preparation they used.

Use a separate paragraph worker under each host. It shares registered
fonts and dictionaries and can be called before opening a document or
while editing one. Resolve its neutral style and line surface once. A
font registration invalidates this worker. Changing standalone word
rules does not alter a book. Keep the four CSS emphasis faces independent
even in libraries small enough for inline font stacks.

The input is literal text or parsed spans. Expose item addresses in the
coordinates of the calling API, including its stride between forced
pieces. Translate fixed breaks back into solver coordinates before
replay. A rejected overfull solution has no trace. Ordinary horizontal
words can be returned from the accepted measurement before drawing.
Other lines use the segment writer of the visual tree. The wire encoder
serializes those values directly with the traits of `serde_core`, already
present through `serde_json`. This avoids allocating a second tree of
owned keys and strings.

Compare all fields using the four independent control sets of
`measure-paragraphs.mjs`. Run the package outside the checkout with fonts,
trace replay and a book open in the same process. Exercise malformed
inputs and the lifecycle of the Rust and session APIs. These controls
do not establish parity for arbitrary inline objects or Canvas stubs
(#2444, #2448, #2805).

## 508. Resolve section margins against the selected trim

A partial design can supply a smaller page and preserve the book's
cover style. Both the Guide and a sample book retain cover margins
larger than a 13 × 20 cm page under a shipped design. Failing the
whole book makes the design picker unusable. Continuing with a negative
text frame makes placement and selection unreliable.

If the two margins on an axis leave less than one pixel, use the page's
margins on that axis for this section. Keep the perpendicular overrides,
the section's columns and the original settings. Apply the same rule to
the margins of a part divider. Report each ignored
setting and the value in effect through the existing configuration
notices. Resolve side-column shares against the same effective area.
Validate the resulting frame normally. Invalid page defaults, unreadable
dimensions and impossible column or gutter settings remain errors.
Test both axes, restoration on a larger page, errors and the actual
design and book combinations in the Sandbox (#2451).

## 509. Preserve the cut above a spanning box during final column balancing

A column can make room between blocks to reach a cut that already fits
its lines. Counting that space again when balancing the closing band
can add another grid line above the next full-width box and move text
back from the second column. In the reduced example in `span_cuts.rs`
the gap is worth 24 px and moves one line.

Carry the accepted depth of each band that ends at a spanning box into
the closing search. Identify the start by item, piece and visit, even
if it has moved to a different page. Reject a depth that no longer
fits. The search for each new closing band still has its own budget.

Keep the per-band retry in Rust. In the Spanish `senales` paged HTML
fixture, the third spanning box needs two lines above it to respect
widows. The global pass limit in 1.149.1 discards the one-line attempt
before it can grow. In a disposable copy, changing only
`MAX_BAND_PASSES` from four to five recovers the two-line cut and
the five-page result (#2807). Keep the original six-page recording.

## 510. Read the logical Braille edition directly from the session

An embosser uses its own line widths and page breaks. The 2.x package
opens the manuscript in Rust and calls `braillePages` without print
fonts, a canvas or print pagination. The book-wide context supplies
heading targets, article numbering and glossary entries (#2808). Preserve
an explicit title even when it happens to be the name of the file used
to open the chapter. Use its source ID as the fallback.

In `postext/braille`, keep `renderToBrf(options)` for editable rows and
BRF. Add `renderToPef(options, metadata)` when the caller only wants a
PEF download. The second call returns XML and the page count without
making a BRF or copying all the Unicode rows into JavaScript. Both
report the resolved settings, warnings, language and title. The Sandbox
uses this path for PEF and supplies the date at download time.

A host may register its own citation processor. For that case alone
the adapter supplies its formatted runs and positions for the whole
manuscript, including captions, and asks Rust to use them. An explicit
request without a supplied context fails. Ordinary sessions still
distinguish a chapter in a publication from an independent manuscript.

Keep the synchronous APIs for a transcriber's own cells, pieces and
custom code tables, including `brfOf` and `brailleToPef`. An edit to the
returned cells must reach either file. Exclude the old chapter walker,
inline translator, placement and citation passes from distribution.
Check both rendered modules and files and try a forged build graph.

## 511. Attach the publication writers to the existing WebAssembly session

An editor needs layout before a user requests an export. Reopening the
book in another copy of the engine would duplicate fonts, resources,
memory and pagination. Link the full Rust library once. In the 2.x web
build split out the functions reachable only through the guarded
publication entry point. Keep indirect targets, shared dependencies,
layout, editable Braille cells and the public ABI in the first module.
The transfer cost is [measured separately](BENCHMARKS.md#web-publication-on-demand).

Use the same memory and function table. Name imports with a digest of
the linked input and the partition. Verify both file hashes when using
prebuilt artifacts. Test repeatability of both halves. Do not mix builds
or use the digest as a trust policy for user-provided modules.

Until linking succeeds, advertise no publication formats and reject an
export at the Rust boundary. Share in-flight requests per instance. A
failed download or version mismatch must leave the edited revision
available and allow a retry. Test this in an isolated offline installation
of the npm packages. Native libraries, custom single-file WASM builds and
the layout-only target retain their independent feature selection.

The 2.x package exposes this through `postext/session`. The choice of
writer for each [Sandbox view](sandbox/README.md) is verified separately.
The 1.x composer remains runnable in a checkout only.

## 512. Build browser JATS and BITS records from the Rust manuscript

Status: accepted (2026-12-30), #2448 and #2805.

The public writers return a structured record. Editors inspect its
metadata, warnings, abstract, bibliography and figures before deciding
what to submit. A string of XML alone cannot satisfy that contract.
Return these fields directly from `scholarly::Record` and leave large
files in the session's companion slots. The caller can still change
the record before building a deposit or an archive.

A host may keep document resources in a database and offer a drawing
callback. The file handles need not be strings or portable. Prepare
the manuscript once. Request the referenced resources in first-use
order, send the original file or validated RGBA bytes back by index,
and consume the preparation on delivery. A host without resource
callbacks can skip the exchange. Rust assigns paths and identifiers,
encodes pictures and writes both vocabularies. Use the same adapter
as Braille to pass a caller's citation runs, including caption citations.

Exclude the previous article and book writers from both the runtime
graph and the package. Keep DOM inspection, synchronous archive
assembly and Crossref submission XML for caller-owned records in
TypeScript. The session export API continues to offer Rust archives.
[The browser and package checks](sandbox/README.md#scholarly-downloads-from-installed-packages)
compare the entire record, including the bytes and order of media.

## 513. Give the editable Word writer the manuscript and its editor identities

Status: accepted (2026-12-31), #2448 and #2805.

An editable Word export belongs to the source chapters and resources.
The user can change text in several chapters in Word, delete the custom
XML, ask the editor to rebuild the map, then merge the changes with
a newer manuscript. This needs the original chapter ids, titles, file
handles, timestamps and offsets as well as consistent fragment boundaries.

Use the same Rust writer for the flowing book and its plain review copy.
An optional [editor descriptor](../crates/engine/src/publication/word/editor.rs)
binds the external identities and a host's font plan to the manuscript.
Keep arbitrary media handles out of project paths. Recheck embedding rights
on the prepared faces. Compare authored settings before filling in defaults.
Preserve an empty draft without adding the scaffolding used to open it.
Give the native writer its own version in the review trace. Preserve the
existing map format for readers of earlier exports.

One traversal yields the text, review fragments, styles and footnotes
for map recovery. To make a file, also write the archive. An application
that paints SVG previews can hold the prepared document, supply bounded
PNG responses in any order and finish once. Reuse identical media bytes
across drawing relationships, including those in running heads. Missing
previews use the native renderer. Closing or changing the book invalidates
the preparation. A host engraving music can supply rendered systems
before either operation.

In flowing documents, full-page plates and composed pages start a new
section. Keep floats outside the list or box that cites them. Preserve
the same fragment order in both review designs. Use the printed exercise
key, including the answer text. Generated numbers remain separate from
the source of a worked solution. Keep a drawing with a clickable play
mark and QR code when a video lacks a poster. The old writer sometimes
needed a link in its place. Keep unrenderable figure fences and orphan
notes in editable source controls.

The installed `postext/word` exports use this path for `semanticDocx`
and `semanticExportMap`. Keep the old implementation in the checkout
for comparisons. The facsimile API accepts caller-owned pages, and its
adapter and the synchronous review importer still have separate work.
The [Word checks](sandbox/README.md#editable-word-files-from-installed-packages)
distinguish the three export modes.

## 514. Write the transferable tree one page at a time

Status: accepted (2026-12-31), #2451 and #2805.

A reader of a PVDT v1 frame expects its exact property order, shared
symbol table, running integer delta and checksum. The old path held the
whole book as editor values, translated that to a second complete tree
for the codec, then assembled the frame. In a 2,700-page Arabic book
the frame itself was about 52 MiB and the additional peak live memory
during that call alone exceeded 1.3 GiB.

Let the [codec](../crates/layout/src/vdt/compact/source.rs) borrow each
node in the producer's representation. A page at a time can now pass
through the same encoder as an existing `compact::Value`. A whole document
keeps only distinct symbols across pages. Write the header first,
visiting any drawings needed to compute warnings in reading order.
Keep the numeric streams, finish the string table and reserve the final
size once. Page requests and edit patches borrow their smaller trees
directly. A full refresh requested through `treeChanges` uses the same
stream as the initial document.

In WebAssembly the producer and encoder alternate in one thread.
Native builds can prepare pages while the preceding page is encoded.
Give each producer one slot, always read in page order, and compute on
the calling thread when a producer cannot start. Dropping the reader on
error releases the producers. Keep the existing per-process worker limit.
The immutable Rust view and the JSON API still have their original types.

Test both the byte sequence and the live allocations. A successful decode
alone would miss a change to the wire representation. See the [transfer
measurements](BENCHMARKS.md#transferring-composed-pages-on-31-december-2026).

## 515. Compute the ink of Arabic words when their extents meet

Status: accepted (2026-12-31), #2444 and #2451.

In a profile of the Arabic book in a scrolling view, checking the marks
between adjacent lines accounted for 1,991 of 14,854 samples. This work
belongs to the document warnings included in the transferred tree. It
also runs when an application asks for the quality report directly.

Keep the test of line heights, baselines and horizontal extents. A pair
can contribute only where its words overlap and at least one carries a
mark. Compute each word's ink on first use in such a pair and retain it
for the other comparisons on these lines. Each worker reuses the space
for the edges and pixel coverage of one word. Close each glyph in order,
reset its winding rows and clear the previously used pixels before the
next word. Retain the same coverage threshold, subpixel depths, emission
order and cancellation checks.

Compare the accumulated coverage with a complete scan, including a change
of raster dimensions between uses. Check the encoded warnings along with
the rest of the tree and compare the public editions against 1.x again.

## 516. Measure the words of a score with the document’s own fonts

Status: accepted (2026-12-31), #2444 and #2805.

The installed worker owns its fonts in Rust. It has no reason to install
the same files in a browser canvas. The host that drew the labels of a
score nevertheless tried that canvas. In 77 comparisons of the guide,
the size of a bar number depended on the host. For example, the Spanish
edition used 31.89 pixels for a number that fits in 30.49 in Lora.

Keep Verovio optional and outside the core. Move the SDK's existing
reader of its SVG, its path transforms and the fitting of text into
the engine. Use the same functions on the SDK and WebAssembly paths.
Make the session accept one system at a time with the original SVG as
a binary payload. It can return its items on request. The layout and
Word adapters need only the resulting SVG, height and left extent.
Take the font library from the live session, including project fonts.
A direct request without an open book can use the registered faces.
Keep the original canvas implementation in the reference checkout.
Do not cache fitted labels across unrelated font libraries.

Check the metrics, transformed outlines, first-system indentation and
handling of incomplete drawings with a synthetic label. Compare both
host paths on the recorded editions and check the installed module
graph for the removed reference code.

Select the file of a split web font by the base of each grapheme.
Keep adjacent graphemes together in a run of the same file. Otherwise
Japanese and Chinese digits can take the width of a missing glyph,
and pairs of digits in an italic face can lose their adjustment.

The [installed comparisons](sandbox/README.md#fitting-score-labels-on-31-december-2026)
retain the one deliberate change to the recording without Times.
It can be checked independently on a machine with Times New Roman Italic.

## 517. Look through a run boundary when a generated list separates titles

Status: accepted (2026-12-31), #2444 and #2805.

A page-wide heading ends a pagination run. When its next block is an
index directive, looking only at the source skips it as a possibly
empty list. With another heading after the list, that lets the first
title give up its grid space even when there are visible rows between
the two. In the Spanish guide this put one extra entry in column one.

Pass the first item of the following run to the existing test for a
consecutive heading. Use it only to tell whether a list actually
emitted an item. Keep the existing rules for margins, hard breaks,
empty lists and closing a band. Do not feed another block to the packer.

Check the first row of a filled index with and without a later title
and the existing empty-index comparison. Compare both HTML layouts
of the published guide and the recorded book collection.

## 518. Give the public diagram renderer the same painters as a book

Status: accepted (2026-12-31), #2444 and #2805.

Fences, resources and previews already use the native diagram library.
The synchronous `renderDiagram` API also promises editable drawing items
and accepts an application function for measuring labels. Shipping the
reference painters to handle those two details pulls their entire layout
implementation into an installed application.

Keep full-precision items only on request, as each native painter writes
the same strokes and labels it would put in its SVG. Apply the print
minimum to both forms. Measure labels in registered faces with the same
worker as a book. For a caller with a custom measure, ask for the missing
labels together, then draw again with the answers. Wrapping can reveal
new labels. Keep the answers local to that call, and distinguish measure
functions and font revisions in the result cache. This keeps the main
module free of host imports and the callback synchronous.

Compare complete drawings against the checkout for every diagram
language and theme, including custom measures, hints, links, warnings
and failures. Test the public function on an installed package and
reject the reference painters and graph layout in its module list.

## 519. Keep the explicit font of a code run or chip in the page exchange

Status: accepted (2026-12-31), #2444 and #2805.

A book may choose a special family for symbols in the text. An inline
example that sets its own family replaces that list in the 1.x viewer.
A new symbol face in the guide made every example of code announce it
after the code face, even when the code used no such glyphs.

Write only the explicit family for a run set entirely in the face
of the code or styled chip. Compare family names so a web font split
over multiple files does not gain an extra family. Keep the body's list for words that ask for the body, and preserve the
chosen fallback when a glyph actually came from another font. Do not
change shaping, color, line breaking or font selection. Check a book with
both kinds of text, the guide translations and the recorded book suite.

## 520. Make parsed diagrams available without a second set of readers

Status: accepted (2026-12-31), #2444 and #2805.

The four source languages use one internal Rust model. Its old test
serializer discarded the difference between an omitted flag and a
required false value, and grouped unknown and empty sources. The public
parser must preserve those distinctions, even for an incomplete fragment
being typed in an editor.

Expose the model through the same interchange used by the readers' tests.
Keep optional fields absent and retain empty array slots in quadrant
labels. Preserve the format and type constants as synchronous data in
both builds. Leave a caller's editable representation in the host.
Check all four readers against the checkout including damaged sources.
Reject their reference implementations in the installed graph.

## 521. Keep a paragraph's index marks off its floating illustrations

Status: accepted (2026-12-31), #2444 and #2805.

A paragraph, a figure that it calls and the rows of a table it calls
may all use the same source block. Their positions in reading order
need not be adjacent. The number printed in an index already uses the
actual line. Resolving the link took the last fragment that started
before the mark. That could select the caption or cell of a later float.

When finding a mark within text, consider the fragments of that text,
just as the printed folio lookup does. A reference to the resource
continues to use its own figure or table. Check a paragraph with both
destinations and all index links in the paginated HTML guide editions.

## 522. Place a floating resource at the first citation across chapters

Status: accepted (2026-12-31), #2444 and #2805.

The [document format](../../docs/document-format-resources-en.mdx#first-reference-numbering)
numbers a picture on its first mention. A float claims the first free
slot following that mention. A later directive for the same picture
must not give it a second place. The per-chapter Sandbox already carries
that fact forward to the following chapters. A single native book lost
it at the chapter boundary and moved the river illustration in the
five-chapter outline example from the Lamps chapter to Rivers. The
change also moved the Wicks chapter and the final index two pages.

Retain the first eligible mention through the book. When a later
chapter declares such a float, leave the destination with that earlier
mention and consume the redundant directive. Within a chapter keep
the owning block and the existing queue reservation. Keep authored
inline placements, headings with the same spelling as a resource,
and references that do not place a float independent. Compare the
chapters, destinations, captions and repeated edits with and without
the redundant directive.

## 523. Publish a source project from the layout worker

Status: accepted (2026-12-31), #2448 and #2805.

An application which owns a manuscript can send the project itself to
the worker that already holds its fonts and the WebAssembly module. A
PDF request takes either one chapter with its continuation and book
context or all chapters in reading order. Preserve the live print and
output settings. Stage only explicitly supplied assets, assigning local
names independent of the host's opaque file IDs. Let the native session
compose, engrave and publish one immutable revision. The host may ask for
the page tree of that same revision for the preflight panel. Keep export
diagnostics and composition findings separate.

Use a separate, short-lived document handle on the worker. Loading the
publication module, completing a print job or cancelling one must leave
the active editor, its last page patch and its font registrations usable.
Share the chapter input, font registration and engraving code with layout.
Load the writers only for publication. Propagate unsupported settings
and errors without trying another writer.

A supplied page tree can be edited directly by its owner. Do not copy
this approach to the public API for arbitrary page trees by silently
rebuilding their source. Compare book and chapter previews, placement
and font diagnostics, links, tagged and archival files, media and the
printed versions of conditional content before changing the Sandbox.

## 524. Keep the author's sources separate from temporary print inputs

Status: accepted (2026-12-31), #2448 and #2805.

An editor may give the native PDF writer the Markdown files, configuration
and table resources the author would save. For example, the Sandbox
keeps chapter names and source text separate from the Markdown it sends
for layout. A print project can contain donor stories, opaque asset
names and a temporary output condition. Its configuration can contain
resolved defaults. None of those should leak into attached source files.

Accept the originals explicitly for a single export, independently of
the flags that choose PDF/A-3 or PDF/A-4f and request attachments.
When supplied, use only those sources. The native writer names the
attachments, disambiguates collisions, serializes CSV from all supplied
tables including tables not placed on the page, and reports missing
inputs. There is no host file lookup. With no override, keep exporting
the opened project's own files. Verify a chapter, a complete book, an
empty source set and a target that forbids attachments.

## 525. Forget a balance trial displaced by a previous chapter

Status: accepted (2026-12-31), #2444 and #2805.

Several segments try to fill their columns in one placement. When an
earlier trial changes its page count, every following trial past that
boundary loses its comparison with the previous placement. Undo the
tentative lines and paragraph changes in those segments. Discard the
list of failed paragraph lengths too. Otherwise the next attempt skips
the longer paragraph it would have tried in the chapter alone and
goes straight to a shorter setting. Keep the measured result in the
cache so retrying the same length need not shape the paragraph again.

In the English guide the last paragraph of the integration chapter
triggered a trial that crossed a page break. Its rejection shortened
a paragraph in each of the next two chapters, although their page
ranges were unchanged. Compare a whole project with its chapter builds,
including translated editions and edits that add or remove that paragraph.

## 526. Carry the citation calls a layout actually added

Status: accepted (2026-12-31), #2444, #2805, #2811 and #2812.

A chapter may place the book's bibliography without citing anything.
Look for the directive when collecting the book context. If a stale
context says the book has no list, an explicit local directive still
takes precedence over an automatic list.

A chapter's text is sufficient for its authored notes. The citation
processor and the compositor decide which citations generate additional
note calls. A cited work can be unknown, already inside an authored
note, printed inline or set as warichu. Counting at signs, clusters or
note bodies gets these cases wrong.

For notes numbered through the document, report the count of extra
calls in the optional `citationFootnotes` field of the VDT. Omit a
zero. Read it directly from the compositor's call table. The Sandbox
adds the counts of completed chapters to its source counters and
includes the resulting start in the key for the next layout. A print
chain uses the returned counts, replacing any provisional count from
the plan. A nonzero start supplied by the caller counts only once.

Keep the old recordings intact. Compare the frozen requests separately
from a chain that uses the new planner and the actual chapter results.

## 527. Test a lossless predictor before writing separated photographs

Status: accepted (2026-12-31), #2448.

Converting an RGB photograph to press inks precludes carrying its JPEG
stream into a PDF unchanged. Keep all four eight-bit samples at the
original resolution. Never use a second JPEG encoding to save space.

For large separated images, compare representative rows with the usual
Flate stream and with PNG Paeth filtering followed by a distance-one
DEFLATE encoder. A predictor makes runs of equal bytes common, but a
long search for matching strings is expensive and can be unproductive.
Use the alternative only when the sample shows a clear saving. Retain
normal compression for small images and repetitive graphics. The
sample estimates size, so it cannot guarantee the smaller result on
every image. Neither the pixels nor the decision can depend on worker
count. The decode parameters and Flate filter must always travel with
the filtered bytes, even if a particular stream expands.

Compare decoded picture samples, masks, embedded profile, page geometry
and renderings with the previous writer. Check the same book through
the installed worker and use independent PDF readers. Measure time,
memory and file size separately from package size.

## 528. Return the EPUB report from the writer that produced the file

Status: accepted (2026-12-31), #2448 and #2805.

Both EPUB layouts already calculate size by file type, image changes,
delivery fees and royalties in Rust. Keep that report with the last
successful publication, alongside its diagnostics and companion files.
The session returns the same fields as the native command. Clear the
report on a new document or a successful publication of another format.
An invalid request must leave the previous result available.

The host may supply cover art under a virtual project name. Resolve it
in the same open document as all other assets. A missing or unreadable
explicit cover must fail visibly. Without an override the writer retains
its project thumbnail behaviour. Keep the report and options additive
to protocol 1 and expose them through the `epubReport` capability.
A host can still export an EPUB without reading the report.

## 529. Publish from the layout worker without changing the editable revision

Status: accepted (2026-12-31), #2448 and #2805.

Use the same worker request for a supplied manuscript, virtual media,
font registrations and style configuration across publication formats.
Keep `printPdf` as a convenience call. Each request owns a separate
native session. A publication error must leave the edited page tree and
the editor's font permissions intact. Publication never selects a
different engine on failure.

For EPUB, the host provides the chosen cover and the list of registered
families that may be redistributed. Permission is local to this one
session. A private family without a permitted replacement remains private.
If a fallback is provided, supply its own files under its open family
name. Omit the private files from that publication. The document's
declaration then names the fallback under the requested name. A bundled
default must not preempt a supplied fallback just because the default
and private families share a name. The host can still explicitly register
a private original for proofing. Do not change the default PDF policy.
Carry a screen image, poster and self-hosted film by project-local names
and return opaque IDs in diagnostics and the delivery report.

## 530. Order an EPUB outline by its actual reading units

Status: accepted (2026-12-31), #2448.

In a fixed-layout EPUB the spine consists of physical pages. A named
frame may receive a heading from an earlier chapter across intervening
pages. Order the links by their destination page before calculating
the outline depth. Keep the existing order within a page, including a
part that opens immediately before a heading. Apply the same order to
the NCX and use the earliest physical heading for the body landmark.
A reflowable EPUB reads chapter files in manuscript order, so its
heading sequence must stay in source order. The two formats have
different correct destinations in the same project.

## 531. Prepare a reader cover from the revision being exported

Status: accepted (2026-12-31), #2448 and #2805.

A print jacket needs the book's physical page count. In the absence
of a jacket or an existing image a host may paint the first page. It
should be able to do either without laying out every chapter again
or moving an entire book into the UI.

Keep the publication session alive while the host prepares a cover.
Send its page count and at most one page with the document settings
needed to paint it. A selected document frame retains the original
page number and coordinates. It does not become an incremental
baseline. Return the resulting image in the binary payload of that
export. It is local to one request, cannot be combined with a project
cover name and must pass the same image checks.

Release the worker queue while the host prepares the cover. The host
may have to lay out the jacket on that very worker. Cancellation,
disposal and cover failures must release the publication session too.
A late reply cannot be attached to a different revision or job.

## 532. Use a painted first page as the fixed EPUB's catalogue image

Status: accepted (2026-12-31), #2448 and #2805.

A rendered snapshot of page one belongs in the EPUB for a library
shelf. Its original page is already present in the fixed spine. Keep
the image, manifest property and cover metadata, omit the extra XHTML
wrapper and itemref and send the cover landmark to physical page one.
The host knows whether it painted the first page. It must state this
explicitly. Do not deduce that from file names, dimensions or hashes.

A jacket or an independent thumbnail still gets a separate cover page.
Reflowable chapters do not preserve the print page, so a rendered page
there gets a separate cover too. The default stays the same for callers
that provide no flag.

## 533. Publish the exact SCORM selection from the Sandbox

Status: accepted (2026-12-31), #2448 and #2805.

Keep the user's selected sections, groups and order on the way to
Rust. Pass the tree through the existing session export, using the
same chapter numbers and half-open UTF-16 ranges as the public SCORM
package. A missing end covers the rest of that chapter. A group can
have children and a unit can have a chapter and range. Reject mixed
nodes, bad offsets and unknown settings. A selection that yields no
content must never silently become the complete book.

Use the engine's existing 1.2 and 2004 writers and their existing
fixed and reflowable course models. The host can keep chapter picking,
progress and warnings. It supplies resources and the same permitted
fonts as for an EPUB. The LMS adapter inside a course is an output
asset. It never lays out the source manuscript.

## 534. Publish a switchable HTML book in one isolated session

Status: accepted (2026-12-31), #2448 and #2805.

Use the same HTML writer and version selector as the native command.
Keep the Sandbox preview interactive. Export from the source project
in the worker. Callers with edited page trees still own those trees.

An optional ordered list of declared versions at open time chooses
the first one as the reader's initial view. Share the resources and font
permissions of that project. Compose each version independently and let
the host engrave only the scores that appear there. Advance only after
a successful composition. Preserve the earlier snapshots until the
session closes so the writer can share faces and media in the result.
Reject incomplete lists, duplicates, unknown names and edits that would
mix two revisions in one download. Never substitute one version for a
failed collection. The worker closes the private session on every exit.

## 535. Send the original project and the IDML delivery choices to Rust

Status: accepted (2026-12-31), #2448 and #2805.

Choose the active edition or all conditional text before composing.
Use the same settings transformation as the native command. Keep
short lines, reflow, independent frames, threaded stories, facing
pages and picture placement as options of the existing Rust writer.
Read linked pictures and permitted editable faces from the same
publication. A print original and its preview have separate names.
A missing file must never resolve to an unrelated project member.

The worker returns the package and transfers any companion buffers.
Only the host knows which registered faces it can offer. Rust also
checks embedding rights and reports the original family when a file
must stay out. Keep the existing download name and outer ZIP wrapper
in the Sandbox, including the bare IDML when there are no companions.
An unrelated caller with already edited page trees keeps the public
supplied-page API.

## 536. Keep paragraph direction when InDesign recomposes the lines

Status: accepted (2026-12-31), #2816.

A story's writing direction alone does not determine the base direction
of a paragraph. The reference export of Arabic stories sets the former
and omits the latter on reflow. The reader then resolves a left-to-right
paragraph. Keep the 1.x controls intact. The native writer should record
the paragraph direction and the same World-Ready composer it uses for
fixed Arabic lines. Reuse logical run order and the direction-aware
indent calculation. Let vertical text select its own composer. Remove
the obsolete manual correction warning only on the corrected path.
Opening and recomposing in InDesign is a separate acceptance check.

## 537. Print a cover sheet through the project worker

Status: accepted (2026-12-31), #2448 and #2805.

Use the same sheet input as the cover preview. Include the cover's
generated files alongside the book's print originals and screen
alternatives, and use the PDF tab's output profile and generation
settings. Give preflight the exact page tree returned by that print
job. Do not recover from a failed native export by printing a cached
preview. In WebMCP, a PDF needs neither a preview layout nor a canvas.
An in-progress job belongs to the requesting panel and is cancelled
when it closes. Keep the existing artwork, guide switches and image
downloads in the host for now.

## 538. Build the production site from this revision's Rust sources

Status: accepted (2026-12-31), #2451.

Keep the reference composer available in a developer checkout for
comparisons. Its presence there must never select what the public
site serves, even when building a revision with a 1.x version number.

Run the same build command in site CI and on the hosting platform.
Build the two web modules before Turbo resolves its cache keys. Use the
pinned toolchain and Binaryen, with verified downloads on a clean Linux
builder. A local build may reuse a pair from the same revision. Include
both hashes in the package build and check the actual site after Next
finishes. A missing compiler, a failed build or a mismatch stops the
build. Do not fetch a published engine for a different revision or
retry with the checkout composer.

Keep the deployment branch policy unchanged. This check covers the
static files and the server output. A successful local build provides
no evidence of an actual production deployment.

## 539. Fold repeated code after splitting web publication

Status: accepted (2026-12-31), #2451.

Keep the layout and publication boundary defined by the linked Rust
program. After the split, let the pinned Binaryen remove duplicate
functions, fold duplicate instructions and remove unused elements in
each half. Include the pass list in the link identifier. Verify the
imports and instantiate the pair after optimization.

In two trials of six books, this reduced both compressed and raw size
and the peak memory of the editor. A general size optimization made
the module smaller on disk but increased the Brotli transfer, time and
memory. Reordering functions increased transfer as well. See the
[measurements](BENCHMARKS.md#folding-repeated-code-after-the-split).

Check byte reproduction in two source directories, the publication
link, all exported file contents and the recorded book layouts before
switching. Leave non-web builds and the reference kernel untouched.

## 540. Check the printed pages before releasing the worker session

Status: accepted (2026-12-31), #2448 and #2451.

A PDF made from a source project already has a composed revision,
the original pictures and the output profile in the worker. Ask the
Rust preflight for findings on that revision. Return their source
positions, page indices, the page number sequence and the starting
offset. Keep the existing document option independent, so a chapter
can still update the editor and an explicit page-tree request still
works. A whole book that needs only the checks should never have to
serialize or transfer its tree.

The host selects office, press or CMYK checks using the same scope as
the panel. Keep its file IDs, inspection of placed PDF masters, warning
order, font reports and interactive links. Leave the checks of separately
supplied or edited page trees available. Exercise the same files through
the earlier page-based interface and the new report, including chapter
offsets and custom profiles, before selecting it in the Sandbox.

The physical SDK report keeps its typed source ranges, including the
measurements on a rotated page. For the panel project one page at a time
through the Rust interchange fields. This keeps visible excerpts, generated
lines, UTF-16 offsets, crop marks, fold and relief clearances and the 1.x
ordering of warnings. Reuse the SDK thresholds and colour checks. For
a placed raster check the preview dimensions and the print original's
colour model. Read spot names only from placed SVGs unless the caller
supplies a probe. Neither path requires a JavaScript page tree.

## 541. Keep SVG paint identity until the PDF selects the ink

Status: accepted (2026-12-31), #2448.

A named SVG paint carries a fallback colour and the name and tint of
an ink. The fallback can equal an ordinary process paint in the same
drawing. Keep both identities. A screen image uses the colour before
the ICC function. A press PDF follows the ink table, including aliases,
process overrides, alternates and overprint. The checked names and the
writer must read the same declarations, including styles. Keep the
original file for editing, exchange and any placed PDF master.

Resolve drawing-local keys only for vector output. Do not export them
as colours or let them enter the colour cache of another picture. A
raster fallback can use only the screen paints and needs a diagnostic.
Test by reading both the PDF colour spaces and the actual fill and
stroke instructions, including an ordinary shape with the same RGB.

## 542. Ask the font cache for the faces a template needs

Status: accepted (2026-12-31), #2444 and #2451. Refines ADR 423.

The standard header and footer use one upright semibold. Combining that
weight with every family and slant sends a plain manuscript to a font
service for three unused faces, even when the executable already embeds
the faces it needs.

Keep the template's requests with their own family and slant. Keep both
slants of weights authored by the book, including inherited text. Skip
the catalogue and its local files for a fully covered family. Keep the
existing handling of variable instances, other unbundled cuts, explicit
font downloads and fonts supplied by the book or host. The engine
describes the request. Only the optional host cache performs I/O.

Test online and offline commands against an empty cache and one with
unrelated cuts. Compare the actual pages and the printed glyphs. An
unrelated file in the cache should leave the PDF unchanged.

## 543. Distinguish a Markdown placement from its picture in scholarly XML

Status: accepted, 31 December 2026. Related to #2448, #2805 and #2819.

An image in Markdown can reuse one catalogue entry under several
addresses, each with its own description. Hosts know the catalogue
key and may keep the underlying file behind an opaque handle. An XML
reference instead addresses a particular figure.

Resolve the source with the same document lookup used for layout.
Request it once in first-mention order. Keep the placement key for
the figure, caption, references and companion path. Return its source
key with each companion, including repeated uses. An explicit image
description overrides both catalogue spellings only on that placement.
The host supplies bytes without interpreting paths or parsing Markdown.

Check both JATS and BITS with direct files and a host callback. Compare
the graphic paths, alternative text and actual companion bytes, and keep
the missing-file diagnostic when the callback cannot supply the source.

## 544. Measure and place the same text before a frame break

Status: accepted (2026-12-31), #2474 and #2821. Extends ADR 479.

The measured height of a frame that can continue ends at an author's
column break. The balancing pass across several columns used to take
the rest of the story. It could also leave the first page empty when
an upright illustration occupied the place of the continuation mark.

Find the ordinary legal end first, so an earlier cut can keep a heading
with the paragraph that follows. If that fragment crosses an explicit
break, balance just the prefix. Limit the search to the measured window.
Ignore controls before the first block and after the last. A terminal
frame keeps its entire story. If even the first fragment cannot fit,
retain the existing forced placement and overset diagnostic. Splitting
an already oversized block and adding new marks increased overset in 19
stress cases during development.

In vertical text, upright objects in a box before a mandatory break can
share the available depth when no deeper receiver exists. Try reserving
the mark on the first page too. Leave the existing lower bound on
picture size in force.

A [two-paragraph example](https://github.com/drnachio/postext/issues/2821)
printed sixteen empty pages followed by both paragraphs on page 17 in
1.149.1. The earlier native build placed both on page 1. The new build
prints the first paragraph on page 1 and the second on page 2 in
horizontal and vertical text. The tests in `frame_titles.rs` also check
the continuation addresses, marks, illustrations and remaining words.
See [the corpus comparison](COMPOSITION.md#breaks-in-frames-with-several-columns).

## 545. Apply the same fitting rules to paragraphs in headings and cells

Status: accepted (2026-12-31), #2474. Extends ADR 472.

An English heading in a frame split at a space because its 271.65625 px
advance exceeded the measure by 0.00271 px. The plain greedy breaker
allows 0.005 px. The route through the rich breaker only applied that
allowance when the host supplied shaping. Use the same tolerance for
plain greedy lines with a document language. Keep the two usual measures
on the stack and deduct the allowance when calculating justification.
Keep the existing thresholds for styled and optimal lines.

The narrow table had a different cause. For a character break in styled
text the solver must count the advance of the head and the discretionary
hyphen separately. A kerned pair such as `T-` can fit where those two
advances do not. Share the existing measurement of the separate mark
with this path, including emergency cuts outside a slash-delimited word.
The change concerns the break decision. It does not disable kerning
when drawing the line.

## 546. Revisit the space reserved for a continuation folio

Status: accepted (2026-12-31), #2474. Extends ADR 479.

The last revision predicts the physical position of each composed sheet.
The final label pass can replace the lines of a continuation mark. It
cannot enlarge or reduce a frame which has already reserved their depth.
For instance “From page 10” needs another line in a 160 px frame after
eight pages are inserted. Undoing that edit used to leave a 120 px frame
in the editor where a fresh composition gave it 80 px.

Use the existing bounded pagination loop when an endpoint has moved and
a continuation reservation names a page. Either endpoint may carry the
only printed mark, including a generated continuation on the next sheet.
The positions recorded at the end of the pass then inform the next fit.
Check the existing pages in order without building a second index.
Ordinary edits that leave the positions alone and books with only literal
marks have no additional pass for this reason. Keep the final label pass
for restarts and non-decimal numerals.

## 547. Keep exercise answers with the LMS attempt

Status: accepted (2026-12-31), #2823, #2448 and #2805.

Two Moodle activities on the same origin can deliver the same content and
therefore the same book and exercise keys. The player in 1.149.1 read from
the offline store if the LMS had no answer for a key. On a first launch
the exercises could then give the learner a score before any interaction.

Use the current LMS attempt as the sole source of answers on a managed
launch. A failed initialization must not turn it into an offline launch.
Keep browser storage for standalone playback. When a large answer set
would exceed the SCORM field, save a browser copy under a fresh opaque
key and put that reference in this attempt's suspend data alongside the
counts. No learner identifier is needed. A different browser or an old
record with only counts can restore those counts, without reading the
standalone answers. Discard the extra copy when the full data fits again.

The player runs in an exported package and ships from a single maintained
source. Regenerate the asset embedded in the Rust writer. The book layout
and package writer remain in Rust.

## 548. Read the host story before the text of its anchored frames

Status: accepted (2026-12-31), #2826 and #2774.

InDesign 21.6.1.79 discarded the stories of four anchored boxes in the
Spanish teacher and student example. Both the original and the reopened
document reported 26 stories, no overset and 2,792 characters. Their
empty boxes had the right dimensions. Moving just the host reference
in the design map ahead of its children restored 577 characters. The
title and the teacher notes returned to the proof. Counting the input
XML stories or comparing the two vectors missed this loss.

List a threaded story before its anchored children. Its frames must
exist when InDesign reads the text assigned to them. Leave unrelated
stories in order. Use the four unit values of the InDesign list for
different frame insets. The application returned four zeros for the
old space-separated attribute, even for a 99.2126 pt top inset.

For a box and its host in the same column, keep the measured offsets
from the baseline when the lines are fixed. In reflow, keep the box
above its paragraph. A label with its own background on the box needs
its own anchored text frame, or the background on the spread obscures
the words. Leave the painted width unchanged. Carry a condition on an
anchor only when the whole box shares it, including its side rule.

Check both with a native fixture and a desktop proof. Keep the 1.x
controls intact. A byte change that restores missing text or the
specified position needs a separate record from an unexplained layout
difference.

## 549. Keep an initial on the baseline of its source line in IDML

Status: accepted (2026-12-31), #2825 and #2774.

The magazine uses an initial three lines deep in a pair of linked
frames. The first entry in its story is the capital. The next entry
starts higher up. InDesign cannot set a negative leading between those
entries. With the seven document faces present, starting the story at
the bottom of the initial pushed the body into a quotation and into
the next frame, where the explicit frame break left most of the second
column in overset.

For an initial and its body at the start of the same horizontal frame,
use the earlier baseline for the story with room for InDesign's minimum
0.1 pt leading. Lower the glyphs of the initial with a character shift.
Use the top of the frame to measure the offset if the top of the em
box extends above the frame. Keep the original reading
order, the links between frames and the editable text. Test the first
and last words of each column and review the proof after reopening.

## 550. Encode IDML condition references at each boundary

Status: accepted (2026-12-31), #2827 and #2774.

InDesign 21.6.1.79 opened the teacher edition, kept the two audience
names, then wrote back no condition assignments. The teacher notes
stayed visible after switching to the student. The same application
assigned a condition to a range on a test copy and exported it. The
condition's identifier quotes a colon as `%3a` and a percent sign as
`%25`. Its name is plain text. A space-separated list of references
quotes the percent signs of the identifiers again, and spaces as `%20`.
Use InDesign's spelling at these two boundaries and decode one level
in the reader. Retain the reader for the original unquoted colons.

In a hidden range, include the paragraph style, spacing, indents and
other overrides InDesign will reinstate on showing the text. Without
them the first anchor can move the entire paragraph to the top of
the page and the restored body can overflow. Test both directions
after a second export from the desktop application. Check the visible
and hidden words separately from the active edition's variables and
exercise shapes, which are composed before export.

## 551. Leave room for vertical punctuation in the IDML frame

Status: accepted (2026-12-31), #2829 and #2774.

InDesign subtracts the ending inset from the vertical measure. If the
extra room for a hanging stop also appears in that inset, a kept line
can be too long for the frame. An unbreakable line then hides the rest
of the story. Compute the inset from the intended measure before adding
room to unpainted, upright frames. Allow the same room in automatic
frames that InDesign will recompose. Leave fixed frames, alignment and
explicit padding under author control.

Keep the line breaks Postext chose in kept text. When reflowing Japanese,
declare the built-in hard or soft kinsoku table in the design map and
reference it on the paragraph. A paragraph property alone is ignored.
Choose from the resolved line break setting. Do not select a Japanese
table for other rules. Leave the host's character spacing (mojikumi)
editable and warn that recomposing can change the line breaks.

InDesign 21.6.1 and 22.0.1 set all 444 body characters of the long
Japanese test in 13 columns with either option. The text extracted from
each proof was identical to the input before and after the second open.
No column began with an isolated stop or ended with an opening bracket.

## 552. Give each word under a search grid its own source positions

Status: accepted (2026-12-31), #2834.

A word search prints a single plain paragraph beneath the grid. For each
entry whose visible spelling survives, carry the original item’s UTF-16
positions through the inline markup, including repeated entries. Use
the opening fence for generated separators and normalised spellings,
as in the shared word bank. The source range covers the exercise up
through the last entry. Anchor it to the same point in both coordinates,
including when a supplementary character precedes the exercise.

Shape a retained, fixed em space (U+2003) with the preceding word inside
one span. Atkinson Hyperlegible Next kerns these pairs. Measuring the
space separately widened the English and Spanish workbook lists by
0.50 and 0.75 CSS pixels respectively. Preserve span boundaries and
independent breakable spaces.

Both public workbooks now match the reference, including the source map.
Replaying all 630 chapters changes only those two verdicts. A separate
test covers a bold entry, two identical words and a normalised spelling
in reading and editing mode.

## 553. Keep the 1.x chapter results and check its exceptional lines independently

Status: accepted (2026-12-31), #2451, #2835 and #2836.

Compare published chapters with the rules of decision 433. Record the
original run even where the comparison missed a face. Supply identical
inputs and the pinned additional faces to both engines in a separate
directory for those five chapters. Check each chapter key and its input,
and recheck the supplementary font files before using the second result.

Keep shaping a Korean paragraph with its explicit language, whatever
edition requested it. In Noto Serif KR, the width of each quoted syllable
of the published example is 1.5 CSS px greater in Korean than in English
or Spanish. Keep the ellipsis together with the text that follows it in
a plain run. The kerning pair can either increase or decrease the advance.
The [independent measurements](REVIEW.md#repeat-the-check) reproduce both
old errors and both corrected advances with HarfBuzz.

Check the raw line strings and page assignments as well as the existing
tree verdict. Name the discarded empty running heads, two orders of
decorative text in a painting list, unpainted title space and corrected
Thai breaks. Pin the pair of literal sequences per affected page. Keep
the original 1.x trees and comparison thresholds unchanged. The review
of published chapters has its own scope. The tests for whole books,
edited documents, glyph positions and exported files remain separate.

## 554. Fit an automatic frame at the scale that will be printed

Status: accepted on 31 December 2026 for #2474. Supersedes the
automatic-height limitation in decision 479.

A frame whose writing runs across that of its page uses the height of
the template slot as the length of its lines. Reducing the type can
shorten that height. With a 37 px slot and “First words.” the original
trial kept 1,528.82 px of a page for a story that fits in 129.02 px.
The surplus also moved every frame anchored below it.

For each scale, search again for the shortest sufficient line length.
Resolve anchors for that candidate and restore the preceding trial's
height before trying another one. Keep the chosen lines, placement,
title, incoming mark, height and scale together. A title which fit on
one line can wrap in a shorter trial. Its box reaches across all the
columns. The declared minimum and actual box turn about their own
centers in the exchange tree.

An empty sender gives up its depth on the page and retains the other
axis. When a receiver cannot pass any text onward and no scale fits,
keep the smallest trial on that sheet and report the remaining
overflow. On the three-paragraph control the excess is 37 px at 0.6
instead of 85 px at full size. The text remains available.

The [focused comparison](COMPOSITION.md#automatic-height-when-fitting-text)
requires the same 322 trees as 1.x. Its edit controls use a fresh
composition as an independent check. The earlier broad comparisons
and their differences remain available.

## 555. Give each frame of an added sheet a distinct address

A chapter indexes a frame by its id and follows links in either direction.
In #2753 the sender `b` named the next `a` after itself. Its neighbour `b`
also used `cp0:b~1`. The index could skip one of the two and the first
frame linked to itself. Two different receiving templates can also have
a frame of the same name on separate sheets of one continuation.

Assign addresses after choosing the receiving design and before fitting
the story. Retain the sending slot when it is unambiguous. Where it
would take another frame's name, use the receiving frame's own name.
Distinguish further uses of one address in the same generation in sheet
order. Use that single assignment for the sender, the receiver and each
link in the chain, including empty frames. Both physical views of one
frame across a fold still share its address.

Treat ids as opaque within a chapter. The name of a slot, its manuscript
range, its continuation number and its geometry remain separate fields.
Keep the 1.x cases with duplicate ids as evidence of the difference.

## 556. Check the line and pictures that a frame paints

The width saved for line interchange precedes alignment and justification.
It can end before the last painted word. Use the same advance bounds as
the placed line for coverage, then map them through the frame transform.
Do not justify again in the checker. A seal beginning at 57 mm on the
60 mm justified measure in #2755 covers 10.2 mm². A seal starting at
60 mm clears that line.

A fit trial may scale a free picture in one frame of a linked story.
The same factor may be available to the other frames while they contain
only text. Report the factor and the log entry only where a resizable
picture occurs in the retained pieces. A table or a picture nested in
a callout does not qualify for that trial. Keep the overflow finding
and the actual steps tried even when no picture can be reduced.

## 557. Set a full-width equation to the width of its display

The 80 em reference in decision 438 put two of three rows of a
`multline` outside the first column (#2781). In a display, pass the
available measure through transparent math groups to a table with
a percentage width. Resolve the percentage in the local em and count
the tag once. A nested array cell has no claim on the outer column.
Keep 80 em for measuring a formula on its own without a width.

Keep a filled measure in pixels. Converting that edge to thousandths
of an ex and back can turn an exact fit into a spurious overflow.
If the words, operators and tag need more space, keep their intrinsic
width and the `math-overflow` diagnostic. The same layout feeds page
paint, the native document tree and the web session.

Preserve the 1.x drawing in `math_reference/formulas.ndjson`. Its
unconstrained geometry is still checked. For the one affected input,
also check the constrained width, path count and vertical coordinates
against the original. The historical TypeScript implementation in the
checkout remains available to reproduce the bug.

## 558. Inherit lettering only on sheets that have its panel

The case and both endpapers can inherit one design. Resolving a missing
front, back or spine to the fallback rectangle placed the case's words
on top of one another on both endpapers (#2840).

Validate box names first. In a shared design, walk from the known
panels absent from this sheet to the boxes anchored on them, including
indirect and forward references. Exclude these boxes and their default
Markdown frames from this sheet. Preserve the offsets of the other
frames. Report a frame that explicitly requests a missing slot on this
sheet. Keep the existing rules for manual boxes, mistyped anchors,
cycles and designs supplied explicitly for an individual sheet.

Apply this selection before composition in both `Document::cover_for`
and the public synchronous `buildCover` helper. The 1.x inputs in
`covers/covers.json` stay unchanged. For the two affected sheets the
test also requests an explicit design and checks its complete historical
drawing and notices.

## 559. Keep the actual lines clear of the cuts through a leaf

The contour comparison in decision 455 fixed mirroring and writing
direction. A title rebroken in a narrower column, an indented first
line and the label of a floated picture could still occupy a hole
(#2794). On a leaf punched from both sides there can be no space
between the two contours, including below an initially clear line.

Use the actual position after paragraph spacing, the indentation,
the column width and the first obstructed row with words. Move the
unplaced text down past the obstruction, subject to the existing
limit on retries. Test a heading at its new measure. A divided box
needs space for a legal group of rows. A search for a clear column
can look ahead four pages when the item itself meets the cut.
Keeping a heading with its next paragraph, touching only a box’s
bottom padding, or reserving a full page for a design anchored to
the trim does not justify skipping a leaf.

A picture may cross an opening. For its caption and note, merge the
blocked intervals on the axes of the line, including the clearance
of the reflected cuts. Prefer the closest clear position within the
original measure. If a complete line has no such position, try a
different slot for a float or the next clear band for an inline
picture. Use the same column transform when testing and placing it.
If the search fails, keep the content and its preflight finding.
An explicit opt-out from wrapping still allows the overlap.

The [reproduction](random/README.md#holes-on-both-faces-of-a-leaf)
includes three directions and unwrapped controls. Keep the 1.x
chapter file intact. In six cases also check the reviewed caption
positions or the new text lines against the source, with the old
comparison still active for the unaffected content.

## 560. Keep wrapped index entries and anchors in source order

Decision 432 described index entries and anchors crossing a soft line
ending. The one-line projection still left their syntax in the text
when the closing delimiter was on a later line (#2778).

Keep that projection for complete marks, including invisible ones
before a new block. On a joined paragraph use the same grammar to
find marks spanning its line starts. Consume them only when the inline
reader reaches their opening, so escaped text and code stay literal.
A hard break and a new paragraph terminate the search. Reuse the
joined paragraph’s map to restore the initial UTF-16 ranges, including
CRLF and earlier supplementary characters. Merge projected and wrapped
marks in source order.

The focused parser tests also check the existing treatment of a code
span over a soft break and the `gfmInlineImage` diagnostic with the
source range and address of an unsupported picture in a sentence.

## 561. Measure overflow in the final slot of a floated box

An unsplittable callout retains its authored minimum line counts. An
inline placement already records the excess when it cannot cut the
box. The float path can defer that box to another column or page and
bypasses the inline cutter (#2758).

At publication, prefer the existing measurement. If the last piece
is a float, compare its actual head and foot with the receiving
frame along the block axis. A bottom float can project above the
head even when its foot stays inside. Use the same fit tolerance and
the existing `calloutOverflow` diagnostic with the source, page,
column and excess. This preserves the placement and makes an
impossible keep visible to strict checks.

The [callout tests](../crates/engine/tests/callouts/resources.rs)
set a 57-point box in a 53-point column. The top and automatic slots
project four points below it. The bottom slot leaves five points at
the foot and projects nine points above. A shortening edit clears the
warning, and undo restores its location and measurement.

## 562. Release a side figure at its reference in a divided box

For a figure first named inside a callout, retain the referring block
and the source offset of the name until pagination has chosen the rows.
The box can cross several pages, including in the middle of one
paragraph (#2751). Queuing every figure at the start of the box and
waiting until the next column opens could place a figure either early
or late.

Use the same passage ranges as note calls, including the selected
stream in a multi-column box. Try the side column after the referring
rows have landed, before turning the page. A figure without room keeps
its normal place in the queue. If there are no corresponding rows, the
figure remains available after the box.

[The side-column checks](../crates/engine/tests/section_floats.rs)
cover references on each page with and without a later declaration,
an edit moving a reference inside one paragraph and undo. A separate
control checks the earlier footnote against a bottom reservation on
one and two columns, for both full boxes and title badges.

## 563. Match a full code delimiter and complete nested emphasis

This revises the complete nested pair in decision 458 (#2743).
For `***x** y*` the 1.x result is a bold `*x` followed by ` y*`.
In 2.0 the first two closing asterisks finish the inner bold run
and the last closes the surrounding italics. The reverse edge in
`*Homo **sapiens***` closes the inner level first. Preserve the existing
treatment of incomplete runs, literal asterisks and escaped signs.
See [CommonMark example 413](https://spec.commonmark.org/0.31.2/#example-413).

For [inline code](https://spec.commonmark.org/0.31.2/#code-spans),
consume a complete backtick run and look for another of the same
length. A longer run belongs to the code. For multi-tick delimiters
or embedded ticks, remove one padding space at both ends when the
content includes a non-space character. Ordinary single-tick spans
retain their spaces and source mapping, including after a line break.
An unmatched triple still prints one tick. With `codeStyle.blocks`
explicitly off, a triple leaves its enclosed lines open to Markdown
as in 1.22. Single and double runs inside them still delimit code.
Advance source positions by the width of the actual delimiters and
padding. Bound the search on unpaired delimiters. Use the same
matcher to protect code during inline and annotation processing.

The [tests](../crates/engine/tests/markup.rs) cover the paragraphs and
short-text reader separately, including supplementary characters
before and within the spans. Comparing the two Rust parser projections
on the same 2,445 editions (3,479 chapters, 141,153 blocks) found no
difference outside elapsed time. The 1.x corpus and parser recordings
are unchanged.

The [reduced chapter suite](../crates/engine/tests/chapter_rules.rs)
also preserves its original inputs and results. Three glossary cases
now print the one embedded tick in the code and drop two extra ticks.
The index case prints both literal directives. Neither is an index
marker, so the generated R heading and the entry for r disappear. The
new checks require those four changes and compare the other fields
against the original projections, including the native fence notice.

## 564. Keep repetition marks and readings attached to their own text

The dictionary recognises a repetition mark after a Thai or Lao
word. Preserve the same boundary across an ordinary space (#2747).
Consult the existing word-segmentation predicate in the public break
query and the paragraph builder. Keep the written space in line text
and the source map. An explicit line break still takes precedence.
With Noto Serif Thai and Noto Serif Lao, page widths from 52 through
101 mm exposed three and fourteen detached marks respectively before
this change. None of the 100 runs now starts a line with that mark.

Use the measured advance of the base for `ruby.baseWidth`. Twice the
leading inset can include space shared with a neighbouring reading
and is not a measure of the base. This does not change glyph placement.
In a verse, allocate reading numbers across authored lines within the
block. Cells of one reading keep their shared number, including when
the row wraps, while two independent readings no longer form a group.

The [paragraph](../crates/engine/tests/paragraph.rs), [language](../crates/engine/tests/languages.rs)
and [line](../crates/engine/tests/tree_lines.rs) checks cover the break,
grouping and width contracts. All 53 PDF controls were byte-identical
to the preceding Rust build, including the three ellipsis positions,
a clipped control, small capitals, pinyin, kanbun and verse.

## 565. Report incomplete designs at the authored setting

A named design element with no placement or anchor, an anchor written
as a string and a text element with no content take the normal native
defaults (#2754). Report the path and the value actually used. Exclude
connectors with independent endpoints and remove instructions. Check
the unit of a placed size with the same length reader that resolves
measurements. A string such as `%` resolves to zero, which can make a
box take the width of its container. Report that fallback and the
permitted units. Accept `hideOnFirstPage` only in designs where the
first page can affect visibility (#2759).

A callout around a comic panel resolves its corner radii and border
width against the body font size in pixels. The
[panel checks](../crates/engine/tests/comic_art.rs) cover uniform and
individual corners at 72 and 144 dpi. The
[setting checks](../crates/engine/tests/furniture_notices.rs) exercise
a header, a footer and a page template.

Keep the structured finding as the contract. The SDK and executable
describe it in Rust. The synchronous `formatWarning` helper can also
receive a saved finding without a session. It formats the same fields
without deciding what was ignored or how the book was composed.
Compare both against the [ten messages](findings/native-wording.json)
that used to print their own kind. The [original inputs and messages](findings/wording.json)
are unchanged. Check production and PDF reason codes separately from
spelling suggestions. A strict check of four invalid settings must
name all four paths. A PDF with two missing pictures identifies each
file, resource and page, and a converted table reports its placed page.

## 566. Keep the written coordinates of heading fields and figure labels

An editor needs the original spelling even after references have been
resolved (#2760). Preserve the source of every heading attribute. A value
excludes its quotes and the shorthand `#`. A flag spans its name. Duplicate
keys keep the last value and its matching range. The visual title still
ends before the braces. The parser already records the UTF-16 offsets,
including for values without quotes. Set the block flag for all of them.
The package also reads the coordinates from older native addons whose
flag only reports quoted values. The binary record layout is unchanged.

Read a heading's opening line once per lookup, stopping at its line feed
even when an edit placed the next line in another source chunk. This
avoids materialising the rest of the chapter for each heading. The band,
slot binding, exchange tree and diagnostics use the same attribute reader.
A duplicate anchor now extends through the written id even for `{#id}`.

The words of a caption can be shared by several uses of a resource. A
label belongs to its own declaration. Check each label there, including
after an earlier reference, and return the exact range of a missing
reference and the page that bears the picture. The editable source map
and the resolved lines of a label have different purposes. Check the
words on the lines for output and use the map for navigation.

[Label tests](../crates/engine/tests/figure_labels.rs) cover single and
multi-line labels, both line endings, a non-BMP character, and a letter
inserted before either of two distant pictures in a 120-paragraph
chapter. One paragraph is measured. Both edited trees and both undos
agree with fresh composition. The [package tests](../../packages/postext/scripts/packaged-heading-sources.test.ts)
cover quoted, bare, shorthand, repeated and flag attributes.

Of the [158 short chapters](findings/samples.json) five have a longer
range for one finding. Four duplicate-anchor reports now include the
second ID, one unknown-style report the style name. The 1.x ranges
stopped at the end of the visible heading. The [comparison](../crates/engine/tests/samples_of_findings.rs)
checks each old end, new end and source line. All other fields and
the recordings themselves stay unchanged.

For #2748 the existing physical placement is correct. Keep that treatment
under test. In the Arabic children's textbook example the x coordinate of
the label for Molinar is 1275.591 px on one half of the spread and 35.433
on the other at 150 dpi. Its left edge clears half the 12 mm binding band.
Only that label moves, compared with allowing all labels to cross the
fold. In the asymmetric 100 mm test spread only the first of three labels
moves. The horizontal 1914—1915 label in Noto Serif SC is 292.308 px wide
with a baseline 53.667 px from its top on both page orientations.

## 567. Measure exercise controls on the sheet (#2756)

A field and a writing area each keep their own origin and transform.
The HTML writer already accounts for that origin. The enclosing
`.pt-ex-box` has no transform. Take the union of the transformed
regions on the particular page, or the transformed frame of an explicit
answer bar. In the layout and diagnostics, convert the frame angle from
degrees to radians before building the matrix. Apply the fit scale once.

Use the same footprints to detect overlaps. Reject disjoint bounding
boxes first. Two straight controls need only the rectangle intersection.
For oblique ones clip the quadrilaterals, since the corners of the
bounding box are empty. Keep the existing size thresholds. In the
[quarter-turn test](../crates/engine/tests/course.rs) the third field
occupies x 85–95 mm and y 85–125 mm. The previous assertion of no
overlap missed two intersections, 10 × 5 and 10 × 15 mm. Check those
areas explicitly, as well as an empty corner and two nested diamonds.

Export the 120 mm page of #2756 at 300 dpi with 0°, 20°, 90° and −32°
turns, normal size and a 0.7 fit, fields and open responses, with and
without an explicit bar on the same frame. All four painted corners
already matched the frame in all 32 cases. The group differed in 28,
by up to 497.75 px. All 32 now match at the precision of the HTML.
The test for a 20° turn with a 0.7 fit checks both the field and the
enclosing rectangle.

## 568. Keep authored breaks on the block a reader encounters (#2752)

Only the first primary fragment owns an authored boundary. Let the VDT
make that choice for every kind of item, including pictures set at the
head of a column. A picture that merely shares its citation's address
does not acquire the paragraph's boundary.

Apply the classes once to the enclosing element. This puts a title and
the first line of a listing on the same side of the break, and keeps a
figure, its caption and its note together. A space between list items
belongs to the item that follows. A block quote and a wide table own
the space outside their content. HTML, reflowable EPUB and the reading
writer in a course share this path. Physical page marks remain landmarks,
with no forced CSS from implicit pagination.

The [reader tests](../crates/engine/tests/reader.rs) check both classes,
both picture placements, two kinds of list, a quotation, a formula,
a listing and a table. The old test for automatic pagination also
requested an explicit space before a list. Expect exactly that space
on its first item and still exclude every forced page break.

## 569. Include partial paragraphs in a published frame (#2752)

The source interval of a named frame must cover every paragraph with
lines in that frame. A group written as `:::columns` already follows
this rule. The same group specified on a template used a 1.x convention
in the projected tree, advancing only after the whole child. That could
give a nonempty frame an empty interval or no interval at all.

Use the native frame span for both the named frame and its outer box.
A slot with neither fragments nor source limits still contributes no
interval. Keep `exchange_frame_source` available for callers that ask
explicitly for the historic 1.x interval. The identity of each line,
including its own exact range, does not change.

The [linked frame test](../crates/engine/tests/linked_frames.rs)
divides the first and then the second paragraph of a column group after
a supplementary character. The [subcolumn test](../crates/engine/tests/fixed_columns.rs)
checks one paragraph on three sheets. The [1.x comparison](../crates/engine/tests/document_tree.rs)
checks all six recorded end offsets explicitly. The first frame in
`columns-jump` now reaches 1670 instead of 46. Two magazine frames
imported from IDML reach 6021 and 8379 instead of 5685 and 8043.
All three ends fall at a paragraph boundary in the original source.

## 570. Return unused space when a column changes (#2750)

The four reproductions of #2750 are now [small books with forced
lines](../crates/engine/tests/even_columns.rs). The live code diverged
from the earlier observation about formulas. Two of the four cases
needed corrections.

* A displayed formula keeps its natural margin, even after a list.
  Offering a line to that margin used up the allowance for the gap
  after the formula. Exclude the offer. In the submitted example the
  first column uses 400 px instead of 384, as does the second. They
  both leave 15.75 px, less than one line.
* A box can earn extra room above it when it ends a column. After
  levelling the last page, check the following text in the same band
  and column. Release any award that no longer applies and place the
  affected text under the chosen cuts before filling those columns.
  Floating items do not count as following text. The last box in the
  example leaves its own 8 px above it instead of 13.87. Both columns
  still use 208 px. The 1.x setting sample L with page-wide code has
  the same fault. Its exercise is followed by the contents. Check the
  five recorded positions that move up by one third of the 16 px grid.
* The two boxes on the last page already stand in separate columns.
  The picture pulled to its citation already uses the whole line,
  reaching 235.1 px and leaving 12.9 px. Preserve both outcomes.

The two corrected examples were also compared with the relevant option
disabled. The comparison with 1.x keeps the recordings unchanged.

Record the amount intended specifically for the foot of a box. The gap
after a list or display can share its key. A column head which already
suppressed the margin needs no further change. With the earlier, wider
release, the code sample in “the cut of a closing band after balanced
text” broke over two columns even though it fits whole. The 3,306
reduced chapters now pin the four intended differences. One paragraph
moves down a 20 px line after a formula. Three boxes and only their
own lines move up by 8.5, 5.8667 and 8.5 px. All original recordings
remain in place.

## 571. Reserve the separator of each column of endnotes (#2742)

The two dimensions of the gap are already resolved separately. With a
single column both 1.41 mm and 4 pt above the line give the requested
60 pt under it. A last-page cut can instead put the note at the head
of the next column. Dropping the whole top margin there put the line
at y = −15.86 px on a 300 dpi page in **both** units.

Give the column packer a minimum head space for visible rules. The
first note after text keeps its ordinary collapsed margin. Each fresh
column of notes, including a continuation, keeps at least the thickness
and the distance below the rule. Use the same dimensions to paint the
rule. When a new run begins halfway through the note, carry over just
that reservation. The example now draws the line at 250.79 or 250.80
px in a column that starts at 236.22 px. No balancing option changes.

When aligned to the foot, the notes already have the unused part
of the column above them. Check the rule against the **full** free
depth before the column cut. Charging it as a top margin as well
would move the cut up one line in 23 of the 3,306 reduced chapters.
The rule stays inside the column and those chapters, all small books
and the stored tree fields keep their former positions. The additional
sweep exercised 1,344 layouts (one or two columns, one to sixteen
notes, four page depths, both alignments and all three writing modes).
None of the 1,737 groups lost words, crossed a column edge or shortened
the 27 pt gap below its rule.

[The endnote tests](../crates/engine/tests/notes.rs) cover the two
units in one and two columns, plus 1,081 words including the number
over multiple pages in horizontal text, vertical-rl and vertical-lr,
both after the text and aligned to the foot. The
[heading cases](../crates/engine/tests/heading_bands.rs) pin the same
report's five-space separator. The collapsed number occupies two UTF-16
units, the first letter remains selectable at offset 2, the line
ends at 21 and the designed title contains just its authored words.

## 572. Keep the leader and the folio on the same writing axis (#2742, #2749)

A vertical page already lays out the row along the direction of its
text. Let the part design use the regular contents leader, including
an empty title when a separate label supplies it. That empty field
needs the same half-line baseline as a visible vertical title. At
37 px the dots otherwise move by 13.32 px across the line. Measure
clipping and ellipses with the same width as alignment, excluding
tracking after the last letter. A one-pixel shortfall must still
produce a notice for both positive and negative tracking.

The 1914-style contents of *Kokoro* used a fixed run of thirty
ellipses and a 13.406 mm cell for a number up to 14.8 mm long.
The [preset generator](../../scripts/presets/showcase/kokoro/build.py)
now allows the full seven cells of 下　先生と遺書, their six gaps and
one more cell, then fits `{leader}{pageNumber}` into the remaining
96.84 mm. The three numbers end at the foot of the column. The dots
take no place in the source or the extracted text. The 1.x layout
recording is unchanged.

At 72 dpi the rendered pages agreed on 343 of 344 sheets. The sole
difference was page 9, also checked at 144 dpi. Poppler's default,
raw and layout modes returned the six titles and numbers without
the leader dots. The design report loses two real cuts on that page
and four false ones on the cover and title page. The
[contents tests](../crates/engine/tests/contents.rs) also fit folios
wider than the authored one-em allowance on horizontal and both
vertical pages.

In a vertical title containing both upright and turned words, Poppler
could group the upright words together and place *Postext* after them.
Keep the title in one reading, within the link and **before** the
decorative leader. Only uninterrupted runs without a replacement of
their own qualify. A nested `ActualText` can silence the entire line.
The [PDF test](../crates/engine/tests/pdf_bidi.rs) checks the marked
sequences in all three writing modes. For an application-supplied VDT,
the separate [page renderer](../../packages/postext-pdf/src/pdf-backend/blocks/blockRender/segments.ts)
also leaves leaders out of its line reading and suppresses the nested
replacement. The two paths keep the dots visible.

In the Chinese test Poppler now prints 第二章 Postext 与排版 as a
continuous title in the horizontal and vertical pages. In the vertical
case its geometric ordering still places the separate heading number
after the title. Raw extraction and MuPDF put the number first. Comparing
all six pages at 144 dpi found no change to the pixels. The *Kokoro*
PDF retained exactly the bytes from the leader correction above.

## 573. Keep solid black on the black plate (#2762)

Decision 417 recorded a grey PNG turning into a four-colour separation
even with no gain correction. Supersede that exception. A one-channel
source stays in DeviceGray, including a PNG with a separate alpha plane.
Three-channel sources still use their input and output profiles, even
when every pixel happens to be neutral. A grey JPEG without a requested
conversion keeps its original compressed stream.

At a requested gain *g* the printed area at half ink is 0.5 + *g*.
The old curve `area = k + 4g k(1 − k)` turned back on itself for gains
above 25%. Choosing the first root for solid black at 30%, 40% and 50%
then put only 83%, 62% and 50% on the plate. Keep the existing inverse
through 25% and for the light half at any gain. For darker tones with
0.25 < *g* < 0.5, continue with
`k = 1 − 0.5 ((1 − area)/(0.5 − g))^(1 − 2g)`.
The value and slope agree at the join and the curve reaches solid ink.
At exactly 50%, the midtone itself has reached solid. Reserve full ink
for the black point there too. No profile or paper endpoint changes.

The [Rust function](../crates/colorlut/src/lib.rs) supplies the native
PDF writer, WASM and the Node binding. The renderer of application-supplied
pages asks it for a 256-entry ramp. It owns no separate inverse curve.
Across three black points, 501 gain values and 1,025 luminance samples,
all 1,540,575 DeviceGray bytes agreed between the Node addon and the
browser WASM build, including the endpoints.

Run `python3 rust/migration/pdf-gray.py /path/to/postext` with Pillow,
PyMuPDF, Ghostscript and veraPDF. The 39 pictures cover grey PNG with
and without alpha, grey JPEG, a press TIFF with a separate red thumbnail,
and RGB PNG controls. The 16 changes were confined to grey PNG with
default or disabled compensation and to high gains. Ghostscript's 27
sets of opaque grey separations have full K at black, no ink at paper
and no C, M or Y at any of the three samples. Ordinary PDF and PDF/A-4f
carry the requested title in one- and two-chapter books and respect
front matter. All three empty-attachment archives pass veraPDF.

## 574. Paint a variable font at the optical size used in composition (#2763)

Status: accepted (2027-01-01). Extends decisions 414 and 422.

A CSS pixel has a different size from a page pixel at 300 dpi. Giving
Canvas the layout size of a 40 pt word (166.67 px) selects a different
instance of Roboto Flex from the one measured at 53.3 CSS px. A change
of zoom must not select another instance.

- The exchange tree may carry `opticalFonts`, the sorted family names
  with a free optical axis, when page and CSS resolution differ. This is
  sufficient to paint in another thread without inspecting font bytes
  or serializing axes on every glyph. A fixed `opsz` stays fixed.
- The Canvas adapter uses the CSS size at the precision of the Rust
  instance key. Its local transform preserves the page position, stroke
  and letter spacing. The scratch raster for dotted letters releases
  the page settings after every use. The HTML adapter declares that
  instance after the CSS font shorthand. Loading a bundle in a worker
  also registers its faces with the worker's font set.
- Static SVG figures normally use outlines in HTML and EPUB. Both
  `diagramStyle.inlineFonts: false` and a figure opt-out keep the text,
  including the flat declaration of an unpacked preset. A shared file
  is written only once. If any figure opts out, all uses of that file
  keep the text. PDF and page images still paint the resolved artwork.

**Verification.** At 300 dpi the ink of `Hamburgefonts` at 40 pt in
the browser grew from 905 to 983 page pixels, matching the explicit
optical control. The text advance in HTML is 999.64 px against 999.51
in layout. Window and worker agree in Canvas at 72, 96, 144 and 300
dpi, including the switch back to 96. The native PDF and image give
982 and 981 px of ink respectively at 300 dpi. The 3,765 retained
Sandbox builds have the same review digest after adding the optional
field. The 1.x recordings have not been edited.

## 575. Report a variable axis that a named InDesign style loses (#2761)

Status: accepted (2027-01-01). Extends decision 414.

IDML requests the family in the font file and the nearest named
instance. The layout can also request a continuous width, a grade or
a weight between those instances. Naming the closest style alone
left the editor unaware of the difference.

Retain the coordinates found in the same lookup as the style name.
Emit `idml.font.instance` once per resolved request if a requested
axis differs by more than one 16.16 unit. The details identify the
family, style, tags, requested values and coordinates of the named
instance. A missing named coordinate is unknown. A document using
ordinary and bold Roboto Flex alone produces no such warning.
The export remains editable and its font and package bytes do not
depend on the diagnostic.

Tests cover an exact bold style and a narrower width, hidden bullets
and inline and display formulas in both threaded and separate frames,
and a continued book that starts on the verso of the 58–59 spread.

## 576. Distinguish written separators from continuation marks in titles and HTML (#2745)

A compound wider than a design row first takes a break at a written
hyphen or an enabled slash between letters. Keep the separator on the
first line. Only then try automatic hyphenation or a cut between
graphemes. If the letters alone fill the row, leave a grapheme with the
separator when possible. Keep the existing rules for tied spaces, joined
scripts and words that fit intact. This applies to plain and marked text,
including designs with automatic hyphenation disabled.

Two former 1.x expectations in `title_text.rs` deliberately change.
`well-known-hyphenated-word` can use both written hyphens without
reporting an emergency split. In the address ending in
`example.org/very/long/path`, the path separators take priority over a
dictionary break after `am`. The two slashes in the scheme stay together.

In the HTML adapter a Portuguese continuation hyphen is painted with
the word but excluded from selection and assistive text. Only the line
flag identifies that mark. A literal hyphen at the start of a line
remains selectable. The written hyphen at the preceding line end stays
in the text, as in native HTML, fixed EPUB and PDF.

Four of the 3,306 reduced chapters change. Their 120 px titles now
read `twenty-` / `one-year` in the same two lines. Keep their 1.x
captures and check both widths, both text slices, the two alignments
and all other coordinates. The matching exercise uses the same cutter.
Its narrow-column control now keeps the printed separator after the
last letter even when the entire first component cannot fit.

## 577. Preserve spacing in quotations and cap only the ends of a highlight (#2744)

A quotation inherits the word and letter spacing of its enclosing
paragraph style, including a callout body. Keep its explicit indentation,
italic and colour settings. Resetting the spacing to zero cost two
7 px spaces in the short test quotation.

The logical start and end of a highlight determine padding and corner
radii even when the line contains just one word of the phrase. Use the
run direction to choose the physical edge. With `decorationBreak: clone`
each piece still has two caps. Exercise three single-word lines in both
directions, comparing the extent and the curves in the painted path.
Console prompts without a token colour use the ink of the listing for
both bold and italic. The listing test guards the existing native rule.

## 578. Keep the boundaries of editable Word passages (#2738, #2739, #2740, #2741)

A stanza owns its lines. Only deletion of the whole poem owns the two
fences. Trim the leading or trailing blank when the next surviving
stanza meets a fence. Keep the ordinary rules for prose and for a box
whose title survives.

A missing source bookmark alone cannot establish that the text was
deleted. When one stanza is the whole chapter, accept removal of its
first paragraph if the chapter mark remains and every other paragraph
is still the expected verse line, in order and in verse style. Likewise
a sole callout can lose its paragraphs and keep both its chapter mark
and an identified control with one completely empty table cell. Require
the same box kind throughout, one opening and closing pair and no
unmapped paragraphs. Preserve the source and report `bookmarks-lost`
on ambiguous input. A second import must not delete anything else.

A part title has the same written break in both editable designs as on
the page. Record a break as one atom covering its written separator,
including adjacent spaces. An edit on either side keeps the source
spelling. A speaker, generated colon and speech already share a Word
paragraph. Accept this grouping on return, including when both the
name and speech have changed.

In an Arabic chapter the physical left and right box insets and the
start and end settings are checked against the printed sides. A table
of cells, columns or panels uses Word's visual direction while keeping
its logical order. The left-to-right control stays unchanged.

## 579. Read exercise gaps in the cells that own them (#2735)

Parse a pipe table inside an exercise with the same inline grammar as a
paragraph. Only actual gap spans in displayed cells enter the exercise.
Keep their original UTF-16 ranges, including across escaped pipes, CRLF
and supplementary characters. A code span, escaped brackets, the rule
under the header and cells beyond the declared width add no slots.

Assign keys in reading order, across the table and subsequent paragraphs.
Use those slots for the word bank, the printed sheet, the answer key and
the input controls in the reader. Word writes real cells and maps edits
of the surrounding text back to the cell source. A blank is generated
content. It cannot authorize rewriting its answer.

Keep the author's markup for source editing. A table exported as resource
metadata can be read independently of its rendered cells, so use the
edition's visible labels there too. JATS and BITS use the same labels
in prose. This supersedes the earlier rule to always publish the first
accepted spelling. Explicit teacher editions still print that spelling.
An omitted key takes precedence over a teacher setting in digital output. The authoring tree's exercise index and the optional
Word review map still contain source material. Do not treat either as
a pupil-facing answer-free interchange format.

## 580. Keep the dictionary points of a matching word across rows (#2737)

After printing the first syllable, looking up only the remaining letters
can change the dictionary's answer. Retain the points of the original
word while cutting it into rows. In English, both occurrences of
`dictionaries` at the reported width now break after `dic` and `tio`.
Keep the alternate set without overrides lazy and bound the working
window for long unspaced inputs.

A written join or a break at a tied space starts a new lookup. When a
row is too narrow even for a syllable, a cut between letters can leave
one letter of that syllable on the next row. Avoid adding a hyphen to
a lone letter later in the same word, even if an intervening syllable
fit. Honour written soft hyphens and explicit one-letter minima. Preserve
ordinary one-letter syllables in words without emergency breaks, the positions of written separators,
source offsets and the distinction between syllable and emergency cuts.

## 581. Use one reader for the editor and a saved Word review (#2741)

An editor can keep working after starting recovery. Match the returned
file by its chapter identities, independently of the paths chosen to
open the book. `WordDocument::apply_named` looks up those identities in
the order supplied at the time of application. Reject duplicate or
incomplete lists. Keep the existing source and report a conflict if
the same passage changed in the meantime.

When an editor discards the embedded map, reconstruct the written
paragraphs from the manuscript. Feed their XML, styles and notes to
the same reader as an opened file without packaging the media and
compressing a second DOCX. Compare the original settings against the
author's input and the resolved project settings, as the two writers
can record either. Keep the existing identity and text checks. A surviving
map takes precedence only when the export id in the document properties
agrees with it or the property has gone.
Ignore an unrelated map before repairing bookmarks. A new reconstruction
can use the remaining trace, but a saved reconstruction with a different
export id is refused. The two editor queries inspect this same evidence.
They can skip the main story when a map or trace survives and never
inflate image or font parts.

`rebuild_review` returns the private source map, style runs, placements
and recovery notices. Serialize runs by exclusive UTF-16 end in stable
fragment order. `restore_review` validates the bounds before attaching
the map. Applications must keep these bytes as private as the manuscript.
The one-step Rust API remains `recover` followed by `apply`.

A word processor can clear a note without deleting its call. Preserve
the empty definition when the numbered story is explicitly empty and
the mark survives. Keep the established deletion rule when both go.
Use Word's proofing markers to distinguish generated placeholders from
spaces typed beside them. Retain the source delimiters around a matched
replacement and the boundaries of neighbouring links, lists and verse.

In a rendered citation, place a change only in an unambiguous prefix,
locator or suffix written by the author. Check the resulting keys with
the citation parser. Return the affected key and part with the edit.
A repeated locator, a generated title or punctuation transformed by the
style stays available for human review.

## 582. Use the same review in a native host and the installed editor (#2741, #2451)

The editor needs to ask whether a returned Word file carries a map
before it opens a book. Expose `wordReviewStatus` on an empty session.
It distinguishes an embedded map, a surviving trace and an unrelated
document. The two public predicates return false on a read error. The
import and recovery calls retain the public `DocxReadError`.

Run `wordRebuild` with the same manuscript and chapter identities as
`wordDocument`. The host converts the compact style runs, sets and
placement records to the existing editor types. A subsequent
`wordReview` can accept those records as a private session file. It
returns the edits, conflicts and comments along with replacements
for just the chapters and resource fields that changed. Leave the
open book untouched so the caller can decide when to apply them.

The browser entry of `postext/word` awaits the shared layout module on
import. This keeps detection and import synchronous even as the first
operation after loading the entry. Only the checkout can resolve the
reference review modules. Check the installed module graph and archive
and run the editor tests against the exported functions, including
the public error class. Foreign document conversion, embedding plans
and the facsimile writer for supplied pages retain their host APIs.

## 583. Identify a manuscript after Word removes every bookmark (#2842)

A surviving export property can tell the editor where a file came
from without identifying the open book. Both 1.149.1 and the first
session reader could offer a rebuilt map for an unrelated book when
the custom XML and every marked passage had disappeared. Neither
applied a change to that book in the reported case.

Keep reporting the lost map before opening a project. When no marked
passage remains, require the text digest from the export to match
the current manuscript before reconstructing a map. A chapter name
can recur across many projects. The text test also works after a
rename. Leave unplaceable edits unapplied. When marks survive, keep
the existing alignment and conflict checks for a manuscript that
has changed since export.

Exercise both books in separate sessions with the very same returned
bytes. Verify the source after each attempt and keep the original
document available after a refusal.

## 584. Store unequal insets of anchored frames in an object style (#2843)

InDesign reads the four insets of a text frame in a story, then writes
just the top value to the next IDML. The second open applies that value
to every side. The classroom heading moves left by 2.8347 pt and the
teacher notes by 8.1024 pt. Neither the text nor the overset counts
change. Frames on spreads keep the full list.

Give an anchored frame with unequal insets an object style that carries
the same text frame preferences. Keep the four local values for readers
that inspect the frame directly. Reuse a style for identical settings.
InDesign retains the full list on the style. Moving the difference into
paragraph indents instead can change the width of the type and the first
baseline. Compare proofs of the first and second opens, including the
painted boxes, under both audiences.

## 585. Put both classroom editions in one editable IDML (#2831)

A condition on the words of a question cannot hide a separate painted
answer. A custom text variable also has one value for the whole InDesign
document. Switching off a teacher note can therefore leave a correct
choice circled in the learner's copy.

For an explicit all-conditions master with a student and a teacher
version, compose the other audience with the same Rust engine settings,
fonts and dictionaries. Only do this during IDML projection. Compare
corresponding page items before pairing them. Keep common words
editable in one place. Give changed text, fills and outlines the
conditions of their respective audiences. Anchor the painted objects
to text so they take part in the switch. When the edition changes
the width of a painted title, switch the whole anchored frame.

Limit pairing to placements the writer can reconcile. Keep the
original edition and its warnings when the two layouts cannot share
the same geometry or the requested output mode cannot carry the
anchors. InDesign masters can contain hidden solutions. Only a
student export with active conditions alone is intended for learners.
Do not compose a teacher copy or add its answers to that file.

On InDesign 20.4.0.59 Beta a visible teacher condition extended across
the following shared heading and instruction. An empty condition list
prevented the loss on first open only. In paired classroom masters,
assign the first shared range after a visible audience paragraph to
both audiences. Either one keeps that range visible. Do not insert
text, duplicate the heading or leave an extra line after the notes.

Follow the same rule for visible IDML import (#2844). Only a range
whose conditions are all hidden should disappear. Keep an explicit
HiddenText wrapper hidden. Importing all content or keeping edition
controls is independent of the visible-only option.

## 586. Preserve French and Spanish literary braille in mixed words (#2845, #2846)

A comparison with Liblouis 3.40.0 found identical issues in Postext
1.149.1 and the 2.0 candidate. Use the published codes to decide what
to change. Compare both BRF and PEF. Keep the 1.x tables and results
as independent controls.

Follow [CBFU 2008](https://www.avh.asso.fr/sites/default/files/files_imported/cbfu_edition_internationale_1.pdf)
§§1.2, 1.3, 1.7, 2.1 and 2.5. Use dots 345 for æ. Apply the Antoine
modifier until a space or a return to the base value. Before a run
whose letters would read as digits, return to the base value. Use
the word or passage indicator for all capitals and individual markers
for mixed case. Keep raw cells outside those runs. A French date uses
the French slash.

Follow [Comisión Braille Española B 2](https://www.once.es/servicios-sociales/braille/comision-braille-espanola/documentos-tecnicos/documentos-tecnicos-relacionados-con-el-braille/documentos/b2-signografia-basica-de-las-lenguas-cooficiales-espanolas-v4-2026-01-22.pdf#page=19)
§§7.1 and 8.2. Mark each lower-case a–j inside a numeric expression
and keep the digits under one number sign. Retain the individual
capital markers for Spanish initials. Neither change alters math
transcription or takes the place of certified review.

## 587. Use one literary translator for books and text runs (#2448)

The installed Braille book writer already used the native session.
Its synchronous text helpers still ran the 1.x translator, so a change
to the writer alone would make the two public APIs disagree. Dispatch
standalone translations and line wrapping to the shared Rust module.
Resolve the module when importing the browser subpath, as for Word.
Avoid fetching a second binary. Keep the API synchronous, including
the order and multiplicity of callbacks and the caller's own table
values. Pure character encoders and formatting of pages already
edited by the caller can stay in the binding. Keep the comparison
writer available only from a checkout.

## 588. Measure a standalone paragraph with the book's type and objects (#2847, #2848)

The public paragraph functions accept resolved spans. A second parse
can eat the brackets of a double row note or interpret literal markup
in a chip. Supply the book composer with the resolved roles, the
caller's actual faces, the requested break policy and a mapping back
to the original spans. Keep source offsets through cell splitting,
inserted hyphens and zero-width opportunities. Pass drawing data
through unchanged. The binding can restore the spelling of a CSS face
when family, weight and style agree. A fallback keeps its own face.

The identity of a reference includes the target, anchor mode, page
(including zero) and breakability. Formula geometry is a cache key.
Drawing paths, colour and alternative text travel with the request.
Reattach its drawings in logical order on a hit, without changing an
earlier answer or copying a whole SVG into the lookup key.

A segment boundary inside the same styled text is not a caret stop.
A break trace addresses items of one composition. Retain the plain and
rich paths and test old traces as inputs. Do not prescribe a segment
count or treat a final item number as a persistent character offset.
Check the returned text, line boundaries, positions, attributes and
the ability to resume the old lines [separately](PARAGRAPHS.md).

## 589. Give each visible fragment its own advance (#2849–#2852)

An invisible soft hyphen next to punctuation contributes neither ink
nor tracking. Preserve the word's authored hyphenation policy (#700).
A protected number wider than a CJK line gets both overflow flags,
even if it is the first item. Preserve the amount and its source.

Measure the last part of a divided word afresh. Subtracting all prior
parts from the original width charges the last line for kerning across
every break. Respect the script requested for a neutral run and the
upright cell of one or two digits in vertical text. Justification can
hide an incorrect advance, so check individual pen positions too.
Find fitting URL joints without reshaping every suffix of a long link.

An Arabic joining group keeps its context through a change in weight.
Use the advance of each cluster's actual face. Check both the base
letter and the marks with HarfBuzz on the complete word. Keep the
[registry comparison](PARAGRAPHS.md) and its original inputs separate
from the controls that isolate each cause.

## 590. Use the book's formula engine for standalone queries (#2853)

A consumer can request a drawing, accessible markup or editable Office
Math without opening a chapter. Route these calls through the same Rust
parser, layout and Word writer that serve a document. The web module
already contains the TeX tables. Keep the query available before any
publication downloads and reuse the session for language queries. A
request owns its input, labels and output. It cannot change the active
book. Do not retain an expression tree or a document handle in the web
cache.

An empty input during editing is a row with no ink. If parsing fails,
show the source and return a diagnostic. MathML keeps the source in an
annotation and marks the failed expression with `merror`. The strict
parser and book publishing rules remain unchanged. Each SVG must retain
letters without a TeX outline in their original paint order.

Keep the synchronous calls, initialization callbacks, bounded caches,
and foreground colour handling in the binding. A caller that explicitly
sets a Word converter can supply a MathML tree before loading WASM. The
adapter for such trees stays available until reset. It contains no TeX
parser. A source build can still run the 1.x converter for comparison.
Exclude its code, tables and SVG reader from the installed graph, and
ship the licence notices for the data used by Rust.

## 591. Preserve the ink of a formula in the page and its SVG (#2854)

The SVG of an inline object can leave the document. A display list
consumer may have only this string. Carry the edition foreground on its
root and keep positioned text in the same order as the paths. When no
colour is set, `currentColor` inherits the foreground of the caller.

Use `MathLayout::visit` for an ordered sequence of borrowed outlines and
positioned characters. Keep `paths` and `fallback_text` for consumers that
only need one kind. A page may resolve a character to an embedded glyph.
When drawing a `MathRender` on Canvas, use its positions, size, baseline
and fill, including when there are no outlines. The host chooses the
serif fallback face, as it does for the corresponding SVG text. In a
mirrored frame, turn the whole expression together.

The page bitmap cache has one owner. A live tree may retain a lookup
key, never an evicted bitmap. Bound the cache to 512 entries and 32 MiB
of RGBA pixels across all zoom levels. A drawing larger than the budget
goes directly to the page. Zoom and colour changes must preserve the
drawing order and text. This budget does not include the browser's
own image storage or the canvas used for a complete page.

## 592. Give a returned Word book a separate streaming budget (#2855)

The full editor test exposed three rejections of the editor's own
formatted exports. The Arabic Alf Layla main story has 366,689,544
uncompressed bytes. The English Hongloumeng and Paradise Lost stories
fit in 256 MiB but exceed two million XML nodes. The large corpus
experiment in decision 039 supplied higher limits to the whole package.

Use the larger allowance only for the relationship-selected, streamed
UTF-8 main story of a book review. Detection, recovery and application
in a session and the two-input command opt in explicitly. A general
import and any `ReadOptions` supplied by a caller keep their limits.
Permit up to 512 MiB and 24 million XML nodes for that one stream.
Preserve the batch, nesting, reference, map, archive and aggregate
expansion limits. Refuse an oversized side part even if unused. The
large member cannot be read in full through a second relationship,
another content type or a UTF-16 fallback.

Verify the original books with their maps and independent edits. Also
exercise tiny budgets, a renamed story, conflicting relationships and
a late decoding error. A failed read must never apply a partial edit.

The public `BookReview` keeps recovery records, comments and bookmarks
across batches and releases the converted blocks of each completed
batch. Its type exposes only review operations. A caller that wants
to convert the visible story continues to use `WordDocument`. Both
paths share the OPC reader and the checks on complete XML children.
See the [corpus and memory measurements](WORD-REVIEW.md).

## 593. Fit an anchored picture in its final place on the page (#2857)

Status: accepted (2 January 2027). Resolves the photograph in decision 468.

The independent picture pass used the space left by text at its first
size. In a stack the fit of an earlier story can move a later card and
therefore the picture attached to it. Wait until the frame's turn in
template order before fitting an automatically sized picture frame
anchored to another object. This also handles a move towards the edge.
Use the same order when reusing the measured sheet after an edit.
Keep the existing rules for shared picture groups, exclusions, linked
stories and continuation.

Use the largest permitted step that fits the page. A named frame can be
smaller than that space. The outside-area warning still tells the editor
about ink beyond the frame. In small/1125 the 395.83 px photograph has
354.33 px available at first and 384.19 px after the text fits. The
95% step now matches 1.x. Both engines report the 0.9 mm overhang at
each end.

## 594. Recommend heights in whole millimetres after fitting (#2856)

Status: accepted (2 January 2027). Resolves the rounding in decision 468.

Use the tolerance of the overflow proposals, one millionth of a
millimetre, before rounding a maximum down or a minimum up. The
difference of two page coordinates can lie either side of an exact
number of millimetres. A note that starts 8 mm into a 52 mm card has
44 mm available in every copy of that card.

For a centred attachment each edge moves half the change in height.
Use twice the larger overhang when reducing the attachment or growing
its host. With a single column of automatically sized pictures, moving
the centre can restore the full pictures and expose clipped material.
Reserve their unscaled depth in the proposed host height. Leave
captions and gaps at their measured sizes. The recommendation is in
whole millimetres and can be conservative. It has no effect on the
page until the editor applies it.

The [replay](REVIEW.md#anchored-pictures-and-height-suggestions)
compares both engines and applies the proposed changes one at a time.
The 1.x suggestions remain available for comparison.

## 595. Closing figures stay below the foot of chapter notes (#2858)

Status: accepted (2 January 2027). Resolves note-figures 61/123 in decision 480.

A picture or table at the foot of the last sheet can move up to the
last lines of text. Chapter notes aligned to the foot move down to
the edge of the area reserved for those objects. Looking at the
lines before this second move allows both to use the same gap. In
1.x and Rust this could hide all but the first line of two notes.

Remember whether the column ends in a note that will move down.
In that case leave the page-wide objects in their reserved positions.
An earlier column matters just as much as the last one. Notes set
next to the text and ordinary footnotes retain their existing rules.
No second layout pass is needed.

[Compare the lines, note areas and placed objects](REVIEW.md#figures-and-chapter-notes)
against both the 1.x trees and the preceding Rust build.

## 596. A wrapped box leaves less room for a kept title (#2859)

Status: accepted (2 January 2027). Resolves mixed 62/153 in decision 480.

The first title under a box keeps its column-head spacing. It can
start near the foot of the sheet even though the column has no
earlier block of text. In 1.x and Rust the title fit there by itself
and left the whole paragraph on the next page, even with keepWithNext
on. Use the existing test for the lines required below the title
when an object occupies the head and the cursor has moved down.
Honour the exception for facing pages and stop after at most four
moves. A die cut alone does not count. It can repeat on each leaf.

In a 500 × 600 px example a 30% box precedes the title. Turning the
keep off leaves the title on page one. Turning it on moves the title
to page two with the opening lines. At 560 px both move with either
setting. At 660 px both start on page one. The [engine test](../crates/engine/tests/text_beside.rs)
checks the three sizes. The [column test](../crates/layout/src/paginate.rs)
also gives each successive column the same obstruction.

For seeds 61 through 64 and cases 0 through 199 of each kind listed
below, compare the [generated books](random/README.md) using the Rust
engine immediately before and after the change. Of 12,800 trees
12,791 are unchanged. Nine titles regain the first lines of their
paragraph, including mixed 62/153. Three books need one more page.
In the nine books, 21,566 letters remain, with zero intersections,
zero lines outside the sheet and the same blank leaves. Twelve edit
attempts each on 56 size and setting variants and 14 affected or
nearby examples give the same trees and findings as a fresh layout.

The kinds are grid-sections, grid-keep, grid-balance, grid-gutters,
grid-notes, grid-across, grid-floats, grid-blocks, wrap, holes,
two-columns, mixed, settings, wide-titles, foot-boxes and medley.

## 597. Give each generated endnote its own lines at a column turn (#2860)

An authored note has a block of its own. Several citation and address
notes can instead share the address of their caller. For unequal text
columns or a change of part measure, use the flow item's numbered run
list for the initial measurement and rebreak its remainder at each turn.
Leave the caller's cache entry intact. A symbol beside a note is an
object whose dimensions also depend on the receiving column (#2861).

The two failures in medley 63/18 and 64/169 now fit. Vary the opening
in `citation_pages.rs` from 6 to 126 words by threes, once or twice,
with a citation before or after a written note or three citations.
In 246 examples the old native build put 466 lines off the sheet in
233 books. The new one puts none there. All 122,803 letters, all line
texts in reading order and all 299 page assignments by count match
1.149.1. In three cases (87, 90 or 93 words twice, citation first) the
last short note stays in the first column on the same final page.
Six wide edit trials per example match a fresh composition. The split
regression checks both directions, including a return to the wide
column in the middle of one citation.

# Postext in process

The workspace crate `postext-engine` is the canonical native library.
The [public SDK](../../../packages/postext-rust/README.md) exposes the same
types under `postext::engine` and preserves the 1.x command builders.
See the [migration gates](../../migration/README.md) before substituting
it for a production host.

## Open a publication

Use a path dependency from the repository root. No npm installation, program on
PATH, system font lookup or writable working directory is needed.

```toml
[dependencies]
postext-engine = { path = "rust/crates/engine" }
```

```rust
use postext_engine::{Document, OpenOptions, Result};
use std::sync::Arc;

fn revise(input: Arc<[u8]>) -> Result<Vec<u8>> {
    let reader = OpenOptions { locale: Some("es".into()), ..Default::default() };
    let book = reader.open(input)?;
    let changed = book.replace(0, 0..0, "# Prólogo\n\n")?;
    assert_eq!(book.revision(), 0);
    changed.to_bundle()
}

fn draft() -> Document {
    Document::markdown("## Introduction\n\nAn in-memory chapter.")
}
```

A `Document` is an immutable revision. `Chapter` retains its file identity, title
and `Source`. The two indexes count original UTF-8 bytes and UTF-16 code units.
Offsets restart in each chapter. Both ends of a range are scalar boundaries and
the end is exclusive. A BOM and CRLF remain in the source. Contents do not
normalize on read or edit. The editable source and chapters are persistent
balanced sequences. `Source::slice` can borrow a leaf. Calling `Source::text` on
an edited chapter materializes just that chapter. Saving a full archive explicitly
materializes the publication. `Document::file` reads original provider data.

## Review settings in memory

Call `postext_engine::config::unknown_keys(&settings)` on a JSON value
before loading a font or opening a project. Through the public SDK the same
entry is `postext::engine::config::unknown_keys`. Each `UnknownKey` owns the
display path, the property as written and an optional suggested replacement.
Display paths for page templates, frame looks and label styles use escaped
JSON pointers. Most other sections use dots and bracketed list indices.
Keep the original key when highlighting an arbitrary property name.

After opening, `document.unknown_config_keys()` borrows the cached findings
for the selected edition. Text edits share this result. A replacement
configuration via `with_config` starts a fresh review. Composition includes
the findings as document-level `unknownConfigKey` warnings. An ignored key
does not by itself prevent layout. Callers decide when a warning should
block publication. This query covers spelling, separately from validation
of values, resource references, content and print requirements.

Use `config::content_in_config(settings, metadata)` to check text embedded
in page designs. After composition, `snapshot.content_in_config()`
borrows the findings with the first chapter's front matter applied over
the edition metadata. Each finding identifies the authoring path and
owner, gives the total number of texts and characters and lists the first
twenty element paths. `ContentRule::new(settings, metadata).evaluate(text)`
also exposes the literal and the text remaining after allowed phrases.
This single-text query remains available when the warning is disabled.
`with_config` starts a new review. Body edits can reuse the previous one
while title, subtitle, author and publisher remain unchanged.

## Project rules and limits

- Read a single Markdown source, multiple chapters, version 1 and version 2
  manifests, empty design bundles and archives inside a single wrapper. Locale
  selection scores the exact key, language and script, region, then manifest
  language and declaration order. The small built-in matcher does not implement
  every ICU likely-subtag alias. Unknown language labels fall back to English.
- `document.locale()` identifies the served edition. Read
  `document.resolved_styles()?.locale` for the text defaults of a
  project. An explicit editorial locale takes precedence over a
  dictionary tag. With neither, a preset uses the factory text default
  (`en-us`). Declare `config.locale` to select locale-specific paragraph
  direction, punctuation and word breaks. The native `Document::book`
  constructor also takes a default text language. It stores that choice
  in `bodyText.hyphenation.locale` when neither setting was supplied.
  Use `TextStyle::shaping_language()` for the actual OpenType request.
  It is empty in host mode.
- `language::right_to_left(locale)` infers the base direction from
  the script. Use `styles.body.rtl` for the effective paragraph default
  and `styles.page.right_binding` for the spine. The two can differ
  in vertical books, comics and publications with an explicit binding.
  `view.spread(index)` already accounts for the spine. The
  [pinned script data](../../migration/CONFORMANCE.md#locale-spine-and-regional-rules)
  works without a system locale database. Include the
  [Unicode license](data/CLDR_LICENSE.txt) in redistributions.
- A region override controls CJK punctuation and ruby defaults.
  Language still determines the default emphasis and Korean word breaks.
  Vertical right-to-left pages and character grids disable automatic column
  balancing by default. A grid relaxes widow prevention, and in the
  Japanese region also orphan prevention. Explicit settings take priority.
- Keep the original manifest, selected edition metadata, writing and reading
  configuration, chapter list, declared font variants, resource models, profiles
  and unconsumed extensions. Resolve the settings over the reader base, then apply
  locale overrides. From rule version 21, merge keyed lists and nested values.
  Lengths and colors are atomic. Earlier versions replace top-level fields.
  Content-sensitive compatibility pins run at open time. Stamps above 29 fail
  with a typed error. Reopening an edited legacy archive recomputes these pins.
- `OpenOptions::from_provider` accepts a caller's immutable `ResourceProvider` or
  a `BTreeMap<String, Arc<[u8]>>`. All reads use relative names. Providers
  should return bounded immutable buffers and enforce confinement. The optional
  directory adapter expects an unchanging trusted tree. A read-only adapter can
  omit file enumeration. Saving then fails explicitly to prevent lost attachments.
- For a compact bundle, use
  `let doc = options.open(bytes)?.resolve_bundle_media()?;` before starting
  a session. This checks file declarations in the selected edition,
  including unused pictures. A required bitmap or SVG must exist. Missing
  playback and poster files of an explicit video add `bundle-video` and
  `bundle-poster` warnings respectively. Only the available top-level
  poster can become the still. The manifest used for saving stays intact.
  Use `resolve_bundle_media_with(&token)` for cancellation between entries.
- A custom provider may implement `file_size` to check availability and
  size without reading image data. Unknown size falls back to one cached
  read. ZIPs, in-memory maps and stable directories have indexed or metadata
  lookups. A name check alone cannot establish that the pixels are valid.
  Skip this operation for expanded editor records or deferred providers.
- Default limits are 512 MiB input, 65,535 entries, 256 MiB per file, 1 GiB
  total decoded data and 16 MiB for the manifest. The ZIP directory is checked
  before any member is inflated. Members use their own declared bound with CRC
  verification on access. Only the preset and selected chapters are needed for
  opening. A missing or corrupt deferred asset is detected when it is requested.
  Resources cache successful reads. Provider calls occur outside cache locks.
- Saving uses a stable filename order and ZIP STORE with a fixed date. The result
  includes every file under the selected root, including unselected editions.
  Original compressed streams, wrapper folders, directory entries and ZIP metadata
  are outside this contract. Absolute paths, traversal, backslashes, drive names,
  multiple implicit roots and duplicate normalized entries are rejected. Two
  chapter slots with conflicting edits to the same file cannot be saved together.
- The declared resource id identifies the first occurrence. Copies are dropped,
  conflicting declarations get new ids and both cases produce diagnostics. Per
  edition artwork changes invalidate inherited dimensions and print originals.
  Resource type, font recognition, binary availability and visual fidelity are
  separate checks. Retaining configuration does not imply a compositor already
  implements the setting.

The bundled resource labels are data from Postext's existing multilingual
tables. Compare `node rust/migration/resource-data.mjs` to
[data/resource-types.json](data/resource-types.json) and the same command
with `--supplement` to [the optional type defaults](data/resource-supplement.json)
when labels change. `Document::resource_type` returns the unmodified
catalog record. Composition fills in missing fields and handles the
video, example and unnumbered defaults on demand.
That development check is independent of Cargo build and runtime.

### Adopt a manuscript prepared in memory

Use `OpenOptions::from_parts` when an importer or editor already owns
the manifest value and native chapter sources. Supply the selected
edition's chapters in order with the declared titles and paths.
Place only the remaining files, including unselected editions, in the
attachment map. For a virtual filesystem with deferred reads, use
`from_provider` instead.

```rust
use postext_engine::{Chapter, OpenOptions, Result, CONFIG_VERSION};
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc};

fn prepared() -> Result<Vec<u8>> {
    let manifest = json!({
        "version":2, "configVersion":CONFIG_VERSION, "locale":"en",
        "id":"lamps", "name":"Lamps",
        "chapters":[{"file":"lamp.md","title":"A lamp"}],
        "resources":[{"id":"lamp","kind":"svg","typeId":"figure",
                      "file":"art/lamp.svg","altText":"A desk lamp"}]
    });
    let text = Chapter::new("lamp.md", "A lamp", "Light\r\n");
    let artwork: Arc<[u8]> = Arc::from(&b"<svg width='10' height='20'/>"[..]);
    let assets = BTreeMap::from([("art/lamp.svg".into(), artwork)]);
    let doc = OpenOptions::default().from_parts(manifest, vec![text], assets)?;
    let edited = doc.replace(0, 0..5, "Midnight")?;
    assert_eq!(&*edited.file("lamp.md")?, b"Light\r\n");
    edited.to_bundle()
}
# prepared().unwrap();
```

The document shares the source buffers and keeps the original manuscript
available through `file`. Asking for the original preset or Markdown
materializes its bytes on demand. A save uses the current revision.
File count and expanded source and attachment budgets apply at admission.
The exact size of a generated preset is checked on emission. Use
`from_parts_with` to cancel between sources. A chapter with a different
name, path, position or title is rejected.

## Read structured Markdown

```rust
use postext_engine::{Document, BlockKind, Parser, Result};

fn inspect() -> Result<()> {
    let source = "# First\n\nRead **this** first.";
    let book = Document::markdown(source);
    let mut parser = Parser::new();
    let chapter = parser.chapter(&book, 0)?;
    assert_eq!(chapter.block(0).unwrap().kind, BlockKind::Heading(1));
    let prose = chapter.block(1).unwrap();
    let range = chapter.range(1).unwrap();
    assert_eq!(&*prose.text.value, "Read this first.");
    let run = prose.text.spans.iter().find(|r| r.marks.bold).unwrap();
    let authored = prose.text.original_range(run.range.clone()).unwrap();
    let input = &book.chapter(0).unwrap().source;
    let a = input.at_utf16(range.start.utf16 + authored.start)?;
    let b = input.at_utf16(range.start.utf16 + authored.end)?;
    assert_eq!(input.slice(a.utf8..b.utf8)?, "this");
    Ok(())
}
```

`Document::parse` is the one-shot version. Reuse a `Parser` to retain scratch
buffers between chapters. `ParsedChapter::range` includes the front matter
offset in its origin. `Text::original` is a block-local UTF-16 position, like
the exchange source map after subtracting the block start. Select a whole
generated object or variable with `Text::original_range`. An invisible index
mark can precede its owner. `ParsedChapter::annotation_units` returns the
mark's location in the original chapter.

The model separates structural blocks, displayed text, marks, annotations
and rich payloads. Scope and source identity survive parsing. Block ordinals
belong to one revision. For source-preserving edits use `Document::replace`
on the original text. Do not regenerate the file from display strings.

See [the comparison protocol](../../migration/CONFORMANCE.md) for measured
coverage. Raw BibTeX, notation, figure and comic payloads still require a
specialized consumer. This parser does not execute front matter, recognize
arbitrary YAML tags, fetch links or initiate a host fallback.

### Inspect an authored boundary

`ParsedChapter::authored_boundaries` is a sparse slice in source order.
The same records are available on a composed revision. A boundary belongs
to the next logical content block and appears only on its first placement.
To list contributing source ranges without copying the chapter, use the
IDs returned by `vdt::AuthoredBoundary` with that revision.

```rust
use postext_engine::{Document, Result, Snapshot, vdt::Location};

fn inspect() -> Result<()> {
    let source = "Opening.\n\n:::pagebreak\n\n:::space{lines=1.5}\n\nDawn.";
    let parsed = Document::markdown(source).parse(0)?;
    let edge = &parsed.authored_boundaries()[0];
    assert!(edge.page_break());
    assert_eq!(edge.space_lines, 1.5);
    assert_eq!(parsed.boundary_before(edge.owner.index), Some(edge));
    Ok(())
}

fn inspect_fragment(view: &Snapshot, loc: Location) {
    if let Some(edge) = view.fragment_boundary(loc) {
        assert_eq!(Some(edge), view.boundary_before(edge.owner));
        for id in edge.page_breaks().chain(edge.spaces()) {
            let at = view.source(id).unwrap().start;
            println!("{} {} {}", id.chapter, at.utf8, at.utf16);
        }
    }
}
```

An explicit page or column break discards earlier pending space.
Consecutive page breaks contribute a single reading break with all
their source IDs. A part boundary clears pending instructions. Leading
and trailing directives without content on both sides produce no entry.
Inspect the source blocks themselves to see discarded directives.
A physical layout can spend only the space remaining in the column.
Reflowable HTML and EPUB use up to three spacing tiers and keep a
separate navigation marker for each printed page. The reading writer
applies a first child's boundary to its callout and leaves list markers
to the reader. These accessors are additive. The compact exchange format
and the version of the project file stay unchanged.

### Page slots and text columns

Use `PageStyle::slots(page_index, rtl)` for all the physical
slots of a standard band. Pass the same direction as
`snapshot.styles().body.rtl`. Use `PageStyle::frames` for
the slots that participate in body pagination. On a
`oneAndHalf` page, the first is always the main column,
even when the side column is physically to its left. The
side percentage applies to the full inline extent. The
main column receives the remainder after one gutter.
Inner and outer sides follow the binding on mirrored
horizontal pages. In vertical writing the side is measured
along the logical inline axis.

Inspect `page.columns` for the actual bands after headings,
limits, notes and other reservations. An entry with
`reserved_for_floats` cannot accept a body paragraph.
Use the column's own `index` and `band` to address it.
A text side column is a normal flow column. The local
`:::columns` groups inside a fragment have their own
geometry and indices.

`Styles::side_column_issues()` gives the configuration
path, original value and reported percentage for each
clamped share, including named sections. The exact resolved
fraction is `PageStyle::side`. For a finding in a particular
revision, use `Snapshot::diagnostic_side_column(index)`.
The caller's document keeps the original configuration.

In the 0.1 preview, literal construction of `PageStyle` and
`Column` needs the new `side_mirrored` and `reserved_for_floats`
fields respectively. Prefer resolving a style and reading
the immutable columns from a snapshot. Older native output
omitted float-only columns. Clients using the number of
columns as a text capacity must now skip those slots.

### Fonts and languages

`Typesetter` owns the shaping cache. Supply a `FontLibrary` and reuse the
worker. One `ShapeOptions` describes a directional run. Glyph positions
returned by `shape` use the face's design units, clusters use UTF-16.
`FontFace::open` exposes the same variation coordinates to outline consumers.
No face is installed or discovered implicitly.

Use `Typesetter::shape_graphemes_into` for the cluster policy of composed
text. A letter and its combining marks share a cluster. The lower-level
`shape_into` retains character clusters. The paragraph composer resolves
embedding levels against the logical UTF-16 text, then orders runs within
each line. This includes mixed CJK lines and sideways RTL text in both
vertical modes. Directional marks stay in the source without generating
ink. Use the run's level and the glyphs' cluster ranges for editing.
An offset in the source need not own a separate glyph.

For a paragraph, the engine tries the primary family, named fallbacks
in `TextStyle::fallback` and the publication's `symbolFont`. By
default it then tries the remaining registered families in order.
It prefers the requested slant and closest weight. A
registration after the fourth family is eligible. A covering face
must support the base and combining marks together when possible.
Aliases backed by the same data and collection index can share a
coverage check. The first eligible name keeps its own `FontId`.
A new registration or `Composer::clear_cache` invalidates the resolved
choices. A previous snapshot continues to use its original library.

Use `engine.set_font_fallback(FontFallback::Declared)` to confine
new sessions to that first group of families. For standalone
paragraphs use `FontLibrary::set_fallback` before constructing
the `Composer`. The filtered mode requires at least one requested
family to be present. With permissive coverage, an absent primary
generates a substitution warning and an unsupported character uses
the first selected face's missing glyph. A matching line break
in a proof is no assurance that every glyph exists.

```rust
use postext_engine::{Document, Engine, FontFallback, Result, Snapshot};

fn proof(engine: &Engine, document: &Document) -> Result<Snapshot> {
    let mut local = engine.clone();
    local.set_font_fallback(FontFallback::Declared);
    local.options_mut().strict_fonts = true;
    local.compose(document)
}
```

The example requires strict text coverage and fails if a needed
glyph or primary family is missing. To prefer a readable substitute,
keep `FontFallback::Registered` and choose strictness independently.
Inspect `view.fonts().symbol_family()` and each `GlyphRun::font` in
the returned snapshot for choices made by that session. An engine
never carries a document's symbol family into the next document.

### Selecting a static weight

Set `engine.set_font_matching(FontMatching::Css)` before opening a
publication session for the same static weight order as the native
executable and 1.x publication tools. For example, when a family has
500 and 700, a request for 600 chooses 700. For a request between
400 and 500, look up to 500 first, then below the request, then
above 500. Below 400 prefer lighter cuts and above 500 prefer heavier
ones. An exact match wins in every range. Both policies prefer the
requested slant and keep registration order on ties.

The default `FontMatching::Nearest` minimizes the weight difference in
the preferred slant. Set the same policy with `FontLibrary::set_matching`
for standalone lookups. A variable face answers for every weight in the
range of its file, and is set at the weight of the text and, if it has an
`opsz` axis, at its size in CSS pixels. An axis given in the descriptor
stays as it is. `FontLibrary::instances` lists the instances that texts
have used, and `fontVariations` in the settings names families at other
axes. A PDF with instances needs the `pdf-variations` feature. Family fallback, missing glyph reporting and the weight policy
are independent. Existing sessions retain their original selection.

### Running text and missing characters

A factory header or footer may use the first heading or the body
face when the locale or the expanded text needs it. Explicit designs
keep their request. Inspect `page.running_font_issues` for each placed
element and `view.running_font_issues()` for the first page of each
distinct finding. Each record identifies the slot, requested family,
weight and slant, selected font, affected characters and actual count
of glyphs painted as .notdef. `RunningFontProblem::Face` is a change
of weight or slant. `Fallback` means the supplied font covered the
text. `Missing` means the proof really lost glyphs. Use
`EngineOptions::strict_fonts` to stop on a missing family or glyph.
Running page numbers and titles can have no source paragraph.

### Placed lines and fractional positions

Use `PlacedLine::baseline()` and `PlacedLine::glyph_origin(index)`
for the line in its fragment. Apply `Fragment::transform` once to
obtain sheet coordinates. `Line::baseline` is the offset of a
shaped row. Adding it to an already translated box can round
differently from translating the whole paragraph. For a 1.x
projection apply `exchange_baseline` to the logical top of
`exchange_bounds`. Vertical text retains its central axis.

When constructing an independent line with the 0.1 preview, use
`PlacedLine::new(bounds, line, role)` in place of a struct literal.
The engine keeps the precise placement adjustment private. Retain
or clone an existing placement when you need its exact geometry.

### Opening letters in the visual tree

A heading level or a `:::paragraphs` group can give the paragraph
a `dropCap`. The first placed fragment owns `Fragment::opening`.
Inspect its `initial` for the separate letter, word, position in the
original text, size in lines, baseline number (`sink`) and reserve.
The actual positions live in the fragment's `PlacedLine` values.
Use `LineRole::Initial` and `LineRole::Hanging` to find the letter
and any punctuation outside the text column. `LineRole::Body` counts
only the body lines. All three are editable. A single word may span
two of these roles without a space between them.

```rust
use postext_engine::{Snapshot, vdt::LineRole};

fn starts(view: &Snapshot) {
    for page in view.pages() {
        for (f, line) in page.lines() {
            if line.role != LineRole::Initial { continue }
            let ink = line.ink_bounds().map(|r| f.transform.bounds(r));
            let original = view.line_source(f, line);
            println!("{} {:?} {:?}", line.text(), original, ink);
        }
    }
}
```

Read the line's source for Markdown delimiters and the glyph range
for the individual cluster. The plain offsets and the word remainder
are UTF-16 counts. Use `Snapshot::source_units` to project them when
they address the original source. `Snapshot::line_source` already
resolves the placed line into both UTF-8 bytes and UTF-16 units.
The drop cap's exchange interval can include punctuation that has
its own geometry. Use the individual lines for editing. A continuation
inherits no second letter. `InitialNotice` explains missing, reduced,
reserved or split initials. These notices have a matching `dropCap`
diagnostic at the affected page and source. See the [API tests](tests/initials.rs)
for links, combining marks, positions outside the column, cancellation
and a fresh comparison after replacement.

A publication reader can call `ReadingItem::initial()` and
`ReadingItem::initial_separator()` on the item in logical order.
`Initial::word` includes the authored quote. A stand-alone letter
can also consume whitespace in its first indent. The separator
method returns that exact string, including a non-breaking space.
Use the original `ReadingItem::text` for the whole paragraph.

- Fixed HTML and EPUB carry the placed SVG plus selectable text.
  The selection layer emits a quote left in the body before the
  detached letter. Each part keeps its own physical location.
- Reflowable editions use the original inline spans and a float.
  The float's relative size and lift survive a reader's change of
  text size. Line breaks and exact baselines depend on that reader.
- The optional `pdf` feature reuses the embedded font program. A
  tagged first word has replacement text under its logical owner.
  A partial link splits the replacement at the link boundary. A
  physical initial can have a separate clickable rectangle.
  Validate the output in the intended reading system. Automated
  text extraction and PDF profile checks cover different behavior.

### Capitalization and language features

`ParagraphStyle::small_caps` and inline small caps draw a one-unit
uppercase substitution at 70% size. Existing capitals keep their
size. `ParagraphStyle::uppercase` applies full-size capitals including
the Greek accent rule. Letters that would expand to multiple UTF-16
units keep their original spelling. The source remains unchanged.
Use the cluster map to translate caret positions even when a capital
uses fewer UTF-8 bytes than the original. A discretionary hyphen
uses the full-size face and has no additional source extent.

Inspect `GlyphRun::chip` for an atomic inline box. An
`InlineBoxKind::Swatch` carries a square of resolved display color,
its border and the gap in the current writing direction. The run
advance includes the gap. `Chip::placement` maps its local ink box
into the line. Paint the supplied paths once and retain the original
source interval for selection. A swatch has no text field or label.

Call `chip.accessible_name()` for a box description. It returns
the label's words, the tooltip or name of a blank field, or the
colour sample's CSS hex value. The name `?` means the palette
lookup failed. Transparent black returns `#00000000`. Call
`line.accessible_text()` on a `Line` to expand these objects in
logical order for speech. Formulas use the original TeX expression.
Ordinary lines borrow the original text.
Use `line.text` for selections and run offsets. A colour name can
be longer than its single unit in the underlying line.

Use `Format::HtmlReflowable` or `Format::Epub` for a reading edition.
A `:swatch{color=sea}` is an image named with the resolved display
colour, or `?` for an unresolved key. A chip's CSS keeps its
configured minimum width separate from the natural padding and
scales with the reader's font. Each label has its own direction.
A space in `:chip[ ]{field=answer}` stands for an unfilled box.
Empty brackets in `:chip[]` remain literal. In a static reading
edition, `data-pt-field` and `data-pt-kind` identify a field. Its
accessible name comes from the tooltip or field name. The reader
needs no script. A face used only inside a label is subject to the
same embedding permission as the surrounding paragraph.

`Languages::dictionary` gives raw Liang break positions in both text units.
For full token and passage rules use `Languages::hyphenate`, with explicit
`Hyphenation` limits, protected names and optional per-language exceptions.
`Languages::word_breaks` provides dictionary boundaries within Thai, Lao,
Khmer and Myanmar. `Languages::line_breaks` adds Unicode line opportunities
without splitting extended graphemes. [Language notices](data/LANGUAGE_NOTICES.txt)
travel with the embedded data.

### Query an emphasis rule

Paragraphs resolve `ParagraphStyle::emphasis` against the
publication language. `Emphasis::Italic` switches the slant, so
an emphasized word in an italic quotation takes the upright face.
`Bold` uses the stronger face. `Color` and `Overline` retain the
base face. The default for an Arabic script locale is bold.
A font substitution can change the face actually selected. Query
`run.font` against the font library to distinguish the selected
face from the requested `weight` and `italic`.

Use the display list to include all the rules automatically. A
consumer drawing its own annotations can also query the exact
rectangles without copying glyphs or creating a display list.

```rust
use postext_engine::{Color, PlacedLine, Rect, Transform};

fn emphasis(line: &PlacedLine, frame: Transform, mut visit: impl FnMut(Rect, Color)) {
    for rule in line.line.overlines() {
        let local = rule.bounds(&line.line).translate(line.origin());
        visit(frame.bounds(local), rule.color);
    }
}
```

An overline belongs to one physical line and can span several
visual runs, including gaps between emphasized words. It contributes
to `ink_bounds` and has no separate text address. The preview
`ParagraphStyle` type now has a public `emphasis` field. Clients
building it from a literal should set the field or start from an
existing resolved paragraph style. An existing `TextStyle` literal
continues to work.

### Standalone paragraph measurement

```rust
use postext_engine::{Composer, Document, FontLibrary, Result, Styles};

fn measure(font: &[u8]) -> Result<()> {
    let mut fonts = FontLibrary::new();
    fonts.register("EB Garamond", font)?;
    let document = Document::markdown("An *editable* paragraph.");
    let styles = Styles::for_document(&document)?;
    let chapter = document.parse(0)?;
    let block = chapter.block(0).expect("one paragraph");
    let mut worker = Composer::new(fonts);
    let paragraph = worker.paragraph(block, &styles.of(block), 600.0)?;
    for line in paragraph.lines.iter() {
        for run in line.runs.iter() {
            let face = worker.fonts().get(run.font).unwrap();
            let glyphs = &line.glyphs[run.glyphs.clone()];
            println!("{} glyphs in {}", glyphs.len(), face.descriptor().family);
        }
    }
    Ok(())
}
```

Pass a `Measures` value to `Composer::compose` when line widths vary
along an obstacle. A paragraph's geometry uses the physical page axes and
the document's DPI. Its `offset` is the unaligned line-box position.
`alignment` adds the painting displacement. The pen positions include
justification. Source offsets in paragraphs are relative to the parsed
block and measured in UTF-16. Point lookup uses the original UTF-8 bytes.
A missing primary family sets `substituted`. Check `Line::missing_glyphs`
when supplying fonts for many scripts.

For a vertical line, `Line::baseline` is the central axis measured
from the left of the local box. `Line::alphabetic_baseline()` is the
flow-coordinate offset used by the exchange VDT. It includes the
regular family's central metric at paragraph size even when the line
starts with code, emphasis or fallback. A 12 px face with a 0.38 em
centre on a 16 px pitch has axis 8 px and flow baseline 12.56 px.
After a clockwise turn a sideways word's baseline is 3.44 px from
the left. Use `PlacedLine::glyph_origin` or `Letters::placement` for
drawing. They already include shaping offsets and the turn's placement.
Apply the enclosing group transforms when mapping onto the final sheet.

Read `GlyphRun::combined` to distinguish a short horizontal group
(tate-chu-yoko) from adjacent upright cells. The glyphs of a group
can share an inline position and have different cross-axis origins.
Always use the recorded glyph ID in its selected face for drawing.
For example, the Japanese text `本の！？本` retains both fullwidth
characters in `Line::text`. A covering face can draw them with
the narrow outlines of `!?` side by side in one em. Quotation marks
can also have regional substitutions. Re-shaping the decoded source
in top-to-bottom mode can select the wrong form of an ordinary kana
and lose those substitutions. Copy and index the logical text and
use the source intervals of its clusters for edits. See the [cell
examples](tests/paragraph/orientation/cells.rs).

### Read and paint a pronunciation

A Japanese base can pair its characters with separate readings as in
`{先生|せん|せい}`. An unsplittable base can share one reading as in
`:ruby[先生]{rt="せんせい" group}`. Provide the primary family and
any fallback fonts to the engine. Check the shaped readings as well
as the body for coverage.

The base remains in `Line::text`. Iterate `Line::readings()` in
logical order or use `Line::reading_index(run)` to find the annotation
on a particular base run. Several fallback runs can share one
annotation. Paired characters can share an `id`. The index is local to
the current line. `Reading::base` addresses the displayed paragraph
in UTF-16. `Reading::source` addresses the original block in UTF-16.
`Snapshot::reading_source(fragment, placed, index)` resolves the base
to both UTF-8 bytes and UTF-16 units in its chapter, when available.
The Markdown delimiters and the reading have no extra caret stops.
Hitting a reading targets its own base. Selection includes the ink.

Each `ReadingRun` borrows its metrics from a shaped line whose
glyphs and clusters belong to the reading. Its `origin` is relative
to the aligned origin of the parent. For a page-space bound use
`placed.reading_bounds(i).map(|r| fragment.transform.bounds(r))`.
Ink can fall outside the base and outside the advance rectangle.
Use paint bounds for culling. In the display list,
`Owner::Reading(index, reading, part)` wraps the glyph commands for
that fragment. Their origins already include both displacements.
Apply the enclosing group transforms once. A renderer consuming
those commands never needs to shape or draw the reading separately.

See [the three writing modes, cropped regions, links and edits](tests/readings.rs)
and [the reproducible publication](../../migration/reading-book.json).

### Read aligned fields and leaders

A literal tab in prose uses a configured stop or a repeated interval.
Without a policy it occupies one word space. An inline `:tab` may
choose its own stop, for example `:tab{at=70% align=decimal leader="."}`.
A paragraph with active tabs uses greedy lines. Vertical text sets
tabs as spaces and reports `tabInVerticalText` at explicit directives.
A run of adjacent literal tabs has one logical character and can
take several stops. A line break can push the tab to the next line.

`Line::tabs()` borrows the final placements. `at` includes indentation.
`start` and `end` exclude it and follow the logical reading direction.
The displayed offset is measured in UTF-16 units from the beginning
of the paragraph. `field.source()` gives the block-local UTF-16 interval.
In a placed paragraph, `Snapshot::tab_source(fragment, line, index)`
resolves the whole directive or literal run to Markdown in both UTF-8
and UTF-16. It returns `None` for a missing placement or when there
is no exact mapping. Field and leader `x` are physical distances from
the line origin. Use `line.tab_bounds(index)` for the gap and apply the
enclosing fragment transform to obtain its rectangle on the page.
For a solid rule use `line.tab_rule_bounds(index)`. The returned
rectangle includes the thickness and vertical displacement. The
line's `tab_em()` is the size used to resolve the stops and guides.
Text patterns have positioned glyphs. To map them in a subset font
use `Line::leader_units(face, glyph)` when the glyph has no ordinary
reading. These units belong to the decorative pattern only.

```rust
use postext_engine::{Composer, FontLibrary, Styles, TabAlign, TabLeaderKind};
use serde_json::json;

fn price(font: &[u8]) -> postext_engine::Result<()> {
    let mut fonts = FontLibrary::new();
    fonts.register("Menu", font)?;
    let styles = Styles::resolve(&json!({
        "bodyText": {
            "fontFamily": "Menu",
            "firstLineIndent": {"unit":"px","value":0},
            "tabStops": [{"position":"75%", "align":"decimal", "leader":"."}]
        }
    }), "es-ES")?;
    let mut composer = Composer::new(fonts);
    let p = composer.plain("Café\t12,50", &styles.body, 800.)?;
    for field in p.lines.iter().flat_map(|line| line.tabs()) {
        assert_eq!(field.source(), 4..5);
        assert_eq!(field.at, 600.);
        assert_eq!(field.align, TabAlign::Decimal);
        if let Some(leader) = &field.leader {
            match &leader.kind {
                TabLeaderKind::Text(pattern) => println!("{pattern}"),
                TabLeaderKind::Rule => println!("rule {} px", leader.width),
            }
        }
    }
    Ok(())
}
```

`ParagraphStyle::tabs` accepts a shared `TabSettings` directly.
Font-relative distances track the final text size. Decimal alignment
uses the first separator of the field and aligns an integer by its
end. The publication locale chooses the Western-digit separator unless
the stop specifies `decimalChar`. A leader never changes `Line::text`.
Text leaders carry empty source intervals and `GlyphRun::is_leader()`
identifies them. Use `Owner::Decoration` when replaying the display
list to keep both rules and dots out of the accessibility tree.

The fixed HTML and EPUB writers place the copy layer at shaped
field origins. Reflowable editions turn a logical row into flexible
cells. A manual break always starts another row. Ordinary print
wraps can change with the width of the reading device. A terminal
decimal or centred field moves to the trailing edge in reflow.
Supply a fixed edition when precise alignment on a separator matters.

For an edit inside a price, `Session::preview` returns the
paragraph with the **new** field positions. Literal tabs can take
several stops. A self-contained `:tab` may specify `at`, `align`,
`leader`, `gap` and `decimal`. An explicit vertical directive needs
a fresh diagnostic pass. Use the actual `Update::reflow` at commit.

A single-line change in a fixed linked story can retain its page
when it preserves a single row at every possible width. The preview
uses the width of the receiving frame. The next publication pass
still starts from the head width. Changing a single isolated sheet
can instead use `Reflow::Region` if a field wraps. A linked story
that changes its cuts needs `Reflow::Publication`. In all three
cases the previous snapshot stays readable.

## Inspect a composed page design

A named design can be queried without a renderer or a font service.
Use `session.styles().templates()` for an open book. A standalone
`Catalog` also accepts immutable settings directly.

```rust
use postext_engine::{Rect, composed::{Areas, Catalog, FrameBuffer, Side}};
use serde_json::json;

let designs = Catalog::new(json!({"pageTemplates": [{
    "id": "article",
    "frames": [
        {"name": "title", "height": "auto"},
        {"name": "body", "flow": true, "height": "fill",
         "placement": {"anchor": {"to": "#title", "edge": "below"}}}
    ]
}]}).into());
assert!(designs.validate().is_empty());
let page = Rect::new(0., 0., 640., 800.);
let ctx = Areas { page, bleed: page, area: Rect::new(20., 30., 600., 740.),
                  dpi: 96., em: 16. };
let design = designs.resolve("article", Side::Recto).unwrap();
let mut buffer = FrameBuffer::default();
design.visit_rectangles(ctx, &mut buffer, |_, _| 40., |placed| {
    if placed.name == "body" {
        assert_eq!(placed.rect, Rect::new(20., 70., 600., 700.));
    }
});
assert_eq!(design.origin("body", "height"),
           Some("/pageTemplates/0/frames/1/height"));
```

`Side::Base` suppresses side patches on spreads. A missing template
or parent cycle yields `None`. A missing parent stops inheritance and
leaves the child usable. `Catalog::validate_with` accepts resource
descriptions and units for label checks and minimum or maximum sizes.
Warnings retain JSON pointers even for a field inherited through a
different variant. The text of exceptionally long cycles is abbreviated
after 64 names. Resolution itself has no such depth limit.

Use `Catalog::expand` to instantiate the module uses of one fence.
It returns a shared design when there is nothing to expand. The
default expansion budget uses `Limits::file_bytes`. A consumer can
set a smaller budget through `expand_with_limit`. This bounds repeated
settings, excluding collection overhead and the original template.

The frame records in `Template::settings` preserve the 1.x design
schema, including field origins. `frame_order` is the dependency order
for the design preview. `order` groups members for layout. Supply a
natural height callback to `rectangles_with`, or reuse `FrameBuffer`
when displaying many previews. These positions precede fitting, group
motion, continuation and rotation. Read the placed VDT for final output.

### Inspect source assignments before composing a page

A source assignment has the same lifetime as the chapter revision it
describes. It owns indices, so reading a story works without serializing
the chapter. Module instances, repeated cells and linked frames are
resolved before laying out text. A paragraph in a different frame still
has its original block identity.

```rust
use postext_engine::{Parser, Setting, Source, composed::Catalog};
# fn main() -> postext_engine::Result<()> {
let design: Setting = serde_json::from_str(r#"{
  "pageTemplates":[{"id":"start","frames":[
    {"name":"title","takes":"h1"},{"name":"body","flow":true}
  ]}]
}"#).unwrap();
let catalog = Catalog::new(design.into());
let markdown = Source::new("::::page{template=start}\n# Oak\n\nA single tree.\n::::");
let chapter = Parser::new().read(0, &markdown, &Setting::Null)?;
let pages = chapter.composed_pages(&markdown)?;
let first = chapter.page_sources(&markdown).next().transpose()?.unwrap();
assert_eq!(first, pages[0]);
assert!(catalog.check_slots(&pages)?.is_empty());
let page = &pages[0];
assert_eq!(&*markdown.slice(page.fence.at("template").bytes())?, "start");
let plan = catalog.plan(&chapter, page)?.unwrap();
assert_eq!(plan.stories[0].head, "title");
assert_eq!(plan.stories[1].cap_heading, Some(1));
let first = plan.stories[1].indices[0];
assert_eq!(&*chapter.block(first).unwrap().text.value, "A single tree.");
# Ok(()) }
```

Pass the original source, including any front matter, to
`composed_pages`. To inspect one page at a time use `page_sources` and
stop after the desired fence. Every diagnostic provides both UTF-8 bytes and
UTF-16 units. Use `Parser::fragment` for standalone Markdown without
front matter extraction. Check `Catalog::check_looks` separately for
unknown appearance names. Pass an entire chapter to `check_slots`
so forward jumps can reserve empty frames on later pages.

`Catalog::plan` returns `None` for an unknown or unusable template.
Its content remains in ordinary flow. `plan_with_limit` puts a ceiling
on materialized settings for repeated grids and modules. `Story::indices`
orders each chain by frame, then by source position within the frame.
The list of stories follows the first occurrence of their content or
empty styled fence. `PagePlan::loose` preserves any remaining content.
The plan contains no measured lines or final page positions.

### Read final frame geometry in a native snapshot

The paginator reserves template sheets in the same page stream as
flowing text. A `Page` with `composed` set can contain empty frames and
can own one half of a spread. Keep the snapshot while reading its
slices. No interchange payload is produced.

For an inset's last slice, `Snapshot::frame_source` includes the closing
delimiter. Individual line and fragment ranges still refer to their
children. Use `Page::fragment_flow_box` with the page-local fragment
index to resolve the current column or the body of the innermost
callout. This is the rectangle to pass to
`Fragment::exchange_resource_line` when projecting a resource.

```rust
use postext_engine::{Engine, Point, Result};

fn inspect_frames(project: &[u8], index: usize, pt: Point) -> Result<()> {
    let engine = Engine::new();
    let snapshot = engine.compose(&engine.open(project)?)?;
    let Some(page) = snapshot.page(index) else { return Ok(()) };
    let Some(sheet) = &page.composed else { return Ok(()) };
    for frame in sheet.reading() {
        let span = snapshot.frame_source(index, &frame.name);
        println!("{} {:?} {:?}", frame.id, frame.bounds(), span);
        for fragment in page.frame_content(&frame.name).unwrap_or_default() {
            for line in fragment.lines.iter() {
                let area = fragment.transform.bounds(line.bounds);
                let source = snapshot.line_source(fragment, line);
                println!("{area:?} {source:?}");
            }
        }
    }
    if let Some(top) = page.frame_at(pt) {
        println!("{} {:?}", top.name, snapshot.hit_test(index, pt));
    }
    Ok(())
}
```

### Hit test a tab or title in page coordinates

A frame's decoration can have a label and several title lines.
`panel_hit` accounts for the text fit scale, vertical axes and the
frame rotation. It checks advances and leaves empty corners outside
the target. `panel_bounds` returns the enclosing page-aligned box.
The frame may contain text from the design, with no corresponding
Markdown attribute. A line index is meaningful only in this revision.

```rust
use postext_engine::{FrameText, Point, Rect, Snapshot, SourceRange};

fn panel_target(view: &Snapshot, page: usize, name: &str, point: Point)
    -> Option<(FrameText, Rect, Option<SourceRange>)>
{
    let frame = view.page(page)?.composed.as_ref()?.frame(name)?;
    let field = frame.panel_hit(point)?;
    let bounds = frame.panel_bounds(field)?;
    let line = frame.panel_line(field)?;
    let source = view.frame_attribute(page, name, field.attribute());
    println!("{} ({} glyphs)", line.text(), line.line.glyphs.len());
    Some((field, bounds, source))
}
```

`frame_attribute` scans the original fence on demand. The returned
range covers the attribute value, excluding its quotes. For example
`FrameText::Title(1)` and `FrameText::Title(0)` can name the same
source value. Use `range.bytes()` for a Rust edit or `range.utf16()`
at the corresponding host boundary. Treat escapes in the source as
part of the spelling. The drawn label and title are separate from
the text flowing through the frame.

When painting manually, apply `frame.transform` to the unrotated
surfaces in `frame.panel`. Use `frame.content_transform` instead for
the panel's glyphs. The built-in display list already applies each
mapping once. A joined tab reserves its full height at the start or
end of the block. The title can rewrap as type becomes smaller. Frame
padding and the height of the tab stay fixed.

### Query modules and their source attributes

`ComposedPage::modules()` yields instances in source order. Use
`module(name)` for direct lookup. The name is scoped to the authored
page and can be an inferred name such as `card[2]`. It remains stable
across a whole-row turn. A continuation starts at the first remaining
instance. When a later sheet owns the row, the instance is still
queryable with no rectangle. The snapshot shares its source record
with other waiting sheets. Use `placed_modules()` for just the
assigned slice and `pending_module_count()` for the size of the
remaining suffix. Both queries take constant time.

```rust
use postext_engine::Snapshot;

fn inspect_card(view: &Snapshot, page: usize, name: &str) {
    let Some(sheet) = view.page(page).and_then(|p| p.composed.as_ref()) else { return };
    let Some(card) = sheet.module(name) else { return };
    if let Some(bounds) = card.rect {
        println!("{} {:?} {:?}", card.template, bounds, view.module_source(page, name));
    }
    for (field, value) in card.attrs.iter() {
        let span = view.module_attribute(page, name, field);
        println!("{field} = {value} {span:?}");
    }
}
```

`rect` is physical and page-local. On a spread, intersect it with the
current page clip. `flow_rect` is the logical rectangle of the whole
instance on the unsplit sheet. Inspect each frame separately for its
rotation, local ink, source lines and reading order. Neither rectangle
is an ink outline. Attribute spans exclude the quotes and refer to
the current chapter through the module's own opening block. Custom
attributes exclude `name` and `template`. Hold on to the old snapshot
to read the previous revision.

### Read a repeated gallery

Use `sheet.frame("caption[2]")` for the second member of a repeated
slot. For a gallery in a module, include its instance prefix, for
example `gallery[1].caption[2]`. Query `Snapshot::frame_source` with
the complete name. A caption nested inside an image fence belongs to
that image occurrence. A separate fence can occupy a cell of its own.

A label anchored to a sibling in its cell wraps inside that column.
A page reference uses the page's area. A label above the main frame
can move the main frame down. A change to a caption can also change
the height of another cell or the start of the next row. After an
edit, read the new rectangles, scale and overflow on the affected
sheet. See the [replacement and clipping tests](tests/fixed_grid.rs).

### Follow columns and continuations

For a standalone frame the engine balances up to six columns using
the allowed breaks in the measured content. A linked chain uses the
whole width of each successive frame. The gap belongs to the story
and scales with it. Padding stays in physical units. A continuation
can leave an empty sender with a successor. Inspect the links before
assuming that zero fragments means an empty manuscript.

The default [continuation policy](src/runtime.rs) allows 16 generations
after the authored sheet. A spread advances a story once. A parity
blank advances no story. The last receiver fits what remains, keeps
the unread lines or module rows visible in the tree and suppresses a
further outgoing link. Query `ComposedPage::overflowing_frames()`
for the frames that warrant a warning. A clipped module track can
contain several zero-height boxes and report only its last cut.

A `frameContinuationLimit` diagnostic identifies overset in a
final receiver. A sibling that simply runs out of space reports
`frame-overflow`. Both carry the physical page and the story span
when available. A repeated design retains the original column count
and gap. Use the actual frame rectangles to locate the resulting lines.

For deliberate stress runs you can request a longer chain. This is
a layout change. Keep the publication policy when comparing with the
1.x hosts. Both choices respect the hard physical budget. Exceeding it
returns `Error::Limit("pages")` and leaves any published revision intact.

```rust
use postext_engine::{ContinuationPolicy, Engine};

let mut engine = Engine::new();
assert_eq!(engine.continuation_policy(), ContinuationPolicy::Publication);
engine.options_mut().max_pages = 5000;
engine.set_continuation_policy(ContinuationPolicy::UntilPageLimit);
// The next session captures both values.
```

Long monotone stories use a bounded prefix for each continuation.
The lower bound on row height includes the shortest line in the
story. The prefix retains additional lines for a legal child split.
Negative spacing, nested callouts and nonpositive row heights use
the complete remaining story. A forced placement and a final page
also retain the complete balance. Cancellation is checked between
sheets. Editing threaded text may still require a publication pass.

`frame_source` covers the source blocks even when one paragraph
crosses multiple pages. `exchange_frame_source` preserves the 1.x
child range convention for a columns group. An unfinished child can
produce a zero-length or absent exchange interval. Individual
`line_source` results remain available on every page.

The stable address for a query is the snapshot, physical page and
frame name. Generated IDs are local to the chapter and can change
after source reordering. Resolve offsets on the snapshot where the
selection was made. `page_source` includes the fence and
`page_attribute` returns the span of a specific authored value.
Frame ranges index the page's columns and fragments. Read
`reading_fragments` for text and `painted_fragments` for stacking.
A topmost empty frame can receive a frame hit without a text caret.

A page or spread can send the rest of a story to a different design.
`overflow.continueIn` can name `template:<id>`. With `next-page` the
template can set `overflowTemplate`. The next page uses its own size,
side variant, positions and frame names. Follow `frame_successor`
and `frame_predecessor` to find the content. The exchange ID keeps
the original sending slot and may also occur on an unused frame.
Two stories competing for one slot can continue on separate sheets
of the same generation. Use the returned page index for selection
and navigation. The [native tests](tests/fixed_templates.rs) show
the source ranges, hit tests and cancellation behavior.

A [transfer to a spread](tests/fixed_transfers.rs) opens on a verso.
A parity blank can appear even between two continuation designs.
Both sides belong to the same generation. Use the physical page
index returned by the link lookup, including when a later column
is empty. An empty column can have a predecessor and no manuscript
range. Pages that join a named jump, a change of template, spreads and
modules that flow agree with 1.x in 228 cases, apart from
[the differences that have a reason](../../migration/COMPOSITION.md#different-on-purpose).
The cases are in [`combined.mjs`](../../migration/composed/combined.mjs).

Continuation marks use the opposite frame's printed label, including an
empty label. A sender's estimate reserves space before the page numbers
are known. The final glyphs can occupy more or fewer lines than this
reservation. The body cut remains fixed. For example, a reader can
outline both the original area and the actual advances.

```rust
use postext_engine::{Page, Rect};

fn notice_boxes(page: &Page, index: usize) -> Vec<(bool, Rect, Vec<Rect>)> {
    let Some(sheet) = &page.composed else { return vec![] };
    let Some(frame) = sheet.frames.get(index) else { return vec![] };
    let map = frame.content_transform;
    sheet.continuation_marks(index).iter().map(|m| {
        let lines = frame.marks[m.lines.clone()].iter()
            .map(|line| map.bounds(line.advance_bounds())).collect();
        (m.incoming, map.bounds(m.bounds), lines)
    }).collect()
}
```

An incoming notice names the predecessor. An outgoing notice names
the successor. They are generated furniture without manuscript
positions. Follow the [jump](tests/fixed_jumps.rs) to edit the target.
When a marker names a page in another chapter the two frames can have
identical IDs. Use `frame_successor` and `frame_predecessor` on the
snapshot to resolve both parts of the address.

A spread can show one frame on both sides of the binding. Use
`page.facing_page()` for the other physical index. Only the owner
stores the story. `view.frame_owner(page, name)` returns that page,
its frame and the transform from owner coordinates to the requested
page. `view.projected_fragments(page)` visits the page in paint order,
including crossing fragments borrowed from the other half. Apply each
translation after the fragment transform and clip to the page bleed.
The display list already does this. A reader or text exporter should
use `reading_fragments` to encounter the story once.

Hit tests take points on the visible page. A hit can refer to an
owner on the facing page. Move the caret in the owner's logical story
and project its stroke on either page with
`view.projected_bounds(caret.line.location, page, caret.bounds(1.0))`.
This returns `None` if no part of the rectangle is visible there.
`visible_highlights` and `visible_resource_highlights` split their
rectangles at page clips. Use the resulting `page` to draw them and the
owner location to edit. Repaint all pages in `update.damage` even if
the changed line kept its original length.

To send the rest of a story to a later page fence, set a frame's
`overflow.continueIn` to `page:appendix#body`, or to
`page:{attr.dest}#body` and supply `dest=appendix` on the sending
page. A receiver can be in another chapter. A local target takes
precedence. A missing or earlier target keeps the content on additional
sheets and reports `continueTargetMissing`. An occupied destination
keeps its own story. A free named frame, the chain head, the sending
frame name or the next available frame can receive the rest. If none
is free, a continuation follows that page.

Frame IDs are chapter-local. Combine `continues_to` with
`continues_to_chapter` and `continued_from` with
`continued_from_chapter`. An absent chapter means the current page's
chapter. The logical source of carried text can differ from either endpoint.
Use `fragment.block.chapter`, `line_source` and `locations` when editing
such text. A linked edit can trigger publication layout again. Untouched
paragraphs still participate in the measurement cache.

Use the snapshot's index to follow a story through nearby frames or a
jump across a chapter boundary. Both directions borrow the final page
and frame, including an empty sender with no text fragments. Neither
call walks the intervening pages or allocates a return buffer.

```rust
use postext_engine::Snapshot;

fn inspect_link(view: &Snapshot, page: usize, name: &str) {
    if let Some((next, frame)) = view.frame_successor(page, name) {
        let text = next.frame_content(&frame.name).unwrap();
        let (previous, sender) = view.frame_predecessor(next.index, &frame.name).unwrap();
        assert_eq!((previous.index, sender.name.as_ref()), (page, name));
        println!("Page {} receives {} fragments", next.label, text.len());
    }
}
```

A template sheet's footnotes are set at the page measure, even when the
call is in a narrow or continued frame. Inspect `page.note_areas`. Each
area points to its own page-level column and to a range of fragments
outside the named frames. The note column follows the design columns.
Its `bounds` retain the original area and `flow_bounds` give the
remaining area, also exposed as `page.content`. Reading and painting
traverse the attached notes after the frames. A note hit has a source
block and can be selected even when `page.frame_of` returns `None`.
Explicitly positioned frames keep their geometry. Review them for
collisions with the note band, especially when importing layouts with
different fonts. Chapter-end notes remain in document flow.

For editing, get the ink text from `PlacedLine::text()` and the
source interval from `snapshot.line_source(fragment, placed)`.
A native word can contain a supplementary character or a cluster of
several scalars. A UTF-16 position inside a surrogate pair is invalid.
Use `Edit::utf16` to validate both ends before applying an edit, and
`snapshot.caret` to find an insertion edge. The font chain still
determines which glyphs draw. Register a covering fallback even
when a document happens to wrap the same way with a missing glyph.

For a 1.x line record pair `snapshot.exchange_line_text(fragment, placed)`
with `snapshot.exchange_line_source(fragment, placed)`. The first borrows
the string where possible. A plain greedy line can include a
consumed ASCII space in this representation. That space contributes no
advance or caret stop. A character space with width, such as U+2003, can
belong to the ink and the source. Keep the line's explicit range instead
of inferring it from the exchange string or trimming the string.

The frame rectangle and its rotation describe the outer box.
`content_transform` also applies the fit scale. A fragment's transform
already includes both, so apply it once. Vertical forms have physical
axes in memory. For logical 1.x coordinates use
`frame.exchange_on(&snapshot.styles().page, page.trim)` for the
outer box. Use `frame.exchange_content_on(&snapshot.styles().page, page.trim)`
with `PlacedLine::exchange_bounds` for its unscaled lettering. Use
`frame.exchange_surface` before that content mapping to describe a
fixed surface inside the expanded exchange frame. Add
`PlacedLine::exchange_baseline` to the logical top. For a page area,
use `PageStyle::page_to_flow(page.trim)`. Its inverse is
`PageStyle::flow_to_page(page.trim)`. The transforms include the
page's direction and trim size, even on a foldout. A turned picture
still has upright physical bounds. The single line returned by
`Fragment::exchange_resource_line` represents the space occupied
in flow. Inspect `fragment.object` for the actual artwork and
`fragment.exchange_resource_lines()` for the field record.
Continuation labels are
separate from authored text. Frame backgrounds, borders, tabs and
titles are available on `panel` and emitted by the display list.

A fit trial operates on an independent text story and retains the
original size in the paragraph cache. Composed pages are compared
with 1.x field by field. [One list](../../migration/COMPOSITION.md#composed-pages-beside-1x)
says what differs on purpose, what still differs and what is refused.
The engine can keep and report overflowing content.
Register the actual faces and check font substitutions
before comparing two publications. For strict font checks set
`EngineOptions::strict_fonts` before creating the session.

## Compose and inspect a publication

```rust
use postext_engine::{Engine, Result};

fn inspect(project: &[u8]) -> Result<()> {
    let engine = Engine::new();
    let book = engine.open(project)?;
    let mut session = engine.session(book)?;
    let snapshot = session.compose()?;
    for page in snapshot.window(0..3) {
        for (fragment, line) in page.lines() {
            let source = snapshot.line_source(fragment, line);
            println!("{} {:?} {:?} {}", page.label, source, line.bounds, line.text());
        }
    }
    Ok(())
}
```

This example uses the faces in the project. Register additional faces on
the engine before creating the session for plain Markdown or a project
with external fonts. Each session has its own composition caches. Its
immutable snapshots can be retained on a render thread across edits.
Use `compose_with` to receive pass and stage information and check a
`CancellationToken`. Pages reported in the middle of a pass are provisional
until the call succeeds. Inspect `statistics().converged` and `diagnostics()`
before publishing. A specialized block can still produce a diagnostic and
a source representation. A formula with TeX that the engine does not
read prints its source ([#2770](https://github.com/drnachio/postext/issues/2770)),
and a score needs the drawing that its host engraves. A host using
Verovio can pass the SVG for each system to `ScoreRenderer::new(session.fonts())`.
Call `draw` at the requested width and with the requested text family.
Check `DrawnSystem::left` for a brace or label that needs more room
before turning the drawing into an `EngravedSystem` with `into_system`.
The [renderer](src/engraving/render.rs) measures labels with the same
fonts as the text. It can run without Verovio installed when the
application already has the SVG drawings. The
[status page](../../migration/STATUS.md) lists what is pending, and the
conformance report the exact fields and projects compared.

For a line starting with an escaped punctuation mark, `line_source`
includes the unprinted backslash. In `pay \$9`, the display index of
the dollar sign is 4. `Text::original(4)` and the glyph refer to position
5 in the block. A wrapped line starting at that sign covers the source
from position 4. Both figures are UTF-16 offsets. Use `SourceRange::bytes`
to slice UTF-8. A literal backslash in a code span has its own character
position.

### Read a folio

Choose `page.index` for placement, `page.number` for the logical
value and `page.label` for display. An empty label is intentional.
`page.number_format` is the effective series, including the language's
digits. A visible label can be independent of the sequence used for
the following page.

```rust
use postext_engine::{DigitSystem, Snapshot, parse_number_format};

fn folios(view: &Snapshot) {
    for page in view.pages() {
        let id = page.stable_id();
        let restart = view.page_number_restarts().binary_search(&page.index).is_ok();
        println!("{} {:?} {} {}", page.index, id, page.label, restart);
    }
}

let digits = DigitSystem::resolve(None, "ur-IN");
assert_eq!(digits.format(7, "decimal-02"), "۰۷");
assert_eq!(digits.format(7, "upper-roman"), "VII");
assert_eq!(parse_number_format("一", "ja-JP"), Some("japanese-informal"));
```

`Styles::numerals` is the resolved digit choice. Set `numerals` to
`latn`, `arab` or `arabext` to override it. Otherwise a supported
Unicode `nu` extension takes precedence over the language and region.
An unrecognized page series defaults to decimal with a diagnostic.
Padded decimal is available for counters. Page settings accept the
formats returned by `parse_number_format`.

A `:::numbering{format=lower-roman}` change preserves the current
counter. A `:::numbering{startAt=6}` change preserves the current
format. A pending change skips blank parity pages. An explicit
`::::page` label can suppress the folio, supply a literal, or specify
a canonical decimal or Roman value on a spread. Check
`page.has_explicit_label()` to tell it apart from generated text.
Only the opening sheet owns the authored id. For a warning with
a source, use the snapshot that produced it to locate the attribute.
Headers and footers accept `{pageNumber}`, `{totalPages}` and
`{bookTotalPages}`. Totals refer to the current native publication.
`{pageCount}` remains an alias in native sessions. Use `{chapterTitle}`
and `{chapterNumber}` for the current chapter. A formatted number keeps
its punctuation and omits the separator between prefix and title.
Without a numbering template on level 1, the running field can use
the chapter ordinal. A named style can suppress it with an empty
template or leave the active chapter alone with `runningChapter: false`.

### Inspect inserted pages

A section can begin on either side (`any`), an odd page or an even
page. `always-odd` and `always-even` first require an empty separator
after previous material. Read `ParagraphStyle::break_before` for the
requested side and `force_separator` for this extra condition. No
initial page is added for an opening heading or page break. A spread
has a separate alignment requirement.

```rust
use postext_engine::{Page, vdt::BlankReason};

fn explanation(page: &Page) -> Option<&'static str> {
    match page.blank_reason {
        Some(BlankReason::Forced) => Some("Separator after the preceding chapter"),
        Some(BlankReason::Parity) => Some("Alignment before the following page"),
        None => None,
    }
}
```

Both kinds have `PageRole::Blank`. A trailing `:::pagebreak` can leave
an empty body page with no padding reason. Count the inserted pages
when positioning a physical spread, even if a different folio starts
after them. A parity blank immediately before a chapter can show that
chapter in its running head. A title edit can therefore change a page
before the one containing the edited heading. Use the returned damage
and removed page range when repainting.

### Receive pages during composition

The first page can arrive while later paragraphs are still being measured.
In a book starting with independent template sheets, each completed page
can be displayed immediately. The callback has `total == None` until
pagination determines the page count. A spread, regular flowing text,
continuation, or visible running field containing `{pageCount}` can end
early delivery. Parsing, resource setup and the publication outline still
precede the first page.

```rust
use postext_engine::{CancellationToken, Page, Result, Session, Snapshot};

fn show_opening(
    session: &mut Session,
    cancel: &CancellationToken,
    mut show: impl FnMut(usize, Page),
) -> Result<Snapshot> {
    session.compose_with(cancel, |event| {
        if let Some(page) = event.page {
            if page.index < 2 {
                show(event.pass, page.clone());
            }
        }
    })
}
```

A page clone shares its geometry and glyph storage. Key provisional
content by pass and physical page index. Replace it on a later pass,
keep the returned snapshot on success and restore the old snapshot on
cancellation. Progress within measurement and pagination is independent
of the count of pages already displayed.

## Read a PVDT v1 archive

A renderer with a saved Postext compact document can open its byte
slice in memory. Keep the slice alive while using the frame or any
decoded value. Page and block indexes are zero-based, in wire order.

```rust
use postext_engine::vdt::compact::{Encoder, Error, Frame, Value};

fn read_archive(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let frame = Frame::open(bytes)?;
    let mut page = Value::Undefined;
    for n in 0..frame.page_count().min(3) {
        if frame.page_into(n, &mut page)? {
            println!("{:?}", page.get("width").and_then(Value::as_number));
        }
    }
    if let Some(first) = frame.block(0)? {
        println!("{:?}", first.get("type"));
    }
    let mut doc = frame.root()?;
    if let Some(status) = doc.get_mut("_reviewed") {
        *status = Value::Bool(true);
    }
    let mut out = Vec::new();
    Encoder::default().write(&doc, &mut out)?;
    Ok(out)
}
```

Opening validates the entire binary structure, including the checksum
when present. A valid frame can contain extension fields or a different
object shape. Check the fields you need before using them. Retain the
index for small reads, and use `field`, `page_into` or `block_into` to
avoid expanding unrelated arrays. Use `Frame::open_with_limits` to set
budgets. Reading the entire tree may need a higher allocation budget
than opening an index. For repeated whole documents, `decode_into`
reuses matching containers and `Encoder` reuses writer scratch space.
The writer always emits checksummed v1, in JavaScript property order.

Archive values preserve types such as own undefined properties and
byte fields. Use the typed `Snapshot` above for new composition, source
editing and hit testing. The archive API does not turn an archive into
editable source. In the other direction, `Snapshot::document_tree`
writes a new composition as the document tree of 1.x, and
`Snapshot::page_tree` writes one page. Decision
[408](../../migration/DECISIONS.md#408-where-the-document-tree-differs-from-that-of-1x)
lists the fields that differ.

If the caller cannot borrow the input for the lifetime of a viewer,
transfer the buffer to `OwnedFrame`. The directory stores offsets and
each temporary view can return values that borrow the owner. Taking
the buffer back does not re-encode or copy its contents. Call
`canonical_bytes()` to borrow a checksummed v1 representation. Its
first call rebuilds the frame from the full value tree and compares
the result with the input. Subsequent calls reuse the original bytes
if identical or the alternative buffer if different. The result,
including a budget error, is shared by concurrent readers. An archive
used only for individual queries does not perform this work.

```rust
use postext_engine::vdt::compact::{Error, OwnedFrame, Value};

fn read_first(bytes: Vec<u8>) -> Result<Vec<u8>, Error> {
    let saved = OwnedFrame::open(bytes)?;
    if saved.view().has_document_arrays() {
        let page = saved.view().page(0)?;
        if let Some(page) = page {
            println!("{:?}", page.get("index").and_then(Value::as_number));
        }
    }
    Ok(saved.into_bytes())
}
```

## Edit a revision

```rust
use postext_engine::{Document, Edit, Engine, Result};

fn edit(font: &[u8]) -> Result<()> {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", font)?;
    let mut session = engine.session(Document::markdown("One word."))?;
    let first = session.compose()?;
    let change = Edit::new(&first, 0, 0..3, "Two");
    let speculative = session.preview(change.clone())?;
    let update = session.edit(change)?;
    assert_eq!(first.revision(), 0);
    assert_eq!(update.snapshot.revision(), 1);
    println!("{:?} {:?}", speculative.is_some(), update.damage);
    Ok(())
}
```

Use `Edit::utf16` to validate and convert code-unit ranges. A preview is
optional and never publishes an edit. A successful update returns the
exact old and new ranges, damage on existing or new pages and a range of
removed pages. The pages refer to block-relative source intervals. Resolve
these using the new snapshot even when the page itself is unchanged.

A local edit to an isolated paragraph can replace only the affected
fragments, including continuations in other columns. The preview can
include inline equations. Read the updated `run.equation` even if the
line text and its width have not changed. Its single placeholder
covers both delimiters and the full expression in the source.
Display equations, equation references, disabled math and malformed
TeX may require a fresh pass.

An isolated paragraph can also preview changes inside either the base
or the reading of `{先生|せん|せい}` and `:ruby[本]{rt="ほん" group}`.
Inspect `preview.paragraph.lines[i].readings()` even when its plain
text stays the same. Those source ranges are local to the prospective
block. Use the committed snapshot for final chapter coordinates.
Brackets and pipes outside the recognised readings, nested syntax,
references, links and unrecognised attributes require wider context.
An isolated preview can exist with `preserves_flow == false`, for
example if a reading changes the line count or needs a missing glyph.

A literal inline link, `:chip` label or `:swatch` can change without
repaginating its neighbours. The parser must account for the entire
markup in both versions. Nested labels, references using a separate
definition and ambiguous brackets still take the chapter path.
An isolated link edit can return a prediction even when a linked
frame requires a new pass. Always check `preserves_flow`.

To display a pending URL, use `session.preview_with_text(change)`.
It returns `Some((preview, text))` when prediction is possible.
For a run in `preview.paragraph.lines`, `run.hyperlink(&text)` gives
the proposed destination. On a committed fragment ask
`snapshot.line_text(fragment, line.role)` for its corresponding text.
This distinction matters even when all glyphs and metrics stay the
same. The target is authored data. Apply the application's link
policy before opening it.

Read a chip's visual label with `chip.text()` and its editable
properties with `chip.form_field()`. The glyph covers the directive's
entire source interval. A colour change can affect pixels without
changing that interval, so use the returned damage. Re-read field
properties from the new revision even when two occurrences share
the same field name.

When the line count changes, a region can end at a hard page
boundary or at a verified return to ordinary text flow. For example,
a paragraph can gain a line, push another paragraph onto the next
page, and leave the third page untouched. In that case
`Update::reflow` can be `Reflow::Region`. The two damaged pages
have new fragments. A paragraph can now belong to a different
column or to several pages. Query `snapshot.locations(block)` on
the new snapshot, even for the paragraphs whose text did not change.
An absolute offset later in the chapter can also shift when its
page is shared.

The current local attempt inspects at most eight body pages and
one successor. It accepts up to 256 ordinary text blocks including
that successor and up to 1,024 lines per paragraph. These limits
bound speculative placement and may change.

For a longer change, a single pass can resume from a stored page
boundary in the final chapter. The original layout must prove that
every remaining item is an independent, ordinary paragraph and the
affected pages have no pending reservations or layout findings.
The engine reuses the prefix and carries the pagination cursor over
groups of paragraphs. A later unchanged paragraph starting at the
same page boundary can end the operation with `Reflow::Region`.
Reaching the end of the book yields `Reflow::Publication`, even if
the edit affects only the last page.

Document headers, footers and column rules can stay on their original
sheets. A new sheet uses the same slot, font and image resolution as
a fresh layout, with the inherited chapter title and the next folio.
A new side can be the first to select a missing glyph. Strict font
failure leaves the previous revision intact. With fallback enabled,
read the first new warning on the snapshot and each occurrence on
`Page::running_font_issues`.

When a text or image identifier contains `{pageCount}`, `{totalPages}`
or `{bookTotalPages}`, check damage from the start of the book.
A new last page can change every earlier footer. The complete driver
also handles unproven boundaries, loose paragraphs, reserved notes or
floats, section changes and page-dependent references.

On an edit, `Stage::Page` can start at any physical page. Read
`page.index`, which is zero based. A resumed pass sends only changed
pages and can leave `Progress::total` unknown. You can cancel even
after receiving provisional pages. Keep the previous snapshot until
success. Then repaint `Update::damage`, drop the old page indices in
`Update::removed_pages` and use the new snapshot for source offsets.
Check `statistics()` for actual reuse.

Independent template pages can retain their story assignment, styles and
object dimensions. A change that preserves line heights can update only
the affected text. A changed line count can instead reposition anchors
and frames on that page with the same fitting algorithm. A spread,
overflow, scale change, continuation, emergency break or a changed
dependency may require publication flow. Damage for a text change
includes both the old and new ink in physical page coordinates, after
vertical layout and frame rotation. Discard provisional geometry after
cancellation.

A story threaded through two or more fixed frames can keep a local
edit even if the receivers are narrower. For one unscaled route with
a single body style, the engine checks the old and new paragraph
at each distinct measure. A one-line edit that keeps the same depth
and baseline everywhere can return `Reflow::Paragraph`. The preview
uses the visible width. The next publication pass still starts from
the head width. Three measurements for a two-width edit include the
new head and the old and new receiver lines.

Inspect `Preview::preserves_flow` before using its geometry. A word
that fits on the visible line may wrap in a preceding slot. A split
paragraph, an unavailable glyph, continuation furniture, overset or
a dependent design can all require `Reflow::Publication`. Use the
committed snapshot for authoritative caret and selection coordinates.

For an editor's problems panel, read `diagnostic_count()` on the new
snapshot and call `diagnostic(i)` for the visible rows. Source spans
follow the block sequence in this revision in both units. The first
request for `diagnostics()` after the source length changes can allocate
and resolve the whole list. Subsequent requests borrow the same slice.
Retained snapshots keep their own positions.

## Read script-dependent punctuation

A period in a Latin license such as `CC BY 4.0` can have a different
outline and advance from the same character in an Arabic word. For
a neutral run, `GlyphRun::script_context` exposes the optional
four-byte ISO 15924 tag used in shaping. Draw the positioned glyphs
directly. The UTF-16 glyph source interval and the line text contain
only the original characters and any separately identified generated
ink. No measurement markers are present.

`ParagraphStyle::fallback_script` comes from the publication locale.
`bodyText.scriptContext: false` disables the punctuation probe. The
number direction rule remains independent. A retained composer caches
the probe per ordered set of faces, size, features and language.
After registering a face, compose again to use the new cascade. A
previous snapshot keeps its original glyphs.

## Interact with a page

```rust
use postext_engine::{Highlight, Motion, Point, Result, Selection, Snapshot};

fn select_next(book: &Snapshot, page: usize, p: Point) -> Result<()> {
    if let Some(first) = book.caret_at(page, p) {
        let next = book.move_caret(first, Motion::Next)?.caret;
        let range = Selection::new(first.position(), next.position());
        let pieces = book.visible_highlights(&[range], page..page + 1)?;
        for region in Highlight::regions(&pieces) {
            println!("{:?}", region.bounds);
        }
    }
    Ok(())
}
```

Use `hit_test` to distinguish a table cell, image, marker or actual line.
Use `nearest_caret` for drag operations that continue through a margin.
`caret` resolves a source position and affinity to a physical line segment.
`move_caret` accepts its previous result to retain the desired position on
short intermediate lines. `highlights` and `visible_highlights` accept
multiple directional selections across columns, pages or chapters.
For selection paint, `Highlight::regions` joins touching bands on
the same line and page. The iterator borrows the result slice and
allocates no additional list. Use `region.pieces` for the individual
directions, source intervals and annotation owners. A single visible
area can cover several logical runs.

When placing a menu at the first region in page flow, call
`book.flow_regions(&pieces).next()`. On a mirrored page the two
disjoint areas of a word like `4.0.` can appear in the opposite
order to `Highlight::regions`. The latter visits the ink in its
physical order. Both yield physical page coordinates and borrow
the same pieces. A vertical line keeps its inline order.

Clicking exactly on the common edge of two direction runs selects
the first segment in logical order. A click inside either run stays
on its side. A caret returned by the engine can lie a few floating
point steps outside the exact inset. An actual hit in an adjoining
block always takes precedence over that edge correction.

## Paint a viewport

```rust
use postext_engine::{Command, GlyphCache, Rect, Result, Snapshot};

fn viewport(book: &Snapshot, page: usize, region: Rect) -> Result<()> {
    let mut cache = GlyphCache::new(book.fonts(), 4 * 1024 * 1024);
    book.paint(page, Some(region), |op| {
        if let Command::Glyphs(letters) = op {
            for glyph in letters.glyphs {
                let outline = cache.outline(letters.run.font, glyph.id)?;
                let transform = letters.placement(glyph);
                // Map the design-space outline through this transform,
                // the enclosing groups and finally the device transform.
                println!("{:?} {} segments", transform, outline.len());
            }
        }
        Ok(())
    })
}
```

A renderer implements the full `Command` stream, including push and pop,
clipping, images, vector art and paths. Use `display_list` or
`display_region` to hold commands for replay. Retain the snapshot while
borrowing its runs and keep the outline cache tied to its font collection.
The consumer can discard offscreen pages and repaint only the rectangles
reported by an edit. Device resolution never changes the line breaks.

### Draw and inspect task labels

A standard task square has a character for reading, copying and
search, plus paths for drawing. It has no body caret or font glyph.
Call `PlacedLine::task_box()` for the outer bounds, outline,
color, stroke width and optional tick before the fragment transform.
Hit testing returns `Target::Auxiliary(LineRole::Marker)`. The hit
identifies the owning block. The source selection still copies the
original Markdown, including the brackets if they are selected.

```rust
use postext_engine::{Result, Snapshot};

fn completed(book: &Snapshot, page: usize) -> Result<usize> {
    let list = book.display_list(page)?;
    let count = book.page(page).unwrap().lines()
        .filter_map(|(_, l)| l.task_box())
        .filter(|b| b.checked)
        .count();
    println!("{count} completed tasks in {} commands", list.commands.len());
    Ok(count)
}
```

The [task label example](examples/task_labels.rs) uses only EB Garamond.
Run it with `cargo run -p postext-engine --features pdf,raster --example task_labels`
from the Rust workspace. It keeps seven publications per writing
direction in memory one at a time. Pass a new directory after `--`
to keep the files. A reflowable reader will choose a local face
unless the application permits redistribution.

During development, renderers matching `Brush` exhaustively need a
`RoundStroke` arm for a continuous round join and round caps. Builders
using struct literals should also account for `ParagraphStyle::strike`
and `Line::task`. Keep the shape transform on the line group. Setting
`unorderedLists.taskBox` to `"character"` or supplying a different
character for a state uses normal font resolution for that state.

## Export a page

The default `publication` feature includes the in-memory SVG writer.
Use `default-features = false` for composition and direct access to
geometry and drawing commands only. Enable `raster` for headless
CPU rendering in PNG, JPEG or lossless WebP. This opts into resvg
and its tiny-skia backend, with system font lookup and file mapping
disabled, and the image crate with selected codecs. No operating
system graphics API or JavaScript runtime is used.

```rust
use postext_engine::{CancellationToken, ExportOptions, Format, Result, Snapshot};

fn page_svg(book: &Snapshot, page: usize) -> Result<Vec<u8>> {
    let options = ExportOptions { page, ..Default::default() };
    let token = CancellationToken::new();
    let result = book.export_with(Format::Svg, &options, &token, |_| {})?;
    Ok(result.bytes)
}
```

SVG stores reusable glyph paths and contains its images as data URLs.
The original page text labels the line groups. Glyph outlines are
not selectable text. Use semantic formats when that is required.
The raster API returns straight RGBA bytes via
`publication::Rasterizer::render`. Keep the renderer across viewport
changes for the same revision. An image region uses document units.
Adjacent requests round their shared edge on the same global device
grid. `Bitmap::x` and `y` specify the origin in pixels. The default
backdrop is white. Choose `Color::CLEAR` to preserve transparent paper.

Run from the Rust workspace with a bundle containing its own fonts.

```sh
cargo run --locked -p postext-engine --features raster --example illustrate -- \
  ../docs/examples/open-bundle/lantern.postext /tmp/postext-pages
```

## Frames and illustrations

Use `Page::floats()` for objects outside the main flow. A column's
`bounds` is its full frame. `flow_bounds` is the area available to
text after reservations and balancing. `used` is the occupied depth
in that area. Explicit inline objects stay in the main flow. A reference
can point to both a text fragment and an illustration. Resolve all
placements through `Snapshot::locations` when following a source block.

A page's `note_areas` exposes the separator and the range of its
definition fragments. `Page::notes` yields individual fragments in
reading order. Their source points to the Markdown definition. A
continuation retains the same block identity across frames. A note
anchored to a column is excluded from that column's main text depth.
A chapter-end note participates in the body flow.

Use `Document::resolved_styles` to borrow shared settings before
composition and `Engine::session_with` for progress and cancellation
during project font loading. Multiple sessions can compose independent
revisions concurrently. They share immutable edition resources and the
engine's built-in language data. A custom dictionary or application
font remains scoped to its owner.

## Color conversion

Pass profile bytes to `color::IccProfile::parse`. The optional
`press-profiles` feature also embeds the 15 existing CC0 press profiles.
The catalog metadata and sRGB input profile are available without it.

```rust
use postext_engine::{Result, color::{IccProfile, OutputTransform, coverage}};

fn ink_for_red(profile: &[u8]) -> Result<f64> {
    let press = OutputTransform::new(IccProfile::parse(profile)?, Default::default())?;
    Ok(coverage(press.from_rgb([1.0, 0.0, 0.0])))
}
```

Reuse the transform for all colors in a job. For bulk RGBA conversion,
create a `SeparationLut` or `ProofLut` and apply it to successive tiles.
A separation can produce a separate alpha plane or flatten onto white.

### Inspect a print job

```rust
use postext_engine::{CancellationToken, PreflightOptions, Result, Snapshot};
use postext_engine::color::OutputTransform;

fn check(book: &Snapshot, press: &OutputTransform) -> Result<bool> {
    let options = PreflightOptions {
        transform: Some(press), cmyk: Some(true),
        all_rules: true, painted_colors: true,
        ..Default::default()
    };
    let report = book.preflight_with(&options, &CancellationToken::new(), |_| {})?;
    for issue in &report.issues {
        eprintln!("page {} {} {:?}", issue.page + 1, issue.kind(), issue.check);
    }
    Ok(!report.has_critical() && report.diagnostics.is_empty())
}
```

`book.preflight()?` uses the project's settings and 1.x rule scope.
Use `book.styles().print().transform(book.document())?` to load a custom
profile or an optional embedded press profile. A caller may also supply
its own transform. Without one, profile-dependent coverage and gamut
checks are unavailable. Inspect diagnostics for unresolved files.
Use `image` and `svg_inks` to supply decoder metadata and names of
placed inks, or disable file inspection with `read_files: false`.
`report.images` includes the effective resolution for each placement
even when the document disables preflight warnings.
For each `(transform, image)` in `page.image_placements()`, use
`transform.bounds(image.bounds)` to draw the inspection outline on
the physical sheet. A quarter turn exchanges the dimensions of that
outline and preserves the print resolution along both image axes.

### Positioned resources

The flow slot, the object's local layout box and its visible rectangle
can all differ. For a narrowed or turned table use `fragment.page_bounds()`
for the frame and `fragment.transform.bounds(cell.bounds)` for a cell.
The same transform applies to its text and images. A rotated float
can occupy a separate sheet. An upright illustration in vertical text
keeps its own horizontal lines. The display list already applies the
transform to the group. Applying it again would turn the object twice.

A figure can ask for its place. `placement.pin` names a page after the
citation, an edge and a column. `placement.citingPage`, or
`layout.floatsAtCitingPage` for all of them, lets it open the page that
names it. `layout.footFloatRow` sets figures side by side at the foot,
`layout.alignFloatsAcrossColumns` sets those at one edge level, and
`layout.pullFloatsToCitation` sets a page tighter, or crops a picture
within its safe area, to keep a figure with its citation. A pin that
could not be followed is told as `floatPinMissed` and a crop as
`floatCropped`, with the reason in `Diagnostic::details`.
`layout.openerFloats: avoid` keeps every floated object off the page a
title opens.

Use `view.chapter_position_at(page, point)` for a position in the
chapter. An inline resource points to the start of its reference.
Floating objects have no such insertion point at the hit location.
For a caption, cell or note written in the catalog, use
`view.resource_caret_at(page, point)`. It returns an offset in the
resource field. A generated number can be visible without providing
an insertion point.

A `:::figure` can supply words in Markdown. Inspect
`chapter.figure_words("map")` for the first group in the chapter or
`block.figure` for both the authored and the displayed words. The
first group wins as a whole, even when it omits a field. Omission
inherits the catalog value. An explicit empty string clears the field.
`document.block_resource(block)` applies these words without changing
the manifest, the image or its anchors.

Use `view.figure_source(fragment, ResourceField::Caption)` to locate
the supplying Markdown. A verbatim field uses ordinary chapter carets,
hits and selections, including in other placements of the same words.
An expression expanded during parsing exposes its source as a unit.
The catalog caret APIs exclude overridden fields so a click cannot
accidentally edit another edition's caption. Edit the supplying range
with `Session::edit`. The new snapshot resolves all affected placements.

### Logical reading order

`view.reading_order()` borrows the items in source order. Each item
retains a block address and its first physical fragment. Repeated parts
of a paragraph appear once. `item.text` exposes the resolved characters
before line breaks. Iterate `text.runs()` for borrowed UTF-8 substrings
beside their semantic spans and UTF-16 ranges. The fragment exposes a
caption, and table cells retain text before wrapping. Explicit anchors
and automatic illustrations can share the source of a paragraph.

### Following a reference

Use `view.reference_target(key)` for its title, number, label and
owning block. Use `reference_location` for the first placed fragment
or `reference_page` to borrow the page itself. Both accept the same
keys as `reference_target`, including an optional leading `#` and
typed aliases such as `fig:map`. Exact keys take priority. Addresses
are local to the current snapshot.

~~~rust
use postext_engine::{Snapshot, vdt::Location};

fn jump_to_map(view: &Snapshot) -> Option<(Location, &str)> {
    let at = view.reference_location("fig:map")?;
    let page = view.page(at.page)?;
    Some((at, &page.label))
}
~~~

A citation, two figures and an anchor can share a block. Choose the
object by its named placement. The first declared placement takes
precedence over a citation. A resource with no placement can have
a number without a page. Text anchors identify the start of their
owning block. To select a particular word, use its source range.

The number printed inside the reference is independent of the page
label. A resource accepts the short label, `style=full` or
`style=number`. Page styles fall back to the short label on
resources and still request a folio for headings and text anchors.
An explicit `text` overrides the label.

### Placed resource text and table geometry

A figure, a table and its citation can share a chapter address. A
caption, resource note or cell has its own UTF-16 coordinate system.
Use `ReadingItem::line_text` to obtain the matching semantic spans
for a placed line. `Cell::content` holds the logical string. A plain
cell needs no separate map. A rich cell shares its attributed value
and maps marks, links and replacement objects to the authored field.
The generated prefix of a caption has no editable source length.

```rust
use postext_engine::{Snapshot, vdt::{LineRole, TableRules}};

fn table_content(view: &Snapshot) {
    for page in view.pages() {
        for table in page.tables() {
            if let TableRules::Booktabs(strokes) = &table.rules {
                for stroke in strokes.iter() {
                    assert!(stroke.height > 0.0);
                }
            }
            for cell in table.cells.iter() {
                if let Some(image) = &cell.image {
                    println!("{} {:?}", image.id, image.bounds);
                }
            }
        }
    }
    for item in view.reading_order() {
        for line in item.first.lines.iter() {
            if let LineRole::Cell(row, column) = line.role {
                if let Some(text) = item.line_text(line.role) {
                    let source = text.original_range(line.line.plain.clone());
                    println!("{row} {column} {source:?}");
                }
            }
        }
    }
}
```

The page-space image box is already aligned and cropped. The display
list identifies its owning cell with `Owner::CellImage`. The table's
primary cells appear once in row order, including cells spanning
several rows or columns. `LineRole::ResourceNote` follows a caption
or the object itself, independent of footnote numbering.

### Static HTML and EPUB 3

All four formats take a snapshot, including its language, fonts, original
blocks, resolved references and physical page labels. The default
`publication` feature is sufficient. There is no JavaScript step.

```rust
use postext_engine::{CancellationToken, ExportOptions, Format, Metadata, Result, Snapshot};

fn distribute(view: &Snapshot, cancel: &CancellationToken) -> Result<Vec<u8>> {
    let options = ExportOptions {
        metadata: Metadata {
            title: "Lighthouse log".into(),
            creators: vec!["A. Writer".into()],
            language: "en".into(),
            modified: "2026-04-02T09:30:00Z".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let book = view.export_with(Format::Epub, &options, cancel, |_| {})?;
    for finding in book.diagnostics {
        eprintln!("{}", finding.message);
    }
    Ok(book.bytes)
}
```

| Format | Reading model |
| --- | --- |
| `Format::Epub` | Reflowable XHTML per chapter, embedded styles, navigation and NCX |
| `Format::EpubFixed` | One XHTML viewport and SVG image per page, including parity blanks |
| `Format::HtmlReflowable` | One responsive semantic document with inline resources |
| `Format::Html` | One document with fixed SVG pages and a separate selectable reading layer |

Supply an explicit UTC timestamp when publishing. An unset modification
time becomes `1970-01-01T00:00:00Z` so replay never consults the clock.
The identifier falls back to the same deterministic UUID v5 algorithm
used by the EPUB package. The optional cover accepts encoded image bytes.

The flowing formats use paragraph text before hyphenation. They include
only used fonts marked redistributable with suitable embedding rights.
Set `embed_fonts: false` to rely on the reader's fonts. Review
`font-withheld` and `missing-alt` diagnostics. Generated numbers are never
used as alternative descriptions. Standalone SVG assets must be static
and self-contained. Active SVG, external references and DTDs can cause a
structured error. Page artwork uses positioned glyph outlines and obeys
outline embedding policy. The words of a drawing are outlines too. A line
of a diagram with a character that no face of the book has stays as text,
for a face of the reader. In a fixed EPUB, upright Chinese and Japanese
letters are text in subsets of the book's fonts instead, if the fonts are
redistributable and may be subset. Arabic and other letters from right to
left are glyphs of such a font as the engine shaped them, under private
codes that styles take from an attribute. No program finds these codes in
the text of the page. A program without `::before` would show no letters:
Kindle and readers based on old Adobe software. An export with
`kindle_panel_view` keeps the outlines of these letters. So does a book with
any of these settings, which only that store needs: `epubGeneration.images.convertWebp`; a fee of the store in
`epubGeneration.delivery` (`marketplace`, `ratePerMb`, `royaltyRate`,
`vatRate` or `listPrices`); or a print version with a `kdp-` binding. Any
other book that uses the codes says so in the `epub.lettersInStyles` note.
`embed_fonts: false` always keeps outlines. A separate layer carries logical
text, tables, page breaks, reading order, notes and hyperlinks. The HTML output does
not include the interactive TypeScript viewer. See the [comparison and
remaining gaps](../../migration/CONFORMANCE.md#reading-formats).

In reflowable HTML and EPUB, the first heading of each chapter is
an `h1`. A later heading may increase the preceding rank by at most
one. For instance, source levels 2, 5, 5, 1 give reading ranks
1, 2, 3, 1. The source level still determines typography. A named
style can override that appearance. Light title ink intended for a
dark print surface can change on the plain reading background.
Use `Role::Heading(level)` on the original fragment to inspect the
authored level. The print VDT remains unchanged.

The reading table of contents follows the source levels across
chapters, to at least level three or the deepest configured
`toc.levels` entry. A named heading style with `toc: false` can
exclude an entry without removing its heading from the text. An
empty reading index links to the start of the book. Follow the
published links to resolve destinations. CSS class names and
generated IDs are internal to the exported publication.
See the [outline comparison](../../migration/CONFORMANCE.md#comparing-authored-and-exported-heading-levels-2639).

### Assessment, numbering and the character grid

`snapshot.exercises().chapter(0)` borrows the ordered assessment records.
Use `exercises::Exercises::read` for a standalone parsed chapter without
opening fonts. `Exercise::source` returns the complete original range.
`Exercise::check` accepts a typed `Answer` and returns a `Verdict` without
storing attempts. Open answers need human review. `Exercise::points`
counts automatically graded answers. Grids store logical cells in row
order and geometric measurements in points.

These are authoring structures. They retain solutions and accepted
spellings. At a publication boundary, call `Exercise::interchange` with
the resolved `digital.answers` policy, or request `AnswerPolicy::Omit`
explicitly. Omission suppresses answers, correctness arrays and worked
solutions, even when a teacher edition was requested. Do not serve raw
project sources or an author snapshot to a learner as a substitute.

`format_numeral` implements the named counter series. `Styles::grid` is
present when `cjk.grid.enabled` is true. It exposes the actual counts,
requested counts that exceeded the available area and the physical
rectangle of any individual character. The native page margins and
gutter already incorporate the grid.

Use `snapshot.fields(block_id)` to locate the controls of a single
exercise in the current revision. A returned `Field` borrows the logical
slot and carries its page, fragment and physical bounds. `field_at`
performs the reverse query. Slot and option identifiers differ for
multiple choice. A word-search field covers the board. A grid or writing
area is also a native table whose `answer` identifies its owning exercise.
The display list includes guides and text independently of the reader.

Graded cell queries are exact for the stored grid. Binary marker and
inline multiple-choice hit zones currently divide a shared marker or
blank into equal portions. Repeated bank and category labels, nonstandard
teacher layouts and mixed vertical exercises need further visual coverage.
Resolve controls against the same snapshot used to draw the page.

### Learning packages

Enable `course` for the SCORM publisher. A normal in-memory export needs
only `snapshot.export(Format::Scorm)?`. For version 1.2, fixed pages or
a custom organization, build `ExportOptions` and set `course.version`,
`course.layout`, `course.items` and optionally `course.passing_score`.
The default uses SCORM 2004, one reflowable unit per chapter and the
book's scoring policy. Percentages are in 0–100 units.

`snapshot.course_outline()` borrows no GUI state. `Topic::unit` makes
one launchable item. `Topic::select` takes the selected topic ids and
keeps parent groups for partial selections. Ranges count UTF-16 from
the beginning of the original chapter. A fixed lesson includes all of
each touched page, including adjacent unselected content on that page.
Use reflowable units when sharing a restricted selection. An exercise's
opening fence determines which lesson owns its score. Each unit gets
independent response storage. Use a distinct publication identifier
when saved answers must not carry over to another edition.

The exported player, localized words and validation schemas are pinned
assets. Playback runs in a learner's browser or LMS. Packaging runs
entirely in Rust. See [course validation](../../migration/CONFORMANCE.md#course-packages)
for the scope of the comparison and remaining tests.

### Review a retained edition

```rust
use postext_engine::{CancellationToken, Snapshot, quality::ReviewOptions};

fn review(book: &Snapshot) -> postext_engine::Result<()> {
    let stop = CancellationToken::new();
    let review = book.review_with(&ReviewOptions::default(), &stop)?;
    for issue in &review.references {
        if let Some(target) = book.reference_target(&issue.id) {
            let places = book.locations(target.block);
            println!("{:?} links to {:?}", issue.source, places);
        }
    }
    for issue in &review.contrast.issues {
        println!("{:?} on page {}", issue.problem, issue.pair.page + 1);
    }
    for fallback in book.face_substitutions() {
        let face = book.fonts().get(fallback.resolved).unwrap();
        println!("{} requested, {} selected", fallback.weight, face.descriptor().weight);
    }
    Ok(())
}
```

`review` combines the edition's preflight policy, contrast inventory,
reference labels and reading-order checks. `content_notices` and
`face_substitutions` are available separately to consumers that only
request composition. For continuous editing, query just the needed
check. Its cancellable form discards partial findings. Coordinates in
`ContrastPair::rect` are physical page pixels. Source ranges carry
original UTF-8 bytes and UTF-16 code units. Colors have full-precision
ratios for testing. A color pair can be accepted by an authored rule,
and remains in the report. Image backgrounds without an opaque overlay
increment `unknown_backgrounds`. Include these areas in a visual proof.

Use `Snapshot::markup_notices()` to find unknown fences and apparent
embeds that print as ordinary prose. The cancellable variant is
`markup_notices_with(&token)`. Both walk the retained paragraph sources
on request. The result gives a `MarkupKind`, the name without colons,
the trimmed line in chapter UTF-8 bytes and UTF-16 units, and a
zero-based page when placed. A split paragraph can return different
pages for two notices. A bare `::figure` is prose. A bare `::resource`
merits review. Neither creates a media reference.

Call `Snapshot::media_notices_with` for video addresses, missing
posters, ignored turns, empty captions and moved objects. It inspects
the retained revision without reading the media. A notice identifies
the resource and exposes the original source in both encodings.
Source checks use the first mention in each chapter. An unplaced
mention can have no page. For a move, `page` identifies the sheet
with the vacated column and the payload gives its unused depth in pixels and
millimetres. Use `reference_location` to find the image itself. The
empty captions also appear in `content_notices`. When you need
both, use `Snapshot::resource_review_with`. Its `conversions` list
contains the Markdown conversions. The `media` list includes each
empty label once, along with first uses and moves. A complete review
and a local edit have separate costs.

The two earlier layout codes `rotateIgnoredVertical` and
`resourceMoved` remain available in `diagnostics` on the original
vertical layout path. Their page and source follow the same rules as
the typed review. Use the typed review to show media findings in an
application. Suppress those two codes when displaying the diagnostic
slice alongside it.

For screen-only documents the default review needs no ICC profile.
For print choose the `press-profiles` feature or provide a project
profile or an explicit `OutputTransform`. A missing required transform
is a resource error. Reports describe the geometry and semantic content
the current engine actually placed. They do not certify a PDF or EPUB
against a standard. Use an independent validator on the exported file.
## Inspecting a framed passage

Use `Document::resolved_styles` to inspect the effective declarations
before shaping a paragraph. A frame's named style and a nested
`:::callout` both follow the parent chain. Parent names and IDs
do not flow into a child. An override can replace one side of the
padding, one color or a whole array of tab stops. The stored document
retains the original declarations for editing or saving.

```rust
use postext_engine::Styles;
use serde_json::json;

let config = json!({"calloutStyles":[
    {"id":"river","padding":{"left":{"value":15,"unit":"px"}}},
    {"id":"pond","extends":"river","keepTogether":false},
    {"id":"bank","extends":"rivers"}
]});
let styles = Styles::resolve(&config, "en")?;
let pond = &styles.settings["calloutStyles"][1];
assert_eq!(pond["padding"]["left"]["value"], 15);
assert_eq!(config["calloutStyles"][1]["extends"], "river");
let warning = &styles.callout_issues()[0];
assert_eq!(warning.path, "/calloutStyles/2/extends");
assert_eq!(warning.suggestion.as_deref(), Some("river"));
# Ok::<(), postext_engine::Error>(())
```

An unknown parent ends the chain at the last available style.
A chain that enters a cycle keeps only its own declarations.
Composition reports missing parents and cycles as warnings.
The expansion budget for copied fields is 268,435,456 units. It charges
72 units per value, 24 per key and the UTF-8 bytes of keys and strings.
These weights are independent of pointer size. Excess expansion returns
`Error::Limit("inherited callout styles")`. This check is separate
from the compressed and decoded input budgets.

### Follow the contents of a split box

Use `book.locations(id)` and `book.fragment(location)` to
visit successive pieces. `fragment.first_line == 0` identifies
the beginning and `fragment.last` the end. On a callout the
cursor counts rows through nested boxes. Treat it as a position
within that layout. For editable source use the text child's
own line and source, or `book.callout_source` for an authored
title. Opening, editing or measuring can change the cuts.

On each page, `callout.children` covers all descendants in
that piece. Filter by `child.parent == Some(location.fragment)`
for the immediate children. A cut through an inner box closes
and reopens all enclosing frames. The inner box applies its
own line minima. A kept child taller than a column can split
until its remainder fits a complete column. Its parent may
then be too tall even on an empty page.

### Check a callout that exceeds its column

When no legal cut fits on an empty column, the last frame can
extend beyond the available space. This can leave text outside
the printable area. Resolve `calloutOverflow` before publishing.
The diagnostic covers the full callout source and identifies the
page that contains the excess. For that diagnostic index,
`book.diagnostic_callout(index)` gives a `vdt::CalloutOverflow`.
Its `column` is zero-based. Its `overflow_px` is measured before
the following text snaps to the grid. Other indices return `None`.
After an edit read the index and its geometry on the new snapshot.

This replaces the generic `frame-overflow` warning for a callout
in running text. Check that code as well for composed pages and
other objects. To check a converted Markdown resource or a caption
that prints only its number, query `book.content_notices()`.

### Resolve a footnote request

Read `book.styles().settings["footnotes"]` for the effective
settings. The original request stays in `book.document().config()`.
A request for `spread` on a horizontal page falls back to
`column` and defaults to per-page numbering. An explicit valid
numbering scope still wins. Check
`book.styles().footnote_placement_issue()` for the written value,
path and replacement. The diagnostic stream also carries
`unknownConfigValue` once. In vertical writing the default scope
for a spread is the facing pair. Use `vertical-rl` with 1.x.
The native engine also accepts `vertical-lr`.

A short decimal call can take one upright cell in a vertical
line even when it follows Latin text. The cell uses the size
of the call, including superscript reduction. The resolved
`cjk.uprightDigits` limit can be 0 (off), 2, 3 or 4. A supplied
value of 1 resolves to the default 2.

### Inspect a column group

With local column flow enabled, a `:::columns` passage occupies a
transparent frame in a page column. `fragment.column_group()` gives
the group on that frame. A group inside a callout shares its
enclosing frame. Traverse `frame.groups` on each `fragment.callout`
to include both forms. The surrounding page still owns the
fragments, including each child's text, images and source mapping.

```rust
use postext_engine::Snapshot;

fn inspect(book: &Snapshot) {
    for page in book.pages() {
        for fragment in page.fragments.iter() {
            let Some(frame) = &fragment.callout else { continue };
            for group in frame.groups.iter() {
                let source = book.column_source(group);
                for slot in &group.columns {
                    let children = &page.fragments[slot.children.clone()];
                    println!("{source:?}, {:?}, {} fragments", slot.bounds, children.len());
                }
            }
        }
    }
}
```

Slots follow flow order. Their half-open ranges can be empty in
a continued parallel group. `group.parallel` distinguishes streams
with author-specified breaks from a single stream redistributed
over the available slots. `group.continued` identifies subsequent
pieces. `frame.column_rules()` yields divider rectangles and inks.
Use the fragment transform as for other frame geometry.

`book.source(group.block)` addresses the opening fence.
`book.column_source(group)` extends through the closing fence when
available. Resolve both on the snapshot that owns the group.
`book.column_notices()` returns unknown flow values and slots
narrower than six body em units. The former can be reported even
with `flowColumns` disabled. Use `column_notices_with` for cancellation.
The main page columns stay active in either mode.

The prerelease `vdt::Callout` now includes `groups`. For consumers
constructing a literal with no internal columns, set `groups` to
`Default::default()`.

### Query an authored callout field

A callout has a normal source address. `Fragment::bounds` covers
the space reserved for this piece. `Callout::backing` is the painted
box, `body` is its inner rectangle and `label` holds the positioned
tab, line and optional rule. These are local rectangles. Apply
`Fragment::transform` once. The outside part of a tab contributes
to flow on the first piece. Repeated headings occupy their own
space on later pages. The whitespace needed by the next paragraph
to rejoin a baseline grid stays outside the frame.

Use `Page::positioned_lines` for an iterator of identifiers and
borrowed lines. `Fragment::positioned_line` addresses the existing
body or caption lines, followed by any title lines and the label.
`Fragment::lines` and `Page::lines` retain their previous scope.
Index `page.fragments` with `frame.children.clone()` to visit its
descendants. Direct children identify their enclosing fragment with
`parent`. An item in `reading_order()` uses the parent's source
address so a page break never duplicates the title or the paragraph.

```rust
use postext_engine::{Snapshot, vdt::LineRole};

fn locate_fields(view: &Snapshot, page: usize) {
    let Some(sheet) = view.page(page) else { return };
    for (id, placed) in sheet.positioned_lines() {
        if matches!(placed.role, LineRole::CalloutLabel | LineRole::CalloutTitle) {
            let frame = view.fragment(id.location).unwrap();
            let declared = view.callout_source(frame, placed.role);
            let editable = view.line_range(id);
            let bounds = frame.transform.bounds(placed.advance_bounds());
            println!("{:?} {:?} {:?}", declared, editable, bounds);
        }
    }
}
```

`callout_source` identifies the attribute as written, excluding its
delimiters. A generated number can share a title with an authored
note. Its declaration remains discoverable while `line_range`
returns `None`. A continued or style-supplied title has no editable
owner. Hit testing on an authored field now returns `Target::Text`
with the field's caret. Generated titles remain auxiliary. Each
selection uses the current chapter's byte and UTF-16 offsets,
including when edits precede a reused fragment. Match the preview
`Callout` struct with `..` to allow for additional frame metadata.

A run-in belongs to the first ordinary paragraph or quote. When
another kind of block comes first, look for a separate paragraph
with `GeneratedKind::Statement` in `reading_order()`. Its
`Generated::before` is true. Its `block` is the next source
block, even the closing delimiter of an empty frame. Use
`fragment_source` or `line_source` to obtain the insertion point.
The range is empty. A hit returns `Target::Auxiliary` and grants
no right to edit the following block. The subsequent list item,
if present, keeps its own marker and editable text. Use
`interchange_index` when comparing these two paragraphs to 1.x.

The page column sequence keeps each band in reading order. An entry
with `spanning` ends the current band. Text after it begins a new band.
A page-spanning opener can leave zero-depth frames in the first band.
Callers should use `fragment.column` and `column.fragments` instead
of assuming a fixed number of frames per page.

## Manuscripts, math and embossed editions

A `Document` can be read logically before selecting any faces. With the
`publication` feature, `document.manuscript()?` creates a borrowed edition
with shared parsed chapters and an outline. `snapshot.manuscript()` reuses
the immutable chapters of a composed revision. Chapter blocks retain their
source positions. Use `manuscript_with` and `export_with` for progress and
cooperative cancellation. `Format::supports_manuscript()` identifies the
outputs that can be requested directly from this stage.

```rust
use postext_engine::{Document, ExportOptions, Result};
use postext_engine::publication::braille::{Code, Grade};

fn emboss(source: &str) -> Result<(Vec<u8>, String)> {
    let document = Document::markdown(source);
    let manuscript = document.manuscript()?;
    let mut options = ExportOptions::default();
    options.braille.code = Some(Code::Ueb);
    options.braille.grade = Some(Grade::Contracted);
    options.braille.cells_per_line = Some(32);
    options.metadata.date = "2026-03-01".into();
    let edition = manuscript.braille(&options)?;
    for issue in &edition.diagnostics {
        eprintln!("{} {}", issue.code, issue.message);
    }
    Ok((edition.to_brf()?, edition.to_pef(&options)?))
}
```

For one output, `manuscript.export(Format::Brf)` or
`manuscript.export(Format::Pef)` returns bytes and diagnostics. Date and
identifier overrides are explicit. The encoders never read the clock.
Embosser pages include a final number row. BRF uses CR LF and a final form
feed per page. PEF preserves six-dot Unicode rows and duplex settings.
Only the supported UEB standing-alone wordsigns are contracted. Spanish
and French use uncontracted text. Requesting grade 2 in these codes issues
a warning. Citations have the labels of the printed page, with a raised
number between parentheses, and the list of works stands where the print
sets it. Check the diagnostics and arrange transcriber review before
distributing an accessible edition.

The `math` module is also available without publication features.
`Formula::parse(tex, display)` checks a bounded expression and returns a
native, read-only presentation tree supporting individual child, text and
attribute queries. `mathml()` and `prefixed_mathml()` retain the original
source. `labels()` contains explicit equation tags. No global equation
label registry is shared between documents. `unsupported()` identifies
non-Core MathML elements. `Formula::inspect` can additionally preserve
unrecognised commands as inert text. Surface `unknown_macros()` to the
reader when using it. A command that the formula itself defines with
`\newcommand` or `\def` is expanded within that formula only. For edition
settings, call `math::Macros::from_settings` with the
`math.macros` object and `expand(tex)` before parsing. Page composition
already does this. Substitutions run for up to 16 passes and have no
network, file, process or host access. The parser accepts up to 65,536 input bytes and a
bounded amount of recursive work. It covers the packages of 1.x: the
AMS environments and signs, `mathtools`, `braket`, colors,
boxes, `\ce` and `\pu`, and the proof trees of `bussproofs`, up to 21
inferences one above another, or about 18 with labels. A higher tree keeps
its source. Word receives a proof tree as nested
matrices. Nemeth refuses it, because it has no form for its lines.

`braille::nemeth(&formula)` emits cells for an expression without literary
switches. The book writer adds UEB switches and caches repeated formulas
for that edition. It uses strict parsing. An unsupported expression falls
back to the complete TeX source with `braille.mathFallback`. A second
warning can identify omitted or substituted characters in literary text.
The [differential results](../../migration/CONFORMANCE.md) distinguish
tree inspection, expression transcription and the stricter book output.

### Native bibliographic records

`citations::parse_bibtex` reads a string into ordered CSL-JSON records
and recovery diagnostics with UTF-16 positions. `citations::normalize`
normalizes a single JSON or YAML record. Keep the parsed chapters and pass
references to them to `citations::References::from_chapters` for front
matter, bibliography blocks and `nocite`. A duplicate key keeps its first
definition. The collection exposes `items()`, `get(key)`, `nocite()` and
`diagnostics()`. The readers work without the publication feature.

### Measure and draw one formula in memory

```rust
use postext_engine::math::{Formula, MathOptions};

let source = Formula::parse(r"\frac{x^2+y^2}{1-x}", false)?;
let layout = source.layout(MathOptions {
    em: 16.0,
    line_height: Some(20.0),
    measure: None,
})?;
assert!(layout.height() <= 20.0 + 1e-8);
let mut total = 0;
layout.paths(|_fill, elements| {
    // Send this compound path to a painter using nonzero winding.
    total += elements.len();
});
assert!(total > 0);
assert_eq!(layout.fallback_text().count(), 0);
# Ok::<(), postext_engine::Error>(())
```

`width`, `ascent` and `depth` are occupied pixels. To place the
drawing at baseline `y`, subtract the view box origin, scale both
axes by `width / view_box.width` for a nonzero view width, then add
`(x, y - ascent)`. Independently rounded dimensions may give the ink a
slightly different height from the occupied rectangle. Most formulas use TeX design units. A tagged
display has a pixel view box and moves its number with the available
measure. The line cap is already reflected in the occupied rectangle.
Keep the source for review and accessibility. An outline alone cannot
substitute for the MathML or a reading order.

The immutable layout retains glyph handles and transforms. Clones
share the ink. The outline buffer borrowed by the callback is valid
for one path. A scalar outside the packaged alphabet appears in
`fallback_text()` with its position, size, variant and color. Give it
a local face or report the missing character. These text records are
separate from `paths()`. Tags on distinct rows follow their individual
baselines, including unnumbered rows in between. See the
[font notices](data/tex/NOTICE) for the data included in the library.

### Query and draw equations in a composed page

```rust
use postext_engine::{Command, Document, Engine, Page, Result};

fn inspect(engine: &Engine) -> Result<()> {
    // Use an engine with the edition's text fonts registered.
    let doc = Document::markdown("Given $x$, find its square.\n\n$$x^2$$");
    let view = engine.compose(&doc)?;
    let mut count = 0;
    for (_, line) in view.pages().flat_map(Page::lines) {
        for run in line.line.runs.iter() {
            if let Some(eq) = &run.equation {
                assert!(eq.error.is_none());
                assert!(eq.layout.width > 0.0);
                count += 1;
            }
        }
    }
    assert_eq!(count, 2);
    for command in &view.display_list(0)?.commands {
        if let Command::Equation(ink) = command {
            let bounds = ink.transform.bounds(ink.equation.layout.view_box);
            assert!(bounds.height > 0.0);
            ink.visit(|color, part| {
                // Send each path or positioned glyph to the backend in order.
                let _ = (color, part, ink.transform);
                Ok::<_, postext_engine::Error>(())
            })?;
        }
    }
    Ok(())
}
# Ok::<(), postext_engine::Error>(())
```

A run shares its `Equation` with the display list. A marked object is
one wrap and caret unit. The source span includes the delimiters. Display
lines expose no ordinary text. Use `equation.formula` for the expression
and keep the document for its original spelling. With `math.enabled`
set to false, the delimiters and content remain selectable text.

`EquationInk::visit` borrows paths and fallback glyphs in paint order.
Apply the command's transform once and observe the active clip. Path-only
consumers can call `paths` with a `GlyphCache` from the same font registry.
Call `check_embedding` before distributing those outlines. A wide display
can occupy the entire column and still have wider intrinsic ink. Preserve
the clip when rendering a region. A recoverable parse error is reported
on the equation and in the snapshot diagnostics.

### Numbered formulas and statements

Use `math::numbering::Numbering::from_chapters` with parsed chapters and
resolved styles. An existing counter state can continue with `advance`.
Each named target carries its block, kind, bare number and display label.
`tagged` returns changed TeX, `resolve` substitutes references and
`unlabelled` prepares semantic math. None mutates authored Markdown.
The print layout projects these destinations into `reference_target` and
the page index. A number shared by several labels advances its series once.

### Scholarly interchange

The `publication` feature includes JATS Publishing, Archiving and Authoring
1.3 and 1.4, BITS 2.1 and 2.2, and local Crossref 5.3.1 issue metadata.
Start with a `Document` for a logical edition. A `Snapshot` exposes the
same `manuscript()` without another parse. Neither the XML writers nor the
structural checks require print fonts.

```rust
use postext_engine::{CancellationToken, Document, ExportOptions, Format};
use postext_engine::publication::scholarly::{Package, Profile};

fn deliver(book: &Document) -> postext_engine::Result<Vec<u8>> {
    let source = book.manuscript()?;
    let mut options = ExportOptions::default();
    options.scholarly.profile = Profile::Pmc;
    options.scholarly.reference_style =
        postext_engine::publication::scholarly::ReferenceStyle::Configured;
    options.scholarly.asset_dir = "figures".into();
    let result = source.scholarly(Format::Jats, &options)?;
    for issue in &result.findings {
        eprintln!("{} {:?} {}", issue.code, issue.path, issue.message);
    }
    result.package(Package::Meca, "paper", None, options.max_bytes,
                   &CancellationToken::new())
}
```

`Format::Bits` uses the same article body and asset writer. Each record
owns the XML, ordered resource IDs and companion files, normalized metadata,
references, abstract paragraphs and findings. An ordinary `export` returns
the main bytes and `files`. Use `scholarly_with` for progress, cancellation
and the richer record. Keep the companion paths relative to the XML.
A ZIP preserves those paths, a PMC package flattens them and rewrites
links, and MECA adds a manifest and a `content` directory. Pass optional
PDF bytes as the third argument to `package`. Path collisions are errors.

Use `scholarly::check(xml, profile)` for offline structural checks. Review
warnings about incomplete metadata, absent graphics, unsupported formulas
and unresolved references. These checks cover selected PMC and SciELO
rules. They cannot certify DTD validity or acceptance by a publisher.
For a local DOI deposit, pair each JATS record with its landing page URL
and supply `scholarly::Deposit` to `scholarly::crossref_deposit`.
The caller supplies the UTC timestamp. The writer never submits the result.

Original figure bytes are the default. The optional `raster` feature enables
PNG and RGB TIFF conversion for supported assets. A graphic that cannot be
drawn retains its original data and reports `figureFormatKept`. Pixel and
byte limits remain hard errors. Embedded country names in `data/regions.tsv`
derive from ICU 78.3 and CLDR 48.0 for the supported locales. See the
[Unicode license](data/UNICODE_LICENSE.txt) and the reproducible
[region table check](../../migration/regions.mjs).

### Native citations

The `csl` feature works on its own and is included by `publication`.
The built-in catalog is local and lazy. Each `Processor` can be reused
across documents. Each call computes a new edition's numbering, name
disambiguation, note state and selection without modifying the source.

```rust
use postext_engine::{CancellationToken, Document, Result};
use postext_engine::citations::csl::{Context, Processor};

fn formatted(markdown: &str) -> Result<Vec<String>> {
    let source = Document::markdown(markdown);
    let chapter = source.parse(0)?;
    let input = Context::from_chapters([&chapter])?;
    let style = Processor::new("apa", "es-ES")?;
    let out = input.format(&style, false, &CancellationToken::new())?;
    for (address, marker) in input.occurrences().iter().zip(&out.citations) {
        println!("{:?} {} {}", address.block, address.span, marker.plain());
    }
    Ok(out.bibliography.entries.iter().map(|e| e.body.plain()).collect())
}
```

Use `Cluster::parse` with a single Pandoc citation or construct the items
directly. `Processor::process` accepts borrowed CSL-JSON records, clusters
and an optional bibliography selection. `Rich::runs` yields plain text,
emphasis, superscripts and links for direct rendering. `Rich::html` and
`Entry::html` are interchange helpers. Check `unresolved` and `empty_forms`
before accepting an edition. The catalog is discoverable via `styles()`,
`locales()` and `pick_locale()`. Pass an independent XML style in place of
its identifier for custom formatting. See [coverage and limitations](../../migration/CONFORMANCE.md#native-csl-and-book-extraction).
Ship `citations::csl::notices()?` and `citations::csl::CLDR_LICENSE` with
redistributed copies of the associated data.

With `publication`, use `document.manuscript()?.citations()?` to interpret
the edition's own settings. Hold the manuscript while borrowing the result.

```rust
use postext_engine::{Document, Result};

fn reference_text(doc: &Document, id: &str) -> Result<Option<String>> {
    let source = doc.manuscript()?;
    let citations = source.citations()?;
    Ok(citations.entry(id).map(|entry| entry.body.plain()))
}
```

`Edition::marker(block, span)` addresses an occurrence by the original
source span. `Edition::caption(id, "caption", span)` also accepts `"note"`
for the note of a resource. `Edition::section` exposes the local list
when chapter numbering is active. The edition retains the normalized
metadata if the presentation policy hides a DOI. Cancellation and errors
never populate the manuscript cache.

For JATS and BITS set `options.scholarly.reference_style` to
`ReferenceStyle::Configured` to reuse that edition. `ReferenceStyle::Numbered`
preserves the original native library default. The native CLI selects
`Configured` by default. In scholarly XML the title of the reference list
comes from the article language or an explicit book heading. Use
`Edition::title` for the separate page-layout bibliography title.

### Citations in the composed book

With `csl` enabled the snapshot and its manuscript share the resolved
edition. Use `Snapshot::citations` to inspect it when present. Layout
consumes the resolved spans directly, including names, links, note calls
and scoped reference lists. A generated heading, entry or citation note
has a `Fragment::generated` descriptor. Its `GeneratedKind` distinguishes
these cases, and its ordinal identifies that expansion within the revision.
Retain the source `BlockId` and source range for edits. An ordinal can
change when an earlier list changes.

Iterate `Snapshot::reading_order()` for text in logical order, including
generated items. Use `Snapshot::fragment_source` and `Snapshot::line_source`
for the original address. Generated text maps to its insertion or citation
range. Use `Snapshot::interchange_index` only for comparison with the
expanded 1.x content sequence.

### Physical sheets

Coordinates are in unscaled document pixels with the origin at the top
left of the physical sheet. `page.bounds` includes registration space.
`page.trim` is the finished size and `page.bleed` bounds the artwork.
All three agree when cut lines are disabled. The text measure is fixed
by the trim width and margins. Hit testing already includes the offset
and needs no second translation. `Page::crop_marks()` traverses the
eight corner marks followed by each cover fold's pair. Display lists
separate `Owner::Bleed` clipping from `Owner::Registration` painting, so
a press backend can use all plates without changing the configured screen
appearance. The session page projection exposes `trim`, `bleed` and
`cropMarks` on request.

### Exporting PDF from a retained revision

Set the publication language in the editorial configuration, a chapter's
`lang` front matter or the served edition, in descending priority.
The catalogue and tagged XMP share the same language. A paragraph
inherits that language unless it declares a local change. Dictionary
selection alone does not change the spoken language in the structure tree.

Enable `pdf` for in-memory PDF. Add `pdf-variations` when instantiating
variable faces, `raster` for decoded media and `press-profiles` to use
the built-in ICC catalog. Text-only PDF builds use neither the image
stack nor a system graphics API. The example uses the standalone workspace
crate. In the packaged SDK use `postext::engine` in place of `postext_engine`.

```rust
use postext_engine::{CancellationToken, ExportOptions, Format, Snapshot};

fn publish(view: &Snapshot) -> postext_engine::Result<Vec<u8>> {
    let cancel = CancellationToken::new();
    let mut options = ExportOptions::default();
    options.metadata.modified = "2026-12-12T10:00:00Z".into();
    options.pdf.conformance = Some(vec!["pdfa-2u".into(), "pdfua-1".into()]);
    options.pdf.viewer_actions = Some(false);
    let publication = view.export_with(Format::Pdf, &options, &cancel, |_| {})?;
    for finding in publication.diagnostics {
        eprintln!("{} {}", finding.code, finding.message);
    }
    Ok(publication.bytes)
}
```

`pdfGeneration` controls archival and tagging requests. Per-export
overrides leave the snapshot untouched. An explicit empty conformance
list removes requested profiles. Add `accessible: false` to disable
optional tagging. `archive.onConflict = "error"` makes incompatible
requests fail. Review all warnings before distributing a publication.
For a series of proofs, give each publishing worker a reusable output
vector. Finish reading its bytes before starting the next export.
The method clears the old bytes, enforces the same output limit and
returns publication findings. On failure or cancellation the vector
is empty. An application that needs to keep the previous PDF should
use separate storage for that file.

```rust
use postext_engine::{CancellationToken, Document, Engine, ExportOptions, Result};

fn main() -> Result<()> {
    let engine = Engine::with_bundled_fonts()?;
    let token = CancellationToken::new();
    let options = ExportOptions::default();
    let mut buffer = Vec::new();
    for title in ["Spring", "Summer"] {
        let view = engine.compose(&Document::markdown(format!("# {title}\n\nField notes.")))?;
        let findings = view.export_pdf_into(&mut buffer, &options, &token, |_| {})?;
        assert!(buffer.starts_with(b"%PDF-"));
        println!("{} bytes, {} findings", buffer.len(), findings.len());
    }
    Ok(())
}
```

Use `print.standard` for PDF/X-4 or PDF/X-1a, `print.outputProfile` for
the press condition and `options.pdf.output_profile` to supply a matching
CMYK ICC buffer. Keep the condition name consistent with the bytes.
An embedded profile and a declared standard alone cannot establish
suitability for a printer. Cut marks use the `All` registration
colourant at full tint. The alternate for an sRGB PDF/A intent
runs from white to black in DeviceRGB. Press profiles, CMYK
archives and ordinary files keep the four-channel alternate.

All text uses registered project or caller faces. The writer emits CID
widths, ToUnicode and positioned text from the shaped runs. Interactive
fields may require an editable face. A restricted embedding license can
block export or force a read-only appearance. PDF can optionally contain
viewer actions for a fixed set of formatting and calculation operations.
The writer never executes them. PDF/A suppresses them, or rejects them
under the strict policy. Use `viewer_actions = Some(false)` for a
script-free interactive file. The `forms` API evaluates the same
expressions in process.

With the `raster` feature, the PDF backend writes supported SVG drawings
as reusable vector forms, including gradients, clipping, strokes and
transparency where the target permits it. It embeds selectable SVG text
when the registered glyphs and source order can be represented directly.
Check `pdfOutlinedSvgText` for text converted to outlines. Filters and
other unsupported effects use a bounded, whole-picture CPU render with
`pdfRasterizedSvg`. Strict opaque profiles can reject transparency.
No image or font is fetched from the host.

Advanced plate workflows, complex scripts inside
form fields, production preflight and human accessibility review need
independent qualification. The [coverage log](../../migration/CONFORMANCE.md#rust-pdf-writer)
lists actual files and validators. A validation tool is never started
by the library.

### Inspect an InDesign Markup package

With `publication`, an in-memory ZIP can be inspected one part at a
time. The directory validates the declared sizes up front. Reading a
member checks its expanded length and CRC through the end. A new
cancellation token can stop the next chunk or XML scan.

```rust
use postext_engine::{CancellationToken, publication::idml::{Error, Limits, Package}};

fn inspect_idml(input: &[u8], cancel: &CancellationToken) -> Result<(), Error> {
    let limits = Limits { max_part_bytes: 32 << 20, ..Limits::default() };
    let package = Package::open_with(input, limits, cancel)?;
    if let Some(part) = package.xml("designmap.xml", limits, cancel)? {
        for entry in part.root.named("Story") {
            if let Some(name) = entry.attr("src") {
                println!("{name} present={}", package.contains(name));
            }
        }
    }
    Ok(())
}
```

A missing part returns `None`. Check `Error::code` and `Error::part`
for malformed data or a path that would escape the archive. This step
does not fetch linked files. The XML tree retains namespace prefixes,
processing instructions inside story content, and the original order
of children. It recovers a readable prefix of interrupted text and
leaves undeclared references literal. External entities are never
expanded.

### Send a manuscript for editing in Word

The `publication` feature includes both flowing DOCX writers. They borrow
an edition's parsed chapters. No font registration, print layout,
filesystem, office installation or host callback is required. A snapshot
can also export its logical content via `Snapshot::export_with`.

```rust
use postext_engine::{CancellationToken, Document, ExportOptions, Format};

let document = Document::markdown("# Draft\n\nRead **this** first.[^a]\n\n[^a]: A note.");
let manuscript = document.manuscript()?;
let mut options = ExportOptions::default();
options.metadata.title = "Evening".into();
options.metadata.modified = "2026-12-12T10:00:00Z".into();
options.word.export_id = Some("review-23".into());
let token = CancellationToken::new();
let review = manuscript.export_with(Format::DocxSemantic, &options, &token, |_| {})?;
assert!(review.bytes.starts_with(b"PK"));

// Send the styled edition to a reader without the private source map.
options.word.include_source = false;
let copy = manuscript.export_with(Format::Docx, &options, &token, |_| {})?;
assert!(copy.bytes.starts_with(b"PK"));
# Ok::<(), postext_engine::Error>(())
```

`DocxSemantic` selects a neutral manuscript. `Docx` selects the
formatted book design. Both are editable and reflow in Word. The default
review package contains hidden bookmarks, a compressed copy of the
**original chapter text** (including nonprinting content), a UTF-16
source map and identifying properties. Circulate it only with people
who should have the source. Disabling the review map removes these
private parts. The visible content, headers, links, chapter destinations
and core document properties remain. This option is not a redaction
service.

The writer preserves hyperlinks, formatting, numbering, headings,
chapter sections, running text, footnotes and supported Office Math.
An implicit float follows its first citation. An explicit placement
elsewhere in the edition takes precedence. A resource set to `here`
requires an explicit block. The two logical designs export table
resources as native Word tables, including repeated header rows,
merged cells, captions, notes and resource-local cell targets.
The cells in a physical table are also available directly through
`Page::tables`. Hidden span placeholders do not create extra columns.
Inspect `Publication::diagnostics` before delivery. The current flow
writer retains pipe tables as editable Markdown, matching the original
source review convention. Complex resources and unsupported constructs
can remain as source with a diagnostic. See [Word controls](../../migration/CONFORMANCE.md#editable-word-manuscripts)
for the scope of the comparison.

A paired `:::callout` becomes an editable `ptx:box:` content
control with one table cell. The formatted design uses the box
style, optional title and tab label, sides and fill. The manuscript
uses a start rule and bold labels. The grid for a child takes the
width left after its parent's insets. A list restarts when entering
or leaving a box. An unrecognized selector emits `unknownBoxStyle`
and the contents remain editable. An opening line without an
authored closing fence stays readable as source.

Word can paginate a long cell. The formatted projection estimates
height using text, paragraphs, nested rows and drawn images to
decide when to request `cantSplit`. The neutral projection always
allows splitting. Word and other consumers choose line and page
breaks. See [flowing callouts](../../migration/CONFORMANCE.md#editable-word-callouts-2644)
and [returning a label or title](../../migration/CONFORMANCE.md#return-a-callout-property-to-its-owner-2646).

### Convert an individual equation for Word

Enable `publication`. The fragment uses the standard Office Math and
WordprocessingML namespace prefixes. Set the size in half-points. The
conversion is independent of page layout and font registration.

```rust
use postext_engine::publication::word::tex_to_omml;

let equation = tex_to_omml(r"\sum_{k=1}^n \frac{1}{k}", true, 22)?;
assert!(equation.starts_with("<m:oMathPara>"));
assert!(equation.contains("<m:nary>") && equation.contains("<m:f>"));
# Ok::<(), postext_engine::Error>(())
```

Use the manuscript writer for references and numbering. The standalone
API rejects a labelled display that needs a paragraph for its number.
For one numbered equation, the writer puts the equation and its number
at separate tab stops and creates a bookmark for the label. Generated
text can change without rewriting authored TeX. Complex labelled arrays
and unsupported expressions retain editable source and report
`docxTexSource`. Ordinary equations, including aligned rows, delimiters,
limits, accents and matrices, are editable in Word. Import without a
source map reconstructs TeX from the Office Math elements. It cannot
recover arbitrary author-defined spellings or presentation choices that
Word did not store. Applying an unchanged mapped return preserves the
original expression.

### Select Word fonts in memory

Use `Session::manuscript` for a book with application and project faces.
It borrows the session's resolved library and reuses a snapshot's parsed
source when one exists. A standalone `Document::manuscript` uses project
fonts when exporting the formatted design. Use `Manuscript::with_fonts`
to supply an already resolved library instead.

```rust
use postext_engine::{Document, Engine, FontDescriptor, Format};

fn review(data: &[u8]) -> postext_engine::Result<Vec<u8>> {
    let mut engine = Engine::new();
    let mut body = FontDescriptor::new("EB Garamond");
    // Only opt in after checking that the licence permits distribution.
    body.redistributable = true;
    engine.register_font(body, data)?;
    let session = engine.session(Document::markdown("An evening walk."))?;
    let package = session.manuscript()?.export(Format::Docx)?;
    for warning in &package.diagnostics {
        eprintln!("{}", warning.message);
    }
    Ok(package.bytes)
}
```

The logical writers read headings from the manuscript. A designed
title remains an outline paragraph with a destination and a source map.
The styled design also writes its labels, rules and inline pictures.
The neutral version keeps authored properties and selected images.
A literal label is generated text. A direct attribute expression can
be edited in Word. A hard break in an attribute has separate line
ranges in the styled design and a mapped break in the neutral one.
The source is available even for a hidden title. Title ordering uses
declared boxes and estimated extents and requires no text measurement.
See the [flow tests](../../migration/CONFORMANCE.md#native-word-heading-stories-2628)
for the scope of comparison and known differences.

`ExportOptions::embed_fonts` defaults to true for the formatted and
facsimile writers. Set it to false to use family references only. The
neutral design never embeds fonts. Registration alone grants no permission
to distribute a face. Each embedded face needs an affirmative descriptor
and permission for editable outline embedding in the font itself.
The writer checks the selected collection index and writes the entire
static TrueType face, including when subsetting is prohibited. It preserves
the original licence records and flags. Private families may name a
permitted fallback. Check diagnostics for withheld, preview-only, CFF
and variable faces. A conflicting family and slot in multiple volumes
fails the export. No operating-system font directories are searched.

### Export measured pages to Word

`Format::DocxFacsimile` takes a composed `Snapshot`. It uses positioned
DrawingML text boxes, editable tables, pictures, drawing order and
page-sized sections. Color, direction, baselines, spacing and font
selection derive from the measured runs. Opening a document in Word
can still substitute a missing font. Use the same fonts while checking
proofs. The layout and the returned bytes stay in memory.

When an embedded face supplies reliable nominal advances, the writer
distributes the difference between these advances and each composed
run's width in whole twips. It carries fractions down the line and
disables a second pass of pair kerning on those runs. Joining scripts,
combining marks and upright vertical text keep the reader's shaping.
The review map continues to use the logical text in UTF-16 units.

```rust
use postext_engine::{CancellationToken, ExportOptions, Format, Snapshot};
use postext_engine::publication::word;

fn proof(pages: &Snapshot) -> Result<Vec<u8>, postext_engine::Error> {
    let output = pages.export(Format::DocxFacsimile)?;
    for issue in &output.diagnostics {
        eprintln!("{}", issue.message);
    }
    Ok(output.bytes)
}

fn combined(books: &[Snapshot]) -> Result<Vec<u8>, postext_engine::Error> {
    let mut options = ExportOptions::default();
    options.word.include_source = false;
    let cancel = CancellationToken::new();
    let output = word::facsimile(books, &options, &cancel, |_| {})?;
    Ok(output.bytes)
}
```

Multiple volumes can have different paper sizes and page furniture.
A review copy needs distinct chapter file names and compatible
declarations for resources with the same review id. Its map can
contain original resource descriptions in addition to chapter text.
Disable `include_source` to withhold both from a distribution copy.

The three designs retain PNG, JPEG and GIF parts by content. A
facsimile preserves the crop and accessible description per placement.
With `raster` enabled the writer includes a local PNG preview for an
SVG (600 dpi, at most 6,000 pixels on the long side in a facsimile,
300 dpi for flow). The pixel and byte budgets still apply. Without
a preview the fixed design uses a transparent pixel alongside the
vector. The flow designs omit the unsupported drawing. Both paths
report a diagnostic. In particular, text in an SVG used without a
composed view can require outlining. Active SVG and external references
are rejected. No image bytes are fetched by the Word reader.

Compare [the interoperability controls](../../migration/CONFORMANCE.md#fixed-word-pages-and-pictures)
before choosing a design for mathematical material. An editable
Office Math expression, a source fallback and a positioned vector
equation have distinct reading and editing behavior.

In a facsimile the positioned equation is a vector drawing over a
no-proof space. An inline holder maps to the original TeX range, including
its fences. A stand-alone display has no editable text fragment. The SVG
stores the expression's presentation MathML, display mode and TeX annotation.
These semantic annotations describe printed content and remain in the
drawing even if you omit the private review map. To edit an equation as
Office Math, use the semantic or formatted manuscript instead. Pre-SVG
readers need the optional raster feature for visible previews.

### Import a Word file as a new project

The public reader lives under `publication::word`. This example takes
an in-memory OPC archive, resolves the visible story and materializes
editable resources. The same bytes can also come from a file picker,
a service or a database.

```rust
use postext_engine::{Document, Result};
use postext_engine::publication::word::{ChapterMode, ImportOptions, WordDocument};
use serde_json::json;

fn open_word(bytes: &[u8]) -> Result<Document> {
    let source = WordDocument::open(bytes)?;
    let config = json!({"paragraphStyles":[{"id":"signature","name":"Signature"}]});
    let settings = ImportOptions {
        chapters: ChapterMode::Split,
        config,
        ..ImportOptions::default()
    };
    let inspection = source.inspect(&settings)?;
    for item in &inspection.report.findings {
        eprintln!("{} ×{}", item.id, item.count);
    }
    let imported = source.import(&settings)?;
    // Inspect diagnostics, skipped_pictures and dropped_heading_notes here.
    imported.into_project("The watch", "en", inspection.tracking.config)
}
```

Use `inspect_with` for cancellable analysis and inspect `tracking.applied`
and `tracking.skipped` for the source style, destination and spacing in
em. An authored setting wins. The report counts use of paragraph and
character styles, pictures, tables and notes and includes bounded
examples. It can be requested without converting the document.

`into_project` gives the project a name, normalizes paths according to
the bundle naming rules and records bitmap density when known. Use
`into_project_with` for cancellation. To retain generated part names
and the incoming title instead, use `into_document("en", config)`.
The project stays in memory. Call `to_bundle()` only at an export boundary.

An explicit version 1 template takes precedence over an embedded one.
Without either, import infers roles from named styles, inheritance and
outline levels. `ChapterMode::Single` ignores chapter boundaries. Split
mode starts a chapter at an explicit marker, or at a top-level heading
if there are no markers. Numbering and footnote identities follow the
story. The converter reads accepted text, including insertions and
excluding hidden or deleted runs. It can merge runs, escape characters
and generate Markdown, so the result can differ from the original
source. Use a mapped revision to preserve an existing book.

`WordDocument::open_with` accepts a cancellation token and `ReadOptions`.
The default policy verifies the private map if present. For visible
import only, `review_map: false` skips private map decoding. It does
not bypass XML and ZIP validation. External image links are never
fetched. The project keeps internally referenced picture bytes in
memory and does not install fonts from an input package. Register
trusted fonts on the engine before composing. See the [integration
tests](tests/word_read.rs) for assets, tables, cancellation and limits.

### Edit the wording of a resource

A cell, a note, a caption and an alternative each have a separate source.
The chapter owns the reference. The resource owns its wording. Text can
include inline Markdown. Use a valid UTF-8 byte range in that field.
Editing a translation of a shared table preserves the home edition.

```rust
use postext_engine::{Document, ResourceField, ResourceTarget, Result};

fn correct(book: &Document) -> Result<Document> {
    let target = ResourceTarget::new("hours", ResourceField::Cell { row: 1, column: 0 });
    let Some("Winter") = target.text(book) else {
        return Ok(book.clone());
    };
    book.replace_resource(&target, 0..6, "Autumn")
}
```

Use `with_resource_texts` for several whole-field changes in one revision.
The original book and its assets remain available. The edited book's
`manifest()`, `files()` and `to_bundle()` include the changes. Reading
`file("preset.json")` still returns the source bytes. This API rejects
ambiguous IDs, duplicate updates and absent or non-text cells. Open
a session on the new revision to recompose it.

### Review a Word return against an existing project

```rust
use postext_engine::{CancellationToken, Document, Result};
use postext_engine::publication::word::{ChangeStatus, Revision, WordDocument};

fn review(current: &Document, returned: &[u8], cancel: &CancellationToken)
    -> Result<Revision>
{
    let doc = WordDocument::open_with(returned, &Default::default(), cancel)?;
    let revision = doc.apply_with(current, cancel)?;
    for change in &revision.changes {
        if change.status != ChangeStatus::Applied {
            eprintln!("{} {:?} {:?}", change.chapter, change.start, change.reason);
        }
    }
    Ok(revision)
}
```

`revision.document` is a new persistent document. Inspect the changes,
comments and diagnostics before adopting it. A conflict in one chapter
does not discard independent accepted changes. Applied ranges and
comments refer to the current input before this batch. Conflicts and
rejected edits use the embedded export-time chapter. Each boundary
contains UTF-8 bytes and UTF-16 units. Use the same input to interpret
every range in the batch. When a change or comment has a `resource`
target, the range addresses its field and the chapter string is empty.
A conflict in a cell leaves independent fields editable. The resource
snapshot must identify the author-supplied field unambiguously.

A rejection with `ambiguous-heading-map` protects a heading in an early
preview facsimile whose lines or boxes claim the same source offsets.
Check `docxAmbiguousHeading` in the diagnostics. The entire affected
heading stays read-only, even for a change limited to its title. Other
blocks can still supply valid edits. Recover the heading from the
original project and compare its fields by hand before transferring
changes. Avoid importing an affected review through older readers.

The guard for old ambiguous projections is separate from edit ownership
in other Word files. A heading property and its title can share the same
facsimile block. A review is diffed per original field, so inserting a
word at the start of a lead cannot extend its title. Deleting the value
of a quoted property preserves the quotes and adjacent properties.
A straight delimiter typed inside its own quotes becomes typographic
punctuation. A new line, braces or a change that would break attribute
syntax causes a `heading-attribute` rejection. Inspect conflicts if
the current project already changed the attribute name or its opening
delimiter. Check the original source manually when recovering reviews
already imported by older readers.

A flowing design can print one heading property several times. Change
any one copy, or make the same correction in all copies. Two different
new values give a `heading-copies` conflict for each reading. All refer
to the same original UTF-16 range and leave the project's current value
in place. Reconcile those alternatives before adopting a value. Edits
to unrelated text remain available. Earlier readers could concatenate
two insertions or apply part of a conflicting replacement. Review
affected imports against the manuscript saved before those edits.

An editable figure caption or note can come from its Markdown
declaration or from a catalog field. Review the returned document
and both sources before saving. For a chapter with several prints
of the same caption, apply one common change or resolve a
`figure-copies` conflict. A `changed-since-export` conflict can
also mean the resource id, word or quote changed around the
reviewed text. An unsafe delimiter gives `figure-syntax`. In a
bracketed caption, `[bay]` is valid but `bay]` would close the
field early. A straight quote inside a value with the same delimiter
becomes a typographic quote. Other fields can still be applied.

An old facsimile may have recorded the wrong catalog target for a
Markdown override. A declared caption with no corresponding word at
its recorded location is also unsafe. Inspect `docxAmbiguousFigure`
and `ambiguous-figure-map`. For these rejections zero is a placeholder
and carries no writable address. Recover changes from the original
document manually or export a fresh review. For returns imported by
earlier readers, compare **both the Markdown and the catalog** against
their pre-import values. See the [checked files](../../migration/CONFORMANCE.md#review-a-figure-in-its-original-chapter-2643).

For a callout, pass the chapter source, opening block index and
`"title"` or `"label"` to `ParsedChapter::container_attribute`.
The verified range excludes the quotes and identifies the last
explicit value. Generated words have no writable property. A
`callout-syntax` rejection protects the surrounding Markdown and
a `callout-copies` conflict requires a choice between different
changes to the same words. A changed key, type, id or quote can
cause a `changed-since-export` conflict. Treat `docxAmbiguousCallout`
and `ambiguous-callout-map` like an ambiguous figure address.
Earlier readers could erase the closing punctuation and newline
when clearing a title. Compare the opening line and the first body
paragraph of old imports with the saved source before publishing.
The page writer gives a bookmark to the original, directly mapped
title. A printed tab has no Word bookmark in this format. Choose
editable Word to revise the label separately. For a title set in
capitals, unchanged letters retain their original spelling outside
the edited part of a word. When importing corrections made before
#2651, check mixed-case titles against the original too. A change
to one letter could also capitalize its neighbors.
See the [callout returns](../../migration/CONFORMANCE.md#return-a-callout-property-to-its-owner-2646).

Hidden Word runs are omitted from visible conversion. They can still
belong to an editable heading. Applying a review reads their mapped
text. An empty surviving bookmark can erase the value, and losing the
bookmark of a hidden title leaves it. Inspect `docxLostBookmarks` before
accepting the result: it counts the passages that the file says nothing
about, which stay as they were. The application can leave the chapter untouched and ask
the reviewer about the missing address. Some office saves start a
second bookmark immediately before closing the first. The reader
accepts this order only at a shared boundary with no intervening run.
See the [hidden heading returns](../../migration/CONFORMANCE.md#return-hidden-text-without-printing-it-2633).
If an older Rust preview processed a hidden title or an older JS reader
processed missing bookmarks, compare the result with your original
source before saving it.

Paragraphs added, deleted, joined and divided in Word come back too. The
style or the list of a new paragraph makes it a heading or an item, and
a deleted one goes with its lines, and with its box when nothing else
was in it. A note typed in Word gets a new label and a definition at the
end of its chapter. These changes have the kind `ChangeKind::Paragraph`. Some are
only told, as rejected changes: a paragraph moved (`moved`), a figure
deleted whole (`resource-removed`), a row added to a table or taken from
a resource (`table-row`), and a table made in Word (`table-added`).

Google Docs drops the review map of a file. `WordDocument::map_lost`
says so, and `recover(&book)` writes the map again from the book before
`apply`. It returns the `RecoveryNote`s to show to the reader: whether
the book changed since the export, which chapters did, and how many
passages were left alone. It returns `None` when the file never had a
map or holds nothing of the book. A page facsimile cannot be recovered.

When saving a review, `OpenOptions::replace_bundle_files` takes the
original archive and a map of existing relative names to their updated
bytes. It keeps enclosing directories and attachments. A regular
`Document::to_bundle` writes a standalone project at the ZIP root.
Check for changes to the original before replacing the stored file.

The original and returned files can live entirely in memory. A version
1 map and its embedded snapshots are required for `apply`, unless
`recover` has written the map again. Chapter
filenames survive reordering. Text changed since export must match at a
translated position or the return is reported as a conflict. An export
id and source digest help detect mismatches but do not authenticate the
reviewer. Authenticate untrusted returns separately in the application.

The writer leaves page labels to Word via live `PAGEREF` fields. Their
cached numbers do not replace references in the manuscript. A native
review can recover an older listing range when its recorded addresses
identify one complete, identical line of the embedded source. Inspect
`recovered_code_ranges` for the number of such repairs. See the [review
tests](tests/word_review.rs) and [coverage](../../migration/CONFORMANCE.md#native-word-revisions)
for supported operations and omissions.

### Read a large Word story within an explicit budget

For UTF-8 main stories over 512 KiB the reader inflates sequentially
and parses complete groups of paragraphs and tables. A single body
child must fit the configured XML batch including its wrapper.
`ReadOptions::xml_nodes` still limits the whole part. ZIP entries also
have per-file and aggregate limits. A late CRC or XML error discards
the entire operation. The caller retains the compressed input and
the document retains the visible content and decoded private map.

```rust
use postext_engine::{CancellationToken, Result};
use postext_engine::publication::word::{ReadOptions, WordDocument};

fn open_large(bytes: &[u8], cancel: &CancellationToken) -> Result<WordDocument> {
    let mut policy = ReadOptions::default();
    policy.limits.file_bytes = 512 << 20;
    policy.xml_nodes = 24_000_000;
    WordDocument::open_with(bytes, &policy, cancel)
}
```

The budgets above are for the known 68-chapter test book. Set limits
appropriate for your inputs. The default per-entry maximum remains
256 MiB and the XML batch allowance is 32 MiB. UTF-16 parts and
auxiliary XML still use single trees. Cancellation, namespace handling
and window-spanning reviews are covered in [the tests](tests/word_read.rs).
See the [measurements](../../migration/BENCHMARKS.md#sequential-zip-and-word-xml-batches)
for the CPU and memory trade-off.

### Inspect a source listing

A code block keeps one `BlockId` across its frame, wrapped rows and
continuations. Enumerate `snapshot.locations(id)` and read the placements
with `Role::Code`. The fragment at `parent` is a `Role::Callout` whose
`Callout::body` excludes padding and title furniture. Its `highlights`
carry the full painted bands, including the horizontal padding. A single
`reading_order()` item exposes the entire literal source as display text,
including tabs and rows omitted by a clipping policy.

Each `LineRole::Body` in the code fragment has `Line::listing` metadata.
`row` starts at zero independently of any printed number. Join successive
pieces of a wrapped row without a separator. Insert a newline only when
the authored row changes. Use `line_source` to recover the actual UTF-8
and UTF-16 ranges, including empty lines. `ListingLine::clipped` is the
omitted block-local UTF-16 range and produces a `listing-clipped` warning.
A separate `LineRole::Marker` draws the number or continuation sign. It
does not belong in copied text. The display list already positions those
markers and paints the highlights.

Register the configured code face (by default `Source Code Pro`) in the
same font library as the body faces. The engine has no implicit system
font lookup. To compare a location with a 1.x interchange record, use
`interchange_index`. A listing contributes a synthetic opening, content
and closing record in that format, while the native source index stays
unchanged.

### Edit a caption, note or table cell from a page

A column, a floating table and a repeated caption can each name a
different placement of the same field. Preserve the field address,
insertion affinity and revision from the hit. Chapter positions keep
identifying the Markdown reference. A field range is relative to the
exact original field, including hidden Markdown. Both are zero based.

```rust
use postext_engine::{Document, Point, Result, Snapshot};

fn insert(view: &Snapshot, page: usize, p: Point, text: &str) -> Result<Option<Document>> {
    let Some(caret) = view.resource_caret_at(page, p) else {
        return Ok(None);
    };
    let byte = caret.offset.utf8;
    let field = &caret.target;
    assert_eq!(field.at_utf16(view.document(), caret.offset.utf16)?, caret.offset);
    let at = view.resource_caret(caret.line.location, field.field, byte, caret.affinity);
    assert_eq!(at.unwrap().offset, caret.offset);
    Ok(Some(view.document().replace_resource(field, byte..byte, text)?))
}
```

Use `resource_range` and `resource_carets` with a `LineId` for the
authored interval and the visual list of insertion points. For a drag or
annotation use `resource_highlights` on the original placement. For a
change shared by several placements use `visible_resource_highlights`
on the selected page window. Each highlight retains its line and text
direction. A pointer on padding, image pixels or a generated label
can select an object via `hit_test` and has no field caret. Alternative
text is a source field with no placement. Hits on merged cells return
the top-left grid coordinate. Use `Cell::source_column` to distinguish
a visible column from its index in a compact source row. The range and
caret APIs already resolve that difference.

A caption above a figure displaces both the object and its table cells.
The optional `Fragment::caption_background` holds the padded band and
its colour in the fragment's untransformed coordinate space. The paint
stream emits the band before its lettering. Use `PlacedLine::advance_bounds`
for the aligned text extent. The stored `bounds` starts before alignment.
A separate counter line and the description share one caption with a
line separator. The generated prefix maps to an empty source range.
The note below the figure retains its own source field.

### Inspect an InDesign package in memory

The `publication` feature includes a borrowed ZIP directory. Pass bytes
from the application's own storage. File names refer to members of this
package only. No font or artwork is loaded from a local path or URL.
The design map and resources can be inspected without parsing stories.

```rust
use postext_engine::{CancellationToken, publication::idml::{
    self, Package, Limits, resources::{StyleKind, StyleResolver},
}};

fn point_sizes(data: &[u8], cancel: &CancellationToken)
    -> idml::Result<Vec<(String, Option<String>)>>
{
    let limits = Limits::default();
    let pkg = Package::open_with(data, limits, cancel)?;
    let design = pkg.design_map(limits, cancel)?;
    let (resources, warnings) = pkg.resources(&design.parts, limits, cancel)?;
    for warning in warnings {
        eprintln!("{} {}", warning.code, warning.message);
    }
    let kind = StyleKind::Paragraph;
    let mut resolver = StyleResolver::new(&resources.styles);
    Ok(resources.styles.family(kind).iter().map(|(key, style)| {
        let props = resolver.computed(kind, key);
        (style.path(), props.attrs.get("PointSize").cloned())
    }).collect())
}
```

`StyleResolver` borrows the definitions and caches only requested,
existing entries. The original property elements remain available for
authoring. A cycle terminates before revisiting a style. Missing resources
produce warnings, and malformed, cancelled or over-budget reads return
a typed error. Separate calls have independent XML budgets. The ZIP
byte and member limits are checked at open time.

### Choose documents and resources in a delivery ZIP

A printer's package may include several IDMLs, linked images, fonts and
an INDD. Pass the original bytes to `Archive` once. Present
`documents()` to the caller, including the empty key for a bare IDML.
Use `Archive::open_with` for custom budgets and cancellation.
`resolve_link` never opens a filesystem path or URL. Names are relative
to the archive. Keep external fallback and permissions in the application.

```rust
use postext_engine::{font::FontCollection, publication::idml::{
    self, Archive, Document, fonts::{self, Candidate, Unusable},
}};

fn selected(data: &[u8], key: &str) -> idml::Result<Document> {
    let archive = Archive::open(data)?;
    let document = Document::read(&archive.document(key)?)?;
    let image = archive.link_bytes("cover.png", None, Some(key))?;
    for name in archive.fonts() {
        let Some(bytes) = archive.bytes(name)? else { continue };
        match fonts::inspect(name, &bytes) {
            Candidate::Face(face) => println!("{:?}", face.family),
            Candidate::Other { unusable: Unusable::Collection } => {
                if let Ok(collection) = FontCollection::parse(&bytes) {
                    // Inspect a standalone face only if needed.
                    if let Ok(one) = collection.face_with_limit(0, 8 << 20) {
                        println!("{:?}", fonts::inspect(name, &one));
                    }
                }
            }
            Candidate::Other { unusable } => println!("{unusable:?}"),
        }
    }
    Ok(document)
}
```

A verified member smaller than 64 MiB can borrow the cache until the
archive is dropped. Larger reads return owned bytes. The default total
limit is 2 GiB and individual entries are limited to 256 MiB. Lower these
for smaller devices. Count actual face expansions against your own working
set when requesting multiple standalone faces. Inspecting a font does
not install it or authorize redistribution.

### Read a complete editable IDML model

A document owns its contents. Retain the package separately only when
the application needs access to its original XML. Named resources,
source-order stories, tables and pages are directly queryable.

```rust
use postext_engine::publication::idml::{self, Document, story::Inline};

fn inspect(data: &[u8]) -> idml::Result<()> {
    let doc = Document::read(data)?;
    for page in doc.layout.pages() {
        println!("{}  {} × {} pt", page.name, page.bounds.width(), page.bounds.height());
    }
    for story in doc.stories.values() {
        println!("{}  {}", story.id, story.plain_text());
        for p in &story.paragraphs {
            for run in &p.runs {
                for object in &run.content {
                    if let Inline::Table { table } = object {
                        if let Some(cell) = table.cell_at(0, 0) {
                            println!("First cell spans {} columns", cell.col_span);
                        }
                    }
                }
            }
        }
    }
    for warning in doc.warnings {
        eprintln!("{} {}", warning.code, warning.message);
    }
    Ok(())
}
```

`Document::read_with` accepts a cancellation token and limits shared
across the read. The model preserves original formatting alongside
typed values. Character and paragraph ranges share their immutable
properties. Endnotes without local text share the matched range in
the endnote story. Use the structured inlines to read notes, variables,
links, nonliteral characters, embedded objects and sparse table cells.
The plain-text projection intentionally omits those objects. Ordinary
pages have zero-based indexes, master pages have index −1.

### Resolve placed text and graphics

Use one `ItemIndex` for related queries. It borrows the document.
`placement` returns the page, boxes and transforms without computing
a new outline. `geometry` also transforms the path handles. Pages,
masters and anchored stories keep their original identifiers.

```rust
use postext_engine::publication::idml::{Document, format::StyleResolver};

fn report(doc: &Document) {
    let objects = doc.item_index();
    let mut formats = StyleResolver::new(&doc.resources.styles);
    for page in doc.layout.pages() {
        for placed in objects.master_items(page) {
            println!("{} inherits {} at {:?}", page.name, placed.item.id, placed.bounds);
        }
    }
    let order = objects.reading_order();
    for entry in order.iter() {
        if entry.flags.master || entry.flags.pasteboard { continue }
        for f in &entry.frames {
            if let Some(g) = objects.geometry(&f.item.id) {
                println!("{} on {:?} {:?}", f.item.id, g.page_index, g.bounds);
            }
        }
        for anchor in &entry.anchored {
            if let Some(child) = order.get(anchor.story) {
                println!("Embedded at paragraph {}  {}", anchor.paragraph, child.story.id);
            }
        }
        for p in &entry.story.paragraphs {
            for run in &p.runs {
                let font = formats.run(p, run).character_format();
                println!("{:?} at {} pt", font.font_family, font.point_size);
            }
        }
    }
    let summary = objects.inspect();
    println!("{} missing links", summary.pictures.missing);
}
```

The style view checks a direct run value, character style, paragraph
override and paragraph style in that order. `merged` materializes an
editable copy on request. `resolve_color` accepts a source swatch ID
and an optional tint in percent. Its hex value is the 1.x screen
preview. CMYK values and spot names remain available separately for
print. Use the color module for profile-based production conversions.
`inspect` counts text in UTF-16 code units for interoperability with
the original importer. Its font statuses come from the document. They
do not assert what is installed on the current system.

### Publish editable IDML in memory

`Format::Idml` consumes a composed snapshot. Each call returns an IDML
archive, separate named companions and diagnostics. To try several
policies on identical placements, retain the projection once. It owns
the page data it needs, so dropping the snapshot is safe.

```rust
use postext_engine::{CancellationToken, ExportOptions, Format, Publication, Result, Snapshot,
    publication::idml::{Layout, LineBreaks, Spreads, TextMode}};

fn for_indesign(pages: &Snapshot, cancel: &CancellationToken) -> Result<(Publication, Publication)> {
    let mut policy = ExportOptions { embed_fonts: false, ..Default::default() };
    let layout = Layout::from_snapshot_with(pages, &policy, cancel)?;
    let print = layout.export(&policy, cancel, |_| {})?;
    assert_eq!(print.format, Format::Idml);
    policy.idml.line_breaks = LineBreaks::Reflow;
    policy.idml.text = TextMode::Frames;
    policy.idml.spreads = Spreads::Facing;
    policy.idml.link_images = true;
    let editable = layout.export(&policy, cancel, |_| {})?;
    Ok((print, editable))
}
```

For one output use `pages.export(Format::Idml)?`. By default the writer
keeps measured lines and threads eligible running text through successive
columns. Separate objects, turned frames and vertical text can use their
own stories. The reader application may compose text differently when
fonts, shaping or line breaking change. Keep the diagnostics with the
job and check for overset before handing the result to a printer.

Pictures normally travel inside the archive. When `link_images` is
enabled, supply the returned `Links/` files beside it. With
`embed_fonts` enabled the writer returns eligible standalone faces in
`Document fonts/`. A face requires both explicit redistribution permission
in its descriptor and editable embedding rights. The library never
installs fonts or follows file names from the archive. The byte limit
includes the archive and all returned companion files. A cancelled
operation returns no publication.

In an exported picture the frame name and its accessible
description are independent. Postext preserves an explicit
nonblank description as custom text on the graphic frame.
Whitespace inside an authored description survives import.
Filename fallbacks and the default InDesign sentinel never
become descriptions. A decorative picture can keep its panel
name. A missing file in a native snapshot still returns a
resource error. Supplying a name or description cannot replace
the asset.

An advanced heading exports its visible labels as independent editable
stories. The ordinary heading is still present in the Rust tree for
editing, without a second printed copy. Artwork and its alternative
use the usual embedded or linked picture policy. Text links keep
their destinations. A rule, panel or illustration can point to
another leaf or an external URL using a page-item source. A receiving
application can reflow the body without moving labels into its story.
See the [editable heading checks](../../migration/CONFORMANCE.md#editable-indesign-heading-artwork-2628)
for the scope of the comparison.

The editable paragraph carries the available line span. A short
last line leaves room for further typing. Authored side insets,
first-line indents and local exclusions still affect placement. For
vertical text the inline measure runs down the page. A kept single
Arabic line uses the right inset, since a second row would supply
the reference for a first-line offset. See the [paragraph and font
checks](../../migration/CONFORMANCE.md#the-paragraph-frame-keeps-its-measure-2634).

### Preview an IDML conversion

Choose a reading order and inspect a proposed conversion before loading
the linked artwork. The plan borrows the document. Its story IDs also
resolve continued paragraphs that span two independent source stories.

```rust
use postext_engine::publication::idml::{self, Document, import::Options};

fn review(doc: &Document) -> idml::Result<()> {
    let plan = doc.plan_import(&Options::default())?;
    println!("{:?}  {}", plan.layout, plan.reason);
    for story in plan.stories() {
        println!("{:?}  {} frames", story.sources, story.frames.len());
    }
    for finding in plan.findings() {
        println!("{:?}  {} × {}", finding.severity, finding.count, finding.message);
    }
    Ok(())
}
```

Use `plan_import_with` to cancel an obsolete job. An explicit
`Options::layout` overrides the choice inferred from story lengths,
page coverage and frame positions. A plan includes findings known
before asset resolution and placement.

Call `plan.setup()` for the most common master, its body pages and the
inferred edition settings. The page measures in `setup.config` carry
explicit units. The original pages keep their coordinates in points.
`setup.variable(id)` and `setup.condition(ids)` translate source
identifiers to edition keys and expressions. A missing condition
receives a local name for preview only. The inferred axes and variants
reflect the original declarations.

`plan.styles(cancel)?` returns effective paragraph mappings and the
project styles that would represent them. A named source style used
at different sizes can yield several project styles. Inspect the
`reason` alongside the `target` and paragraph count. Findings describe
the differences the style pass has detected, such as a rule or shading
the target cannot carry. A layout can introduce further styles from
page artwork. Palette values distinguish process channels, spot ink
alternates, tints and display previews.

### Convert an InDesign publication in memory

`Document::import` converts an already read authoring model. Use
`Document::import_with` or `Plan::convert` to supply fonts, resolve
links and stop a job. A successful import may have a lossy verdict.
Check the findings and missing links before adopting the book.

```rust
use postext_engine::{CancellationToken, publication::idml::{
    self, Document, import::{Assets, Book, FontFile, Options},
}};
use std::{collections::BTreeMap, sync::Arc};

fn convert(
    data: &[u8],
    pictures: &BTreeMap<String, Arc<[u8]>>,
    fonts: &[FontFile],
    cancel: &CancellationToken,
) -> idml::Result<Book> {
    let source = Document::read_with(data, idml::Limits::default(), cancel)?;
    let plan = source.plan_import_with(&Options::default(), cancel)?;
    let lookup = |name: &str, _uri: &str| Ok(pictures.get(name).cloned());
    let book = plan.convert(Assets { links: Some(&lookup), fonts }, cancel)?;
    for item in &book.report.findings {
        println!("{:?} × {}  {}", item.severity, item.count, item.message);
    }
    Ok(book)
}
```

The resolver receives untrusted names and URIs. The example uses an
explicit catalogue. No URI is opened. Embedded data and matching files
inside the document precede the callback. Return `Ok(None)` for a
missing picture. The result then includes a placeholder, a missing-link
record and a loss finding. `Code::MissingPart` adds a host warning.
Other errors propagate to the caller. A package with several documents
can use `Archive::import_document(member, options, limits, cancel)`
to resolve the selected document's companions in memory.

The book owns editable chapters, resource definitions, font usage,
configuration and an ordered file inventory. Shared bytes outlive the
resolver and the plan. Fixed pages use templates with named slots and
explicit overflow targets. Reflow can keep standalone title pages and
opener designs. It estimates story boundaries and line-relative anchor
positions where the interchange data lacks composed lines. Inspect the
report for estimates, unsupported artwork, fonts and other losses.

`publication::ink::Finish` distinguishes parsing a recorded label from
inferring a likely treatment by name. Confirm guesses with the printer.
A die line contributes holes and outlines separately from printed
artwork. `paint::parse_path_data` converts SVG path data into absolute
`PathElement` contours, including cubic segments for arcs. It does not
load an SVG image, perform network I/O or require a graphics backend.

### Use the imported book as a native project

After the operator accepts the report, consume the conversion with
`Book::into_project`. This applies project limits and version checks
and assigns portable chapter, resource and font paths. Chapter sources
go directly to the document. Image and font buffers are shared. Creating
an archive is optional.

```rust
use postext_engine::{CancellationToken, Document, OpenOptions, Result,
    publication::idml::import::Book};

fn adopt(book: Book, stop: &CancellationToken) -> Result<Document> {
    let mut options = OpenOptions::default();
    options.limits.manifest_bytes = 8 * 1024 * 1024;
    book.into_project_with(&options, stop)
}
```

Keep the report and the original source separately if they will be
needed later. A converted project contains the editable Postext result.
The project writer preserves explicit binding choices even if an
unrelated locale would infer the same spine. A missing imported payload,
a non-redistributable custom family or a violated size limit fails
adoption. A placeholder already recorded by the importer is an actual
payload. Use `Document::to_bundle` to obtain a portable `.postext`, or
pass the document directly to `Engine::compose` with the required faces
registered. Install fonts only when their distribution terms permit it.

`Archive::import_document_with` accepts `import::Companions` and
returns a `PackageImport`. Supply a preferred picture and font
catalogue and an optional fallback picture resolver. Embedded content
wins, then the preferred resolver, package entries and the fallback.
`package_links` lists names read from the delivery in first-use order.
The importer checks preferred font family names and collection faces
against declared families. Pass `Assets` to `Document::import_with`
when supplying an already selected inventory for a bare document.
## Part boundaries and running marks

On a page, `part_opener()` returns the visible divider introduced
there. `part.as_deref()` returns the mark in effect, including on
subsequent sheets. Its `block` names the authored fence. Retrieve
`snapshot.part_title_source(index)` to address its trimmed title in
UTF-8 and UTF-16. An absent title maps to the fence. Query the range
again after an edit, even if the same page allocation survived.
A change in a preceding paragraph can move the source without
invalidating the title geometry.

Paired outer `:::part` fences open a single unbalanced frame in the
edition's part margins. Subsequent sheets have the ordinary columns.
List and body overrides end at the closing fence. By default the
next content starts a fresh page. An empty divider counts as a
page, including when it ends the book. A hidden divider
(`page=false`) suppresses its body and updates `{partTitle}` and
`{partNumber}` on the first page with following content. Parity
blanks can inherit the next opener's mark. A forced separator
keeps the previous title. Only `startAt` restarts a numbering
sequence, including when the next occupied page is an empty part.

A visible opening has a `page.part_band`. Its `fragment` is the
one source heading, outside the body columns. `band.text` holds
the logical number and title. Iterate `band.elements` for physical
bounds. A `PartContent::Text` range selects the positioned lines
of that fragment. Its `truncated` flag records shortening. A
`Box` or `Rule` uses the decoration stream. Calling ordinary
page painting already visits these elements. A consumer that
paints them again will overprint them.

Use `line_source`, `hit_test` and selection geometry for the authored
letters. Inserted labels, synthetic numbers and ellipses have
no editable length. A single title can occur in more than one
element while the reading order visits it once. Element text
uses its own style defaults. A bare text element centers an
8 pt face in its frame. The default opening, with no designed
elements, uses the edition's first heading style. Unrecognized
element kinds produce a `part-element` diagnostic. See
[the part tests](tests/parts.rs) for both vertical directions,
a mixed label, an empty divider with an index link and edits.

### The design of a contents row

Use `fragment.contents_entry()` for its outline target and printed
label. A division has level zero. Its `fragment.lines` contains a
single reservation for pagination and selection. Use
`fragment.contents_design()` for its positioned elements and
`fragment.painted_lines()` for their borrowed text, or call
`display_list` and draw the result in order. A line in a custom
slot can own a `PartLeader`. The UTF-8 byte at `leader.at` is the
space a text reader should read. Decorative glyphs have empty
clusters and `is_leader()` is true on their runs. The measurement
and paint layers already include these glyphs and their spacing.

Each visible line belongs to the single reservation at index zero.
A hit on the title or its folio stays with the generated directive.
Follow `contents_destination` on the fragment to navigate to the
source opening. The target's own printed number and palette can
differ from those of the sheet containing the list. A changed
opening title invalidates both locations. Previously borrowed
snapshots retain the original artwork.

### Inspect inline examples

When the edition defines `codeStyle.inline`, `Line::code_boxes()`
returns a slice in visual order. A wrapped command occupies one
box per resulting line. Read `&line.text[code.text.clone()]` for
the displayed substring and `&line.runs[code.runs.clone()]` for
its positioned runs, including code spaces. The glyphs retain
their ordinary source intervals and the link target. Select text
with the same caret and highlight operations as other prose.

The native line retains authored soft hyphens and zero-width spaces
inside a literal, even if the word has zero advance. Its box can
still have padding and a border. For a 1.x label use
`line.exchange_code_text(i)`. It omits unprinted soft hyphens.
Use `snapshot.line_source` for selections through a trailing control.

A small-cap code word preserves its logical spelling for copying.
`run.small_caps` identifies reduced capitals. Each measured word
from `line.code_segments(i)` exposes its logical `text`, its byte
range and the spelling used for shaping via `segment.cased_text()`.
The UTF-8 lengths can differ after capitalisation.

In CJK layout the spacing on each side follows the visible edge of
the word or label. Use the actual frame width for painting and the
glyph runs for cursor positions. For example, in `echo-本` the
composer can reserve a Han–Latin gap in the box without inserting a
space in the source or a run for that gap. A typed interior space
does have its own advance and uses the preceding word's face.
Breaking between words creates one border on each line. These rules
also apply when horizontal examples are turned in a vertical line.

`PlacedLine::code_bounds(i)` includes the border in the containing
fragment. Apply `fragment.transform` to reach page space. Paint
through `Snapshot::paint` to receive both the decoration and the
text once. A box's `frame` holds its dimensions, colors and corner
radius. Its `label` is empty because the real letters are already
in the parent line. Fenced listings alone leave backticks in the
surrounding text face.

### Reading word division findings

For a line of paragraph text, `line.hyphenated` also covers a free
break inside a word. Check `line.hard_hyphen` for a compound split
on an existing hyphen. With `bodyText.repeatHyphen` the next line has
`line.repeated_hyphen`: its first character is a second hyphen that is
painted, and is not part of the words. Leave it out when you copy the
text of a line. Check `line.word_divided` to tell whether
an overwide word required a syllable or character cut. The
`WordDivision` enum distinguishes the two. A URL joint, slash
or nonbreaking space between number groups can offer a cut
without requiring a division alert.

`line.word_overflow` records a whole number or joining word
that would lose its meaning or shape if split. A number also
has `line.number_overflow`. The broader `line.overfull` property
covers any line that exceeds the measure.

Read `book.diagnostic_count()` and `book.diagnostic(index)`
for a visible range, or `book.diagnostics()` for the entire
edition. `book.diagnostic_line(index)` and `book.line(id)` locate
the text, and `book.line_range(id)` gives its original UTF-8 and
UTF-16 positions. Reacquire these IDs after each edit. A
`wordDividedBySyllable` note has severity `Info`. The
`wordDividedByCharacter`, `unbreakableWordOverflow` and
`numberOverflow` codes are warnings. Inspect them alongside
`book.preflight()?`, which applies the independent print policy.
The [revision tests](tests/paragraph/divisions.rs) also show how
to find a warning after adding a physical page.

A paragraph that needed emergency wrapping may still support a
local edit. Check `preview.preserves_flow` and the committed
`reflow`. The engine can also reflow one isolated page when a
changed paragraph loses a line. Each new snapshot resolves the
finding index against its current pages. Keep the revision with
a cached index or line address. A non-text object may set
`line.overfull` without a word division. Use the typed findings
above for word review. The previous `emergency-break` code has
been retired.

## Full-page pictures

A bitmap, vector picture or video poster can specify
`placement.plate` directly or inherit it from
`resourceTypes[].defaultPlacement`. Use `true` or `"content"`
for an upright picture inside the margins, `"trim"` to cover
the finished sheet, or `"bleed"` to include bleed. Explicit
`false` cancels inheritance. Inline pictures, vertical text
and pictures inside authored frames keep their normal placement.

Call `snapshot.plate(index)` on a zero-based page. The borrowed
`Plate` is present only for a dedicated picture. A template with
the role `plate` alone yields `None`. A content plate retains
ordinary running matter. On an edge plate only elements explicitly
targeting that role are selected.

- Use `plate.fragment.bounds` for the flow reservation and
  `plate.image.bounds` for the visible picture. The latter can
  extend beyond every column. The page carries its own physical
  `trim` and `bleed` rectangles.
- `plate.image.crop` is a fractional rectangle in the original
  file. It already combines the authored crop and edge fit.
  A custom renderer can draw the full image at
  `plate.image.destination()` clipped to `plate.image.bounds`.
  The display list includes that clip. Applying `plate.scale`
  again would enlarge the picture twice.
- `plate.scale` compares the final picture with its width-fitted
  size. Inspect `snapshot.preflight()?.images` for the effective
  print resolution. The caption background and editable lines
  paint over the picture. Use `resource_caret_at` on a caption
  or note and `hit_test` elsewhere on the illustration.
- Fixed DOCX and IDML export the visible caption background as
  a separate filled rectangle between picture and text. Its
  coordinates use the same transform as the fragment. The
  illustration remains a single cropped object.

## Video stills in the page tree

A video uses its poster at the available measure, including a
fractional or physical width set by placement. A crop is relative
to the poster. Print resolution does not shrink a poster to
a natural print size. Without a poster, the movie dimensions
give the aspect ratio, with a 16 by 9 fallback. Use
`image.file` to find the still. It is absent for a video without
a poster. The project file on the original resource can be the
movie and requires a separate player.

In ordinary horizontal flow, the fragment of a narrow inline
illustration occupies the column. Its image and caption keep
the smaller aligned measure. Use `image.bounds` and the fragment
transform for the visible picture. An oversized floating picture
can occupy its own sheet at the column measure. Check
`snapshot.diagnostics()` for `frame-overflow` before publication.

## Upright and turned illustrations

In vertical text, the upright illustration can take a full tier
of the column. On a horizontal page a clockwise or counterclockwise
picture can occupy a wide strip. In both cases the printed picture
may be smaller than its slot, even without cropping. A narrow
illustration can leave a wider line for a caption or note.

For a fragment `f` with an `Image` called `image`, use
`f.page_bounds()` for its slot and `f.transform.bounds(image.bounds)`
for the picture on the page. Local slot coordinates can be negative.
The display list already applies this transform. Use the same
zero-based page and physical point for `hit_test` and
`resource_caret_at`. The rectangles returned by `resource_highlights`
are already in page coordinates. The [Rust tests](tests/angled_figures.rs)
show clockwise and counterclockwise carets and a second tier.

## Hidden headings and running elements

A `Fragment` with `hidden` set is a structural heading. It remains in
`Snapshot::reading_order`, `Snapshot::locations` and the document
outline. Inspect its title with `snapshot.block(fragment.block)` and
its source with `snapshot.fragment_source(fragment)`. The zero-depth
reservation can open a page by itself. It has no body glyphs or caret
stops. An explicit `hidden` attribute accepts `true`, `yes`, `1`,
`false`, `no` and `0`. Other spellings inherit the style or level.

Use `snapshot.design_role(index)` to read the effective role at
a physical, zero-based page index. This borrowed query returns
`None` for an out-of-range page. `DesignRole::as_str()` is the
case-sensitive label used by the `pages` filter. An inherited
template role such as `island` is available as
`DesignRole::Named("island")`. A sheet with no content can have
design role `Blank` and physical `PageRole::Body`. To identify
a mandatory or parity separator keep using `page.blank_reason`.

The first heading in column reading order opens a page when
its level or named style spans the page or requests a break.
An earlier paragraph prevents that classification. A hidden
heading retains its opening policy. The roles `part` and
`composed` distinguish dividers and template instances.
Specifying `comic` or `plate` on a template selects the
corresponding running design. This alone does not lay out a
comic script or enlarge a picture. An element with no filter
or `all` applies to every role except `plate`, which requires an
explicit match. `DesignRole::accepts` checks only that filter.
Parity and the native `hideOnFirstPage` flag are applied separately,
before measurement. The latter affects physical page zero only.

`page.section` identifies the heading responsible for running matter.
The chapter field still comes from a running level-one heading.
`page.running` contains the effective header and footer elements,
in order. Look up `element.config_path()` to edit one, including an
inherited template slot. The element's `decorations` range indexes
`page.decorations`. The logical element and its placed lines can have
different rectangles. Keep these addresses together with the immutable
snapshot that supplied them. Editing an opener can affect a preceding
parity blank as well as later pages. `RunningOwner::Document` includes
factory defaults with no authored override.

Use `page.running_at(i)` for the design element owning decoration `i`.
`RunningKind::Rule` has separate stroke and design bounds. A box can
carry a fill and a rounded inner border in `element.panel`. A wrapped
text element owns each of its physical lines. `Snapshot::paint` emits
these operations in design order after the body, including rectangular
clips. Composition retains resource references. A consumer can defer
reading a declared image until its page is visible.

### Standalone lesson pages

Some legacy books put the entire page in a heading style. When a single
hidden heading opens its own page, look for a unique matching title
and additional page-anchored copy or a meaningful picture in that
style. In this case `page.section_content()` returns the reading
sequence in author order. For example, a short label may precede the
heading. This is a refinement of the one structural item returned by
`snapshot.reading_order()`. Use the sequence in place of that item's
text when present. Reading it in addition would repeat the title.

Each pair contains a `RunningElement` and a `SectionContent`. Use
`element.config_path()` for editing its setting, `element.bounds` for
placement and `page.decorations[element.decorations.clone()]` for its
wrapped lines or picture. A `Heading` or `Paragraph` holds logical text
with inline marks. These text positions are local to the resolved
template. `Figure` carries the accessible description. A display-list
consumer can associate the same ink via `Owner::SectionElement`.
Clipped labels, shortened text, automatic folios, repeated page
furniture and decorative artwork do not add reading items. If the
title is missing or ambiguous, the structural heading remains the
source of truth. This test never depends on warning thresholds.

## Inspect video artwork

`vdt::Image::file` refers to the visible still. The optional
`video` field supplies the separate playback asset, computed
service and landing URLs, range, player policy, play mark and
printable QR. Native callers can query one image directly. Use
`Video::exchange` with the publication feature for the established
JSON representation of that single entry. Code constructing the
unreleased native `Image` type by literal should add `video: None`
for an ordinary picture.

```rust
use postext_engine::{Rect, vdt::Image};

fn visit_code(img: &Image, mut fill: impl FnMut(Rect)) {
    let Some(code) = img.video.as_ref().and_then(|v| v.qr.as_ref()) else { return };
    let origin = img.bounds.origin() + code.rect.origin();
    for rect in code.runs() {
        fill(rect.translate(origin));
    }
}
```

This example uses the unturned body frame. For page coordinates,
apply the containing fragment transform. The display list already
places the poster and controls, including the counter-reflection
of printed codes. A cropped poster clips its picture only. The
`Owner::Video` group also occurs for posterless videos. Native
applications can use `Video::poster_link` to respect link policy
and decide locally whether to offer a player. Layout, inspection and
drawing never access a video service.

The native display stream and `DisplayList::replay` deliver one
`Command::Qr` per visible symbol. Its `QrInk` borrows the packed
matrix. Keep the enclosing transforms and the separate light plate.
Draw the dark modules with their fractional pitch or iterate over
`ink.rectangles()` in local coordinates. Applications using an
ordinary vector backend can pass their visitor to
`DisplayList::replay_expanded` or call `command.expand_qr(visitor)`
while streaming. Both stop on the first visitor error and avoid
building an intermediate list. Consumers matching raw commands
should handle the new variant before enabling video artwork.

## Edit a comic panel grid

A split expression describes rows (`/`) and columns (`|`). A star
shares left-over space. A slanted percentage such as `30~45` describes
the same edge at its two ends. Panel indices follow reading order.
Positions and gutter widths use layout pixels.

```rust
use postext_engine::{Point, Rect, Result, comics::{
    Direction, Edges, Grid, Split, move_divider,
}};

fn panels() -> Result<()> {
    let source = "30 | * [50 / *]";
    let split = Split::parse(source)?;
    assert!(split.issues.is_empty());
    let grid = Grid {
        frame: Rect::new(0., 0., 200., 120.),
        bleed: Rect::new(-8., -6., 218., 134.),
        row_gutter: 4.,
        column_gutter: 4.,
        direction: Direction::Rtl,
    };
    let page = grid.layout(&split.tree, |i| if i == 0 { Edges::ALL } else { Edges::NONE })?;
    assert_eq!(page.hit(Point::new(180., 30.)), Some(0));
    assert_eq!(page.hit(Point::new(140., 30.)), None);
    let next = move_divider(source, &[1], 0, 60., Some(55.))?;
    assert_eq!(next, "30 | * [60~55 / *]");
    Ok(())
}
```

Read `Split::issues` for recoverable errors, including the authored
range of a malformed size. `SplitList::visit` visits every size in
source order, with byte and UTF-16 offsets. `split_cell` and
`merge_cells` return a new expression. `Geometry::cells` and
`Geometry::lines` expose the final polygons and divider limits.
Use `Geometry::hit` or `Cell::contains` in an editor. The lower-level
convex edge predicate retains the legacy empty-constraint convention.

## Read a comic script

`Document::parse` retains the typed script next to its Markdown block.
`ParsedChapter::comic` borrows one by block index. `comics()` yields
pairs of block indices and scripts in reading order. Enumerate these
pairs to recover the zero-based comic fence index. A `Snapshot` exposes
the same data through `chapter`.

```rust
use postext_engine::{Document, Result, comics::Role};

fn dialogue() -> Result<()> {
    let source = "Opening.\n\n:::strip\n::panel\n星： **Moon** 🌘\n:::";
    let doc = Document::markdown(source);
    let chapter = doc.parse(0)?;
    let (index, strip) = chapter.comics().next().unwrap();
    let line = &strip.panels[0].items[0];
    assert_eq!(line.role, Role::Speech);
    assert_eq!(line.speaker(), Some("星"));
    assert_eq!(line.text.value.as_ref(), "Moon 🌘");
    let start = chapter.range(index).unwrap().start;
    let unit = start.utf16 + line.original(5).unwrap();
    let offset = doc.chapter(0).unwrap().source.at_utf16(unit)?;
    assert_eq!(&source[offset.utf8..][..'🌘'.len_utf8()], "🌘");
    Ok(())
}
```

Ranges in a script are half-open, in UTF-16 units from its fence.
`Utterance::original` maps a display position to that same space.
`Source::at_utf16` checks scalar boundaries before returning both
byte and UTF-16 positions. A split token belongs to the expression.
Use `Script::split_units` for its position within the fence, including
the empty insertion range of an inferred split. An empty panel header
means the reader recovered text without an explicit panel. Inspect
`stray`, `closed` and `split.issues` to present repairs.

A script can also be read on its own with `Script::parse`.
`balloon_text` handles a single line or joined continuations.
No font or image is needed to read the script or edit the grid.

## Resolve panel artwork in memory

Prepare a `FrameLayout` from resolved publication styles for a physical
page. `FrameLayout::fixed` accepts a custom frame or a measured strip
slot. Provide a lookup over prepared `Picture` records, or use
`Picture::lookup` with a loaded document. The callback receives only
the identifiers requested by the current script.

```rust
use postext_engine::{Point, Result, Styles, comics::{FrameLayout, Picture, Script}};
use serde_json::json;

fn artwork() -> Result<()> {
    let source = ":::page{split=\"* | *\"}\n::panel{#pier art=harbour}\n::panel\n:::";
    let script = Script::parse(source)?.unwrap();
    let styles = Styles::resolve(&json!({"page":{"dpi":144}}), "en")?;
    let layout = FrameLayout::from_page(&styles, 0)?;
    let harbour = Picture::read(&json!({
        "kind":"bitmap", "id":"harbour", "file":"harbour.jpg",
        "width":1800, "height":1400, "altText":"A fishing boat entering the harbour"
    })).unwrap();
    let sheet = layout.layout(&script, 0, |id| {
        (id == "harbour").then(|| harbour.clone())
    })?;
    let pier = sheet.frame_by_id("cm0:pier").unwrap();
    let centre = pier.art.as_ref().unwrap().placement.point(Point::new(0.5, 0.5));
    assert_eq!(sheet.hit(centre).unwrap().index, 0);
    assert_eq!(pier.alt.as_deref(), Some("A fishing boat entering the harbour"));
    Ok(())
}
```

`Sheet::panels` keeps physical geometry and source panel indices
together. An inset consumes no split cell. `Sheet::hit` checks the
padded outline and gives the topmost inset priority. For a renderer,
`ArtBox::source` is the visible fraction of the original unmirrored
picture. `ArtBox::bounds` positions the entire picture in the frame.
Project original normalized points and rectangles with `point` and
`rect`. Check `Sheet::warnings` for protected-area recovery.

Use `Script::strip` to resolve floating or inline strip attributes.
Compute its width, offset and extent using the available measure,
writing mode, page density and height limit. The functions return
layout pixels and do not require a canvas.

## Project a spread and draw a panel

Resolve the two physical pages once. Give the spread the complete
width of the left sheet, including the area outside trim. Supply
the same lookup used for ordinary pages. Both physical halves use
the same original picture and source positions.

```rust
use postext_engine::{Result, Styles, comics::{FrameLayout, PanelSvg, Script, SpreadLayout, SvgTarget}};
use serde_json::json;

fn spread() -> Result<()> {
    let styles = Styles::resolve(&json!({}), "en")?;
    let left = FrameLayout::from_page(&styles, 1)?;
    let right = FrameLayout::from_page(&styles, 2)?;
    let pair = SpreadLayout::new(left, &right, styles.page.width)?;
    let script = Script::parse(":::page{spread}\n::panel{#bay alt=\"Moonlit bay\"}\n:::")?.unwrap();
    let spread = pair.layout(&script, 0, |_| None)?;
    let panel = spread.whole.frame_by_id("cm0:bay").unwrap();
    let curves = panel.paths(0)?;
    assert!(!curves.clip.is_empty());
    let options = PanelSvg {
        label: panel.alt.as_deref(),
        target: SvgTarget::Standalone { width: Some(480.) },
        ..PanelSvg::new("clip-bay")
    };
    let svg = panel.svg(0, options, |_| None)?;
    assert!(svg.contains("Moonlit bay"));
    assert!(spread.right.continues(&spread.right.panels[0]));
    Ok(())
}
```

Pass the absolute UTF-16 position of the opening fence to `paths`
and `svg`. A rough stroke is reproducible at that position. Use
`whole` for editing, `left` and `right` for individual page display.
`joined()` reconstructs the exchange painting surface, while
`legacy_frames()` preserves its historical left-only frame descriptors.
Use the complete native panel list for hit testing. `Sheet::placed`
moves a local strip into a column, including mirrored or vertical flow.

Supply a unique clip id and a publisher-controlled `SvgImage` for each
available picture. The callback can return a relative publication URL,
an HTTP(S) URL or a base64 PNG, JPEG, GIF, WebP or AVIF data URL.
Missing main art gets a placeholder. Missing foreground art is skipped.
An empty or omitted label makes the SVG decorative. A clip, a border
and an optional foreground form a panel picture. Dialogue is separate.

### CJK word hints

`language::CjkWords::default().segment(text)` returns borrowed word
and punctuation ends in UTF-8 bytes and UTF-16 units. Retain the
workspace across calls to reuse its scratch storage. These are the
lexical hints used to price cuts in comic dialogue. They have no
effect on the normal paragraph breaker or the existing SEA dictionaries.

The data table is derived from the [ICU 78.3 word costs](https://github.com/unicode-org/icu/blob/release-78.3/icu4c/source/data/brkitr/dictionaries/cjdict.txt).
Include the [Unicode and dictionary notices](data/CJ_WORDS_LICENSE.txt)
when redistributing the table in a source or binary package. The SDK
source packer includes this directory. The table is read from static
memory on both native and WASM targets.

## Prepare dialogue and query line candidates

Use `comics::lettering` with either parsed content or styled text supplied
by an editor. The following example needs neither a font nor a drawing
surface. It returns legal boundaries before fitting to a particular face
and contour.

```rust
use postext_engine::{Result, comics::{
    Script,
    lettering::{Breaker, BreakPolicy, CjkLineBreakLevel, LetterText, Preparer, TextPolicy},
}};

fn main() -> Result<()> {
    let source = ":::page\n::panel\nAda: :tcy[24]時、**雨**が降る。\n:::";
    let script = Script::parse(source)?.expect("comic page");
    let raw = LetterText::read(&script.panels[0].items[0])?;
    let mut preparer = Preparer::default();
    let mut breaker = Breaker::default();
    let policy = TextPolicy { locale: "ja", vertical: true, ..Default::default() };
    let text = preparer.prepare(&raw, policy);
    let points = breaker.breaks(&text, BreakPolicy {
        japanese: true, level: CjkLineBreakLevel::JaStrict, ..Default::default()
    });
    assert_eq!(text.text(), "24時、雨が降る");
    assert_eq!(text.sources()[0], source.find("24").unwrap());
    assert!(points.last().unwrap().forced);
    assert_eq!(text.markup(0..2)?, ":tcy[24]");
    Ok(())
}
```

An utterance's positions are relative to its fence. Add the enclosing
chapter range's `start.utf16` once for chapter coordinates. Each output
unit maps to one input unit. Multiple units may point to a single
source position after capitalization, punctuation replacement, chip
expansion or insertion of direction controls. `LetterText::append`
accepts one caller-supplied position per UTF-16 unit. `runs()` permits
direct borrowing by UTF-8 byte ranges and exposes the corresponding
UTF-16 ranges, annotation IDs, reading, orientation and baseline.
`markup` validates UTF-16 boundaries and reconstructs display markup.
Ruby and direction information are also available directly.

Use `TextPolicy::with_advances` with the stop and ellipsis advances
from the chosen face. Both must be in the same units. Keep the
preparer, breaker and their optional output buffers between trials.
`prepare_into` and `breaks_into` replace output in place. A candidate's
`end` excludes dropped space. `next` is the next line's start. Respect
`forced` before selecting by fit and penalty. Retain the prepared string
with its candidates, as their offsets refer to that version.
## Construct a balloon in memory

Supply one document-space rectangle for each line of ink and each ruby
reading. Use the same coordinates for speakers, faces and adjacent
bodies. The core is the boundary for connectors. The clearance hull
bounds placement proposals, including bodies without a painted path.
The curved paint path can differ from both. Keep it at full precision
while editing. Convert to compact SVG only at an exchange boundary.

```rust
use postext_engine::{Point, Rect, Result, comics::lettering::{
    BodyBuilder, Presets, TailOptions, path_data,
}};

fn main() -> Result<()> {
    let [speech, ..] = Presets::new(12., "en").styles()?;
    let ink = [Rect::new(22., 14., 54., 10.), Rect::new(27., 27., 44., 10.)];
    let mut builder = BodyBuilder::default();
    let local = builder.build(&ink, speech.size, speech.outline, "Speaker 1")?;
    let body = local.translated(Point::new(10., 4.))?;
    let speaker = Point::new(170., 80.);
    let options = TailOptions {
        stroke_width: speech.stroke_width,
        face: Some(Rect::new(150., 65., 42., 33.)),
        ..Default::default()
    };
    let tail = body.tail(speaker, speech.tail, options)?.unwrap();
    let outline = tail.body.as_deref().unwrap_or(body.path());
    assert!(body.bounds().contains(body.center()));
    assert!(path_data(outline).ends_with('Z'));
    assert!(tail.tip.x < speaker.x);
    Ok(())
}
```

`Presets` reproduces the stand-alone styles. Use the selected type size
for the body's em. Project, speaker and per-line overrides are a separate
resolution step. Retain the builder across trials. `translated` consumes
its input and reuses the geometry allocations. Clone only to keep both
positions. For a shout, draw a tail's optional replacement outline when
present. Leave the stored body alone while comparing candidates. Use
`body.neck(&next, stroke_width)` for consecutive balloons. A connector
can be absent and a neck can be empty, including for concentric bodies.

The sampled contours use portable trigonometric routines. Redistributors
can access the original notices through `lettering::CONTOUR_NOTICES` or
[data/CONTOUR_NOTICES.txt](data/CONTOUR_NOTICES.txt).

## Rank line arrangements with a supplied advance function

Use this API when the application can measure a styled substring.
The callback sees half-open UTF-16 ranges, including one request for
the whole prepared string. Here a fixed-cell caption has one ASCII
character per cell. For proportional lettering supply the advance
of the shaped slice in context, with its own face, direction, marks
and tracking. Keep a search only as long as those inputs are unchanged.

```rust
use postext_engine::{Result, comics::lettering::*};
use std::sync::Arc;

fn main() -> Result<()> {
    let caption = LetterText::plain("A LIGHT BY THE DOOR");
    let cuts = caption.break_points(BreakPolicy::default());
    let styles = Presets::new(14., "en").styles()?;
    let settings = LineSettings::from_style(&styles[0], "en", false);
    let mut search = LineSearch::new(caption.text(), &cuts, settings,
        |range| Ok(8. * range.len() as f64))?;
    let first = search.rank(settings.default_aspect(), Some(96.))?[0].clone();
    let next = search.rank(1.2, Some(96.))?;
    assert!(next.iter().any(|c| Arc::ptr_eq(&c.lines, &first.lines)));
    for line in &*first.lines {
        assert!(line.width > 0.);
        let _markup = caption.markup(line.units.clone())?;
    }
    Ok(())
}
```

An all-zero measurement gives an empty result. Check `first()` when
the input may be empty or no proposal fits the search. `rank_with`
checks a cancellation token between steps. Call `into_ranked` to
take the last successful result even after an error. For a changing
length the search keeps up to four groups of alternatives and all
previously requested widths. Explicit newlines split the width table.
The source for the scoring logarithm carries the same notices as the
contour functions.

## Measure lettering from registered fonts

Pass the same font library used for the rest of the publication. Face
data can come from memory. Set the family on the preset before resolving
the style. The example uses a complete WOFF2 file supplied by the caller.

```rust
use postext_engine::{Result, Typesetter, comics::lettering::*};

fn dialogue(bytes: &[u8]) -> Result<Vec<LineChoice>> {
    let mut faces = Typesetter::default();
    faces.register_font("Lettering", bytes)?;
    let mut prefs = Presets::new(16., "en");
    prefs.family = Some("Lettering");
    let styles = prefs.styles()?;
    let style = &styles[0];
    let opts = LetterOptions::new(style, "en", false);
    let mut buf = LetterWorker::default();
    let raw = LetterText::plain("The tide is coming in!");
    let text = buf.prepare(&mut faces, &raw, opts)?;
    let cuts = text.break_points(opts.breaks);
    let mut measure = buf.measure(&mut faces, &text, opts)?;
    let s = LineSettings::from_style(style, opts.locale, opts.vertical);
    let mut fit = LineSearch::new(text.text(), &cuts, s, |r| measure.width(r))?;
    fit.rank(s.default_aspect(), Some(144.))?;
    Ok(fit.into_ranked())
}

fn main() -> Result<()> {
    let file = std::env::args_os().nth(1).expect("path to the regular font");
    let bytes = std::fs::read(file).expect("read the supplied font");
    assert!(!dialogue(&bytes)?.is_empty());
    Ok(())
}
```

For an authored item start with `LetterText::read(item)`. Keep the
prepared value to map fitted intervals back to the source. Share
`Typesetter` and `LetterWorker` across utterances on one thread.
Registration order and available weights are part of the input.
For document-specific shaping, set `opts.language` to the language
used for measurement. The default is the stand-alone convention.

The font-backed search accepts at most 32,768 prepared UTF-16 units
per item. It returns an error on an unregistered family or an interval
that splits a Unicode scalar. A missing glyph in a registered face
is a separate coverage check. Candidate widths alone do not describe
the final positioned glyphs.

## Typeset a speech balloon from bytes

Keep the search alive for the lifetime of the placement trial.
`typeset` produces the best few alternatives with positioned lines,
visual order, readings and their ink. Build a contour only for an
alternative of interest. The example uses a regular face.

```rust
use postext_engine::{Point, Result, Typesetter, comics::lettering::*};

fn first(bytes: &[u8]) -> Result<(SetText, Body)> {
    let mut fonts = Typesetter::default();
    fonts.register_font("Letter", bytes)?;
    let mut prefs = Presets::new(16., "en");
    prefs.family = Some("Letter");
    let styles = prefs.styles()?;
    let style = &styles[0];
    let opts = LetterOptions::new(style, "en", false);
    let mut buf = LetterWorker::default();
    let raw = LetterText::plain("The night falls!");
    let text = buf.prepare(&mut fonts, &raw, opts)?;
    let cuts = text.break_points(opts.breaks);
    let mut search = buf.measure(&mut fonts, &text, opts)?.search(&cuts)?;
    let alternatives = search.typeset(1.8, Some(144.), 3)?;
    let best = alternatives.into_iter().next().expect("nonempty dialogue");
    let moved = best.translated(Point::new(72., 96.))?;
    let body = Body::build(&moved.ink, moved.block.face.size, style.outline, "p1:0")?;
    Ok((moved, body))
}

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).expect("path to the regular font");
    let bytes = std::fs::read(path).expect("read the supplied font");
    let (placed, body) = first(&bytes)?;
    assert!(!body.path().is_empty());
    for line in &placed.block.lines {
        for run in line.visual() {
            println!("{} {:?}", &line.text[run.bytes.clone()], run.units);
        }
    }
    Ok(())
}
```

`run.bytes` indexes visible UTF-8 within one line. `run.units`
indexes the full prepared UTF-16 string, including directional
isolates. Consult `text.sources()` with that interval for source
positions. A hidden run can have an empty visible string. A reading
has its own text, direction and box. Use its `units` range to locate
its base. Lettering ink here means the metric rectangles used for
fitting. A painted outline can overhang them.

## Paint lettering and find missing glyphs

Use the same prepared text and font library that produced the lines.
Draw after selecting and translating the placement. `LetterPainter`
reuses its scratch buffers. The resulting `LetterPaint` owns a flat
glyph array and draws in visual order. Its `letters` method borrows
the same display primitive used for ordinary text. The example maps
each outline's origin to page pixels without opening a window.

```rust
use postext_engine::{GlyphCache, Point, Result, Typesetter, comics::lettering::*};

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).expect("path to the regular font");
    let bytes = std::fs::read(path).expect("read the supplied font");
    let mut fonts = Typesetter::default();
    fonts.register_font("Letter", bytes)?;
    let mut prefs = Presets::new(16., "en");
    prefs.family = Some("Letter");
    let styles = prefs.styles()?;
    let opts = LetterOptions::new(&styles[0], "en", false);
    let mut buf = LetterWorker::default();
    let raw = LetterText::plain("The night falls!");
    let text = buf.prepare(&mut fonts, &raw, opts)?;
    let cuts = text.break_points(opts.breaks);
    let measure = buf.measure(&mut fonts, &text, opts)?;
    let mut search = measure.search(&cuts)?;
    let set = search.typeset(1.8, None, 1)?.remove(0);
    drop(search);
    let placed = set.translated(Point::new(72., 96.))?;
    let art = LetterPainter::default().paint(&mut fonts, &text, &placed)?;
    for (cmd, glyph) in art.missing() {
        eprintln!("missing in {:?} at {:?}", cmd.run.font, glyph.source());
    }
    let mut cache = GlyphCache::new(fonts.fonts(), 65536);
    for i in 0..art.commands().len() {
        let span = art.letters(fonts.fonts(), i).expect("same font library");
        for glyph in span.glyphs {
            let path = cache.outline(span.run.font, glyph.id)?;
            let transform = span.placement(glyph);
            assert_eq!(transform.apply(Point::ZERO), glyph.origin);
            println!("{:?} {:?} {} commands", glyph.source(), glyph.origin, path.len());
        }
    }
    Ok(())
}
```

`LetterDraw::text` borrows the logical characters. `paint_text`
includes any substituted outlines. An annotation points to its
base's source range. `glyph.cluster` is local to the visible line
in UTF-16. `glyph.source()` addresses the original script. Draw with
`Letters::placement` once. It already includes the cell turn,
compression, OpenType placement offsets and translation. The separate
draw transform describes the request before glyph placement.

Pass resolved hexadecimal colours or `transparent`. The stand-alone
painter uses the selected faces and each block's shaping language.
If a glyph is missing, supply adequate coverage and repeat
measurement and placement before publishing. The paint observer can
inspect the unscaled OpenType data during the operation.
## Plan lettering inside a clipped panel

Use the same page coordinates for a panel, the artwork and the
speaker anchors. The returned offsets translate the local shape
and its lettering together. The input stays available for inspection.

```rust
use postext_engine::{Point, Rect, Result, comics::lettering::placement::*};

fn main() -> Result<()> {
    let mut panel = PanelArea::new(0, vec![
        Point::new(0., 0.), Point::new(200., 0.),
        Point::new(180., 120.), Point::new(0., 120.),
    ]);
    panel.inset = 6.;
    panel.border = 2.;
    let scene = panel.scene()?;
    let bounds = Rect::new(-30., -12., 60., 24.);
    let at = scene.position(bounds, Position::TopStart, true, None)?;
    assert_eq!(bounds.translate(at).origin(), Point::new(1., 1.));
    let mut buffer = OriginBuilder::default();
    let points = buffer.generate(&scene, OriginSpec {
        bounds, em: 14., target: Some(Point::new(96., 88.)), effect: false,
    })?;
    assert!(!points.is_empty());
    Ok(())
}
```

`Scene::live` respects the page limit. `visible` removes the lettering
margin and `border` removes half a stroke. Failed insets fall back to
the live shape. `position` returns a proposed logical alignment.
A proposal may still overlap art or exceed the panel. Keep candidate
order and original subpixel positions when scoring these options.
A single variant is limited to 65,536 regular grid visits, with a
separate bound on polygon clipping work. A non-advancing step
returns `Error::Limit`. The borrowed output from `generate` lasts
until the buffer is reused.
## Inspect a lettering score

A `Variant` carries local geometry only. Retain the completed
`Body` separately for paint. Its hull and core can be borrowed
without copying paths. Multiple bodies in one alternative must
share a coordinate system. Supply samples of the filled area and
of the outer edge, already transformed for rotated effects.

```rust
use postext_engine::{Point, Rect, Result, comics::{Role, lettering::placement::*}};

fn main() -> Result<()> {
    let square = |x: f64, w: f64| vec![Point::new(x, x), Point::new(x+w, x),
        Point::new(x+w, x+w), Point::new(x, x+w)];
    let mut panel = PanelArea::new(0, square(0., 180.));
    panel.avoid.push(Obstacle {
        bounds: Rect::new(20., 20., 40., 40.), guard: false,
    });
    let bounds = Rect::new(-8., -8., 16., 16.);
    let shape = Variant {
        bodies: vec![Contour {
            hull: square(-8., 16.).into(), core: square(-8., 16.).into(),
            bounds, center: Point::new(0., 0.),
        }],
        bounds, samples: vec![Point::new(0., 0.)].into(),
        rim: square(-8., 16.).into(), turned: false, reshaped: false, cost: 0.,
    };
    let units = [Unit::new("note", 0, Role::Note, 14., vec![shape])];
    let scene = panel.scene()?;
    let contest = scene.contest(&units)?;
    let pose = Pose {
        unit: 0, variant: 0, at: Point::new(40., 40.), level: Level::Strict,
    };
    let mut terms = Terms::default();
    let score = contest.score(pose, &[], Some(&mut terms))?;
    assert!(score.violates(Reason::Avoid));
    assert!(terms.get(Term::Avoid).unwrap() > 0.);
    Ok(())
}
```

Pass the current placement slice as the second argument. The scorer
skips the unit being moved. `None` as the third argument skips
detailed accounting. `Target::Mouth(i)` and `Target::Head(i)` refer
to an anchor and exempt its figure from the tail penalty. An
authored `Target::Point` at identical coordinates has no exemption.
`connector` yields the proposed segment for collision checks. Paint
the selected contour and connector using the final outline policy.
## Choose positions and repair crossings

With `contest` from the preceding example, solve the whole panel in
one call. The input geometry is borrowed for the job. The result
can be retained separately, indexed by the same units and variants.

```rust
use postext_engine::{CancellationToken, Result, comics::lettering::placement::*};

fn place(contest: &Contest<'_>, primary: &[usize],
         cancel: &CancellationToken) -> Result<Solution> {
    let options = SearchOptions {
        primary: Some(primary), cancel: Some(cancel), ..Default::default()
    };
    let solution = contest.solve(options)?;
    for conflict in &solution.conflicts {
        for reason in &conflict.reasons {
            eprintln!("unit {} at {:?} violates {}", conflict.unit,
                      conflict.source, reason.name());
        }
    }
    Ok(solution)
}

fn main() -> Result<()> {
    use postext_engine::Point;
    let panel = PanelArea::new(0, vec![Point::new(0., 0.),
        Point::new(120., 0.), Point::new(60., 120.)]);
    let scene = panel.scene()?;
    let result = place(&scene.contest(&[])?, &[], &CancellationToken::new())?;
    assert!(result.placed.is_empty());
    Ok(())
}
```

Every primary count must be between one and the number of variants
for that unit. Use `None` for all variants in the first search.
`requested_more` records the retry threshold even if no additional
variants are available. When spare shapes are expensive to construct,
a client can defer them, using the same primary counts on a second
call and retaining the first result until success. A separate
`contest.uncross(&poses, options)` starts with one existing pose for
each unit and preserves that input order.

Each search is local to the job. It retains up to 262,144 origins and
allows 8,388,608 cost evaluations by default. Change
`max_evaluations` for a different work budget. Violations of layout
constraints appear in `Solution::conflicts`. Invalid geometry,
work limits and cancellation are errors, never partial successes.

## Compose and retain a complete panel

Keep one `Letterer` next to a `Typesetter`. The panel operation
accepts local font bytes, page coordinates and styled logical text.
This example reads the regular face once from the first argument.
An application can register an in-memory buffer from its resource
provider instead. Supply `ComicNeue-Regular.woff2` from the Pepper
and Carrot preset to repeat the example.

```rust
use postext_engine::{
    Point, Result, Typesetter,
    comics::{Role, lettering::{*, panel::*, placement::PanelArea}},
};

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).expect("path to the regular font");
    let mut fonts = Typesetter::default();
    fonts.register_font("Letter", std::fs::read(path).expect("read font"))?;
    let mut prefs = Presets::new(16., "en");
    prefs.family = Some("Letter");
    let style = prefs.styles()?[0].clone();
    let area = PanelArea::new(3, vec![
        Point::new(32., 40.), Point::new(384., 40.),
        Point::new(384., 300.), Point::new(32., 300.),
    ]);
    let mut layouter = Letterer::default();
    let policy = PanelPolicy::default();
    let line = |base: usize| -> Result<LetterItem> {
        let mut text = LetterText::default();
        text.append("Wait!", &Marks::default(),
            &[base + 4, base + 5, base + 6, base + 7, base + 8])?;
        let mut item = LetterItem::new("line", 0, Role::Speech, text, style.clone());
        item.source = base..base + 9;
        item.mapped = true;
        item.options.voice = Voice::At(Point::new(200., 256.));
        Ok(item)
    };

    let first = layouter.compose(&mut fonts, &area, &[line(21)?], &policy)?;
    let next = layouter.compose(&mut fonts, &area, &[line(40)?], &policy)?;
    assert!(first.shares_layout(&next));
    assert_eq!(next.range(0), Some(40..49));
    let balloon = &next.balloons()[0];
    assert_eq!(next.inputs()[balloon.input].text.text(), "Wait!");
    assert_eq!(next.input_source_at(balloon.input, 0), Some(44));
    assert_eq!(first.source_at(0, 0), Some(25));

    let mut painter = LetterPainter::default();
    let art = painter.paint(&mut fonts, &balloon.prepared, &balloon.text)?;
    assert!(!art.glyphs().is_empty());
    assert!(balloon.shape.as_ref().is_some_and(|s| !s.path.is_empty()));
    for (i, warning) in next.conflicts().iter().enumerate() {
        println!("{:?} {:?}", next.conflict_range(i), warning.detail.reasons);
    }
    Ok(())
}
```

`inputs()` keeps the pre-transform text, emphasis and source map in
caller order. `balloons()` returns the visible items in reading order.
Adjacent speech may share a group. Paint the path on its first
constituent and each constituent's text. The main block and ruby
use page coordinates. Apply effect skew and rotation about the body
centre separately. A direct client can consume `PathElement` and
`LetterPaint` without parsing SVG.

A mapped `LetterItem` supplies one offset per UTF-16 unit. Positions
are relative to `Lettered::base()` in the retained data. Use
`input_source_at` with an input index to look up original units,
including bidi controls. Use `source_at` with a balloon index for a
printed unit, including inserted line breaks. Casing can expand or
coalesce offsets. When a verified printed map is unavailable the item
range remains accessible. Unmapped input retains text-local positions.

Use `plan` to inspect alternatives, search results and local outlines
before calling `finish`. `compose_with` checks cancellation before a
cache hit, during measurement and placement and before installation.
There are 32 retained panels by default. Choose `Letterer::new(0)`
for single-use jobs. A different font catalogue, any change to relative
source offsets or a different scene invalidates reuse. The worker keeps
no unused alternatives between calls. `PanelPolicy::limits` defaults
to 1,024 utterances, 262,144 input UTF-16 units and 8,388,608 cost
evaluations across primary and backup passes. A limit returns an
error and leaves previous results valid.

## Resolve project lettering

Use `Catalogue::from_styles(&styles, dpi)` with the effective density
of the destination. For a chapter with a local language override,
pass the resolved language and project configuration to `resolve`.
An application can register the selected fonts in its `Typesetter`
once. This step only chooses names, dimensions and style attributes.

```rust
use postext_engine::{Result, comics::{Role, lettering::{Catalogue, StyleRequest}}};
use serde_json::json;

fn main() -> Result<()> {
    let settings = json!({
        "comics": {
            "lettering": {"fontSize": {"value": 9, "unit": "pt"}},
            "cast": [{"id": "p", "balloonStyle": "thought", "fontFamily": "Letter"}]
        },
        "colorPalette": [{"id": "sea", "value": {"hex": "#007d87"}}]
    });
    let catalogue = Catalogue::resolve(&settings, "en", 144.)?;
    let style = catalogue.select(StyleRequest {
        role: Role::Speech, speaker: Some("p"), style: None,
        family: None, color: Some("sea"),
    });
    assert_eq!((&*style.id, &*style.family, &*style.color), ("thought", "Letter", "#007d87"));
    assert_eq!(style.size, 18.);
    Ok(())
}
```

For an existing `&Utterance`, `catalogue.select(item.into())` reads
its style, speaker, role, color and font. Resolve again if the
configuration, locale or effective density changes. A catalogue is
independent of the current selection, page coordinates and font files.

## Compose all lettering on a page

Open a Markdown chapter, take its comic block, fit the panels and
resolve the styles at the resulting density. This standalone example
takes the preset `ComicNeue-Regular.woff2` as its first argument.
The only file access is the caller's choice of font. The actual engine
receives bytes, a string and geometry directly.

```rust
use postext_engine::{
    Document, Rect, Result, Typesetter,
    comics::{FrameLayout, Paper, Picture, lettering::{
        Catalogue, LetterPainter, panel::Letterer, sheet::{ArtNotes, SheetPlan},
    }},
};
use serde_json::Value;

fn main() -> Result<()> {
    let source = "# Issue one\n\n:::page{split=\"* | *\"}\n::panel\nA: Hello!\n::panel\nB: Again.\n:::";
    let doc = Document::markdown(source);
    let chapter = doc.parse(0)?;
    let (index, script) = chapter.comics().next().unwrap();
    let start = chapter.range(index).unwrap().start.utf16;
    let paper = Paper::slot(Rect::new(0., 0., 520., 280.));
    let layout = FrameLayout::page(&Value::Null, "en", 96., paper)?;
    let sheet = layout.layout(script, 0, |id| Picture::lookup(&doc, id))?;
    let catalogue = Catalogue::resolve(&Value::Null, "en", sheet.dpi)?;
    let plan = SheetPlan::new(script, &sheet, &layout, &catalogue);
    let mut fonts = Typesetter::default();
    let path = std::env::args_os().nth(1).expect("path to the regular font");
    fonts.register_font("Comic Neue", std::fs::read(path).unwrap())?;
    let mut cache = Letterer::default();
    let mut painter = LetterPainter::default();
    let text = plan.compose(&mut fonts, &mut cache, |id| ArtNotes::lookup(&doc, id))?;
    let view = text.view(&sheet);
    assert_eq!(view.balloons().count(), 2);
    for placed in view.balloons() {
        let local = placed.panel.range(placed.index).unwrap();
        let chapter_range = start + local.start .. start + local.end;
        let body = placed.balloon;
        let draw = painter.paint(&mut fonts, &body.prepared, &body.text)?;
        assert!(!draw.glyphs().is_empty());
        println!("{chapter_range:?} {:?} {} glyphs", placed.bounds(), draw.glyphs().len());
    }
    Ok(())
}
```

`SheetPlan::compose_with` checks cancellation and accepts an observer
of the solver inputs. A moved fence adds a different `start` to the
same source ranges. A change to a previous balloon only invalidates
later cached panels whose effective inputs change. The caller keeps
the `Letterer` and `Typesetter` alive. Check `Lettered::shares_layout`
to detect shared results. Read crop warnings on `Sheet::warnings` and
placement warnings on `LetteringView::conflicts`.

For a strip, call `view.translated(by)` once its final slot is known.
For a spread, compose `SheetPlan::spread` against the uncut page and
iterate `text.side(&spread, side)` for each physical page. A balloon's
centre chooses its page. A conflict follows its owning panel. The
translated path, bounds and tail tip are available directly. Apply
`placed.offset` to the glyph commands from the original text exactly
once. Ruby readings remain attached to the base and should not be
announced a second time.

A sheet job accepts up to 65,536 artwork annotations per picture
and at most 1,048,576 copied foreign clip points per panel.
`plan.policy.limits` applies to text and search. A consumer can
cancel between panels and during a long search. This operation
handles lettering. The book compositor sets the Markdown of text panels
([ADR 386](../../migration/DECISIONS.md#386-the-markdown-of-the-text-panels-of-comics)).

## Read comic pages from a book

The book compositor handles `:::page` scripts between ordinary blocks.
The chapter owns the original script. Each physical sheet exposes its
own clipping geometry, visible balloons and source-bearing fragment.
Both sides of a spread borrow the same board, panel text and glyphs.
Use `Page::facing_page` for the other physical index. The first side
can be on the right. A parity blank has its own number and no comic.
The example accepts the same Comic Neue font file as above.

```rust
use postext_engine::{Document, Edit, Engine, Result};
use serde_json::json;

fn main() -> Result<()> {
    let source = "Before.\n\n:::page\n::panel\nAna: Hello!\n:::\n\nAfter.";
    let mut engine = Engine::new();
    let bytes = std::fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    engine.register_font("Comic Neue", bytes)?;
    let document = Document::markdown(source).with_config(json!({
        "bodyText":{"fontFamily":"Comic Neue"},
        "comics":{"lettering":{"fontFamily":"Comic Neue"}}
    }))?;
    let mut session = engine.session(document)?;
    let original = session.compose()?;
    let page = original.page(1).unwrap();
    let board = page.comic().unwrap();
    let owner = page.fragments[0].block;
    for (placed, drawing) in board.balloons() {
        println!("{} {:?}", placed.balloon.id, placed.bounds());
        for glyph in drawing.glyphs() {
            let span = original.source_units(owner, glyph.source()).unwrap();
            println!("{:?} {:?}", span.bytes(), glyph.origin + placed.offset);
        }
    }
    let at = source.find("Hello").unwrap();
    let update = session.edit(Edit::new(&original, 0, at..at + 5, "Welcome"))?;
    let new_page = update.snapshot.page(1).unwrap();
    assert_ne!(new_page.comic(), Some(board));
    assert_eq!(original.page_count(), 3);
    Ok(())
}
```

`Comic::sheet` borrows the physical panels, dividers and artwork.
`Comic::text` borrows the logical lettering of the whole board.
`Comic::lettering` projects conflicts and visible geometry onto this
sheet. `Comic::ink` addresses positioned runs on the uncut board by
original panel and balloon index. In the VDT the glyph source offsets
are relative to the fence. The example prints the baseline origins
before any artistic rotation or skew. The logical panel data and the
standalone lettering API retain their panel-local addressing.

`Catalogue::from_styles` uses the book's shaping language, CJK design
settings and upright digits. `Catalogue::resolve` keeps the standalone
sheet convention. The search reserves full punctuation cells in both
modes. Final lines in a book can use the document's compression, hanging
and inter-script spacing. The engine resolves pictures from project
metadata without reading their pixel data during pagination.

## Draw comic pages and read them in script order

`Snapshot::paint` streams a visible region. `display_list` and
`display_region` retain commands that borrow their snapshot. The
following program uses the engine, `serde_json`, a supplied Comic Neue
file and the Rust standard library. The SVG export needs the `publication`
feature. The same display operations are available with no default
features.

```rust
use postext_engine::{ComicReading, Command, Document, Engine, Format, Owner, Result};

fn main() -> Result<()> {
    let source = ":::page\n::panel\nAlex{whisper}: Wind.\nsfx{rotate=-8}: WHAM!\n:::";
    let mut engine = Engine::new();
    let font = std::fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    engine.register_font("Comic Neue", font)?;
    let document = Document::markdown(source).with_config(
        serde_json::json!({"bodyText":{"fontFamily":"Comic Neue"},
                           "comics":{"lettering":{"fontFamily":"Comic Neue"}}})
    )?;
    let snapshot = engine.compose(&document)?;
    let comic = snapshot.page(0).unwrap().comic().unwrap();
    let mut words = Vec::new();
    for stop in comic.reading_order() {
        match stop {
            ComicReading::Illustration(panel) => println!("{}", panel.alternative()),
            ComicReading::Balloon(p, _) => words.push(p.balloon.plain_text().to_string()),
            _ => {}
        }
    }
    assert_eq!(words, ["Wind.", "WHAM!"]);
    let mut bounds = Vec::new();
    snapshot.paint(0, None, |op| {
        if let Command::Push(group) = op {
            if let Owner::Balloon(ink) = group.owner {
                bounds.push(ink.placed().paint_bounds(ink.letters));
            }
        }
        Ok(())
    })?;
    assert_eq!(bounds.len(), 2);
    let output = snapshot.export(Format::Svg)?;
    assert!(!output.bytes.is_empty());
    Ok(())
}
```

Custom renderers save the full state at `Push` and restore it at
`Pop`. Apply the child transform first, then intersect both `clip` and
`contour_clip()` with the enclosing clip. The contour uses nonzero
winding. Images have local destinations, so a group can reflect the
entire picture under a stationary panel clip. Foreground images and
speech are outside that clip. Use `Dashed::lengths` for a repeating
pattern with round joins and flat ends. A `Halo` fills and strokes
glyph outlines before the actual `Glyphs` pass. Only the latter
contributes text. `Letters::placement` gives the transform for each
outline in the current group.

`Comic::reading_order` visits one picture description per illustrated
panel in reading order and each visible caption, utterance and sound
effect on the leaf that owns it. A crossing illustration is described
on the first side. The stream can place a sound effect last to preserve
stacking. To compute a hit or dirty region without drawing, use
`BalloonInk::placed` and `PlacedBalloon::paint_bounds`. These bounds
include control points, joined contours, tails, halos and the physical
transform. They are conservative. Use the actual path for containment.

## Find a strip in running text

A `:::strip` shares its text page with ordinary fragments. Start with
`Page::strips`, which includes isolated and floating strips. Use
`Page::comic` for a dedicated sheet. Numbering advances at the source
fence. The following in-memory example accepts a Comic Neue face as
its only file argument. A consumer can register the same bytes from
an application resource.

```rust
use postext_engine::{Document, Engine, Result};
use serde_json::json;

fn main() -> Result<()> {
    let mut engine = Engine::new();
    let data = std::fs::read(std::env::args_os().nth(1).expect("font")).unwrap();
    engine.register_font("Comic Neue", data)?;
    let source = r#"Before.

:::strip{split="* | *" width=65% type=figure id=daily caption="At sea."}
::panel
Ana: Land!
::panel
:::

See :ref{id="daily"}."#;
    let doc = Document::markdown(source).with_config(json!({
        "bodyText":{"fontFamily":"Comic Neue"},
        "captionStyle":{"fontFamily":"Comic Neue","position":"above"},
        "comics":{"lettering":{"fontFamily":"Comic Neue"}},
        "layout":{"layoutType":"single"}
    }))?;
    let snapshot = engine.compose(&doc)?;
    let target = snapshot.reference_location("daily").unwrap();
    let page = snapshot.page(target.page).unwrap();
    let (fragment, board) = page.strips().find(|(f, _)| {
        snapshot.reference_target("daily").unwrap().block == f.block
    }).unwrap();
    let placement = board.strip().unwrap();
    assert!(placement.caption_above);
    assert_eq!(placement.label.as_ref().unwrap().number.as_ref(), "1");
    assert_eq!(placement.caption.len(), fragment.lines.len());
    let first = &board.sheet().panels[0];
    assert_eq!(board.sheet().hit(first.bounds.center()), Some(first));
    let (balloon, ink) = board.balloons().next().unwrap();
    assert_eq!(balloon.balloon.plain_text(), "Land!");
    assert!(balloon.paint_bounds(ink).intersects(fragment.bounds));
    let range = snapshot.source(fragment.block).unwrap();
    assert!(source[range.bytes()].starts_with(":::strip"));
    Ok(())
}
```

`Fragment::bounds` and `Comic::sheet` use physical page coordinates.
The local artwork is already upright. Add `StripPlacement::offset`
to a point on `local` to reach the page. `flow_bounds` uses the
page's inline and block axes. `slot`, `caption` and `background` are
relative to that flow origin. For a vertical or mirrored page add
the origin **before** applying `PageStyle::flow_to_page`. Read
`Fragment::lines` for the physical caption glyphs. The legacy empty
line that reserves image height can be reconstructed from `slot`.
It owns no text, source position or caret stop.

The strip keeps its own visual contents and the true script range.
Its page retains the normal running heads, column layout and design
role. `display_list` includes both the figure and caption. Use the
caller-provided resource service for picture data as in the full-page
example. The public native types remain on the experimental SDK's
version line.

## Query a protected picture after reflow

A placed picture has two useful rectangles. `Image::bounds` is the
visible frame. Clip to that rectangle and draw the original image
at `Image::destination()`. The optional `crop` is expressed as a
fraction of the original source, including the authored crop. The
display list, CPU rasterizer, SVG and PDF paths already use that
mapping. A changed destination and crop can share the same file key.

For an ordinary illustration with `safeArea`, a whole-row height
change at fixed width can reduce the visible source. The protected
part stays visible. A natural picture without this permission
retains its original height. Resizing does not scale the figure
legend. Use `Fragment::lines` for its real caption and note text.

```rust
use postext_engine::{Chapter, Edit, Engine, OpenOptions, Result, Snapshot, vdt::Object};
use serde_json::json;

fn inspect(view: &Snapshot) {
    for page in view.pages() {
        for f in page.fragments.iter() {
            if let Some(Object::Image(pic)) = f.object.as_deref() {
                println!("{} {:?} {:?} {:?}", page.index,
                         pic.bounds, pic.destination(), pic.crop);
            }
        }
    }
}

fn main() -> Result<()> {
    let mut engine = Engine::new();
    let font = std::fs::read(std::env::args_os().nth(1).expect("font")).unwrap();
    engine.register_font("Comic Neue", font)?;
    let source = "Look :ref{id=\"wide\"}.\n\n:::strip{height=7cm}\n::panel\n::panel\n:::\n\n:::strip{height=11cm}\n::panel\n::panel\n:::";
    let config = json!({
        "page":{"sizePreset":"17x24","dpi":144},
        "bodyText":{"fontFamily":"Comic Neue","hyphenation":{"enabled":false}},
        "comics":{"lettering":{"fontFamily":"Comic Neue"}},
        "captionStyle":{"fontFamily":"Comic Neue"},"layout":{"layoutType":"single"}
    });
    let manifest = json!({"id":"view","name":"View","version":1,"locale":"en",
        "configVersion":postext_engine::CONFIG_VERSION,"markdown":"book.md","config":config,
        "resources":[{"id":"wide","kind":"bitmap","typeId":"figure",
            "createdAt":0,"updatedAt":0,"altText":"Shoreline",
            "bitmap":{"fileId":"coast.png","format":"png","width":3000,"height":1000},
            "safeArea":{"x":0.3,"y":0,"width":0.4,"height":1},
            "placement":{"position":"bottom"}}]});
    let doc = OpenOptions::default().from_parts(manifest,
        vec![Chapter::new("book.md", "", source)], Default::default())?;
    let mut session = engine.session(doc)?;
    let first = session.compose()?;
    let at = source.find(":ref").unwrap();
    let prefix = "Look at the coastline. ".repeat(9);
    let next = session.edit(Edit::new(&first, 0, at..at, &prefix))?.snapshot;
    inspect(&first);
    inspect(&next);
    Ok(())
}
```

With the repository's Comic Neue Regular, the body changes from
600.5669291338583 to 576.5669291338583 px. Layout only needs the
declared dimensions in this example. For rendering, supply
`coast.png` in the file map or through the configured resource
provider. The [in-memory publication test](tests/picture_growth.rs)
checks the protected subject in actual pixels.

## Query and edit a designed heading

One authored heading owns one semantic fragment, including when
several text elements, a panel and a rule are painted across the
page. `Page::heading_band(fragment_index)` looks up that design in
the current page. Multiple headings on a single page can each have a
band. `HeadingBand::bounds` covers its design frame. An element can
extend beyond that rectangle, for example to a bleed edge. Use
`HeadingBand::paint_bounds()` for conservative invalidation.

```rust
use postext_engine::{Location, Snapshot, vdt::HeadingContent};

fn read_titles(snapshot: &Snapshot) {
    for page in snapshot.pages() {
        for (index, fragment) in page.fragments.iter().enumerate() {
            let Some(design) = page.heading_band(index) else { continue };
            let at = Location { page: page.index, fragment: index };
            for (i, element) in design.elements.iter().enumerate() {
                let source = snapshot.heading_element_source(at, i);
                if let HeadingContent::Text { lines, .. } = &element.content {
                    for row in &fragment.lines[lines.clone()] {
                        println!("{} {:?} {:?}", row.text(), row.bounds, source);
                    }
                }
            }
        }
    }
}
```

The line range indexes the fragment's **visible** rows. Call
`Snapshot::paint` once per visible region. The painter already visits
the label's panel, positioned glyphs, images and rules in design
order. `HeadingBand::ordinary` retains the undisplayed lines used to
measure the underlying heading. Drawing those too would duplicate
the title. For reading order or navigation, use the fragment's block,
role and reference target. A generated chapter number can appear on
the page without a corresponding word in the Markdown.

`Snapshot::source` gives the ordinary heading interval, which can
end before the attribute list. `heading_element_source` resolves a
title, a placed attribute or a front matter field in its current
chapter. `line_source` gives the interval of one editable row. A
selection may start in one of those attributes, including after a
multibyte character. Use byte positions in `Position`. Convert through
the snapshot for UTF-16 clients. Preserve the old snapshot to read
the pre-edit geometry. Resolve the new page and fragment indices
after editing, including when a label wraps and moves the next
paragraph to a new page.

The direct API is a 0.1 preview. The in-memory band and its line
indices belong to a snapshot. The serialized exchange formats keep
their existing contracts. An unsupported element can leave a
diagnostic on its owning heading. Inspect diagnostics before sending
pages to production. Named section style inheritance, graphical
fidelity and each publication backend have independent checks in
[the migration record](../../migration/CONFORMANCE.md).

### Inspect a title link without a UI toolkit

```rust
use postext_engine::{Point, Snapshot};

fn inspect(view: &Snapshot, page: usize, point: Point) {
    if let Some(link) = view.heading_link_at(page, point) {
        let source = view.heading_element_source(link.location, link.element);
        println!("{} {:?} {:?}", link.href, link.bounds, source);
        if link.href.starts_with('#') {
            println!("{:?}", view.reference_location(link.href));
        }
    }
}
```

The point and hit rectangle use the physical page's document pixels.
The element index refers to the same snapshot as the returned location.
Text selection stays independent. The link area includes padding and
all lines. This query returns authored destinations, including relative
destinations, without following them. Check the host application's URL
policy before navigation. A missing internal target may have no location.

The VDT carries expanded destinations. An explicit image override
takes precedence over the underlying resource even when the value is
rejected. Match `HeadingContent::Text { origin, .. }` to distinguish
`HeadingText::Title`, `Attribute`, `Composite` and `Generated`. Use
`..` for fields the application does not need. Display list clients can
observe `Owner::HeadingElement` around an advanced element. Replaying
the existing drawing commands once still produces all the ink.

Tagged PDF and fixed readers retain interactive destinations. Print
profiles omit annotations. A standalone SVG can address the same sheet
and allowed external URLs. Cross-page links require a book context.
Reflow uses a single title, extra authored values and a full illustration
per source file, without page furniture or design-only actions.

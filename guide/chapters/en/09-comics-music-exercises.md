# Comics, musical scores, and interactive exercises {#comics lead="At first glance, a comic strip, a musical score, and a workbook seem worlds apart from a text engine. Yet all three share the same foundation: structured plain-text content to which Postext applies exact rules for lettering, engraving, and grading." summary="Comic strips and pages, Verovio music engraving, twelve exercise kinds, and SCORM"}

:index{term="Verovio (music engraving)"}One feature that distinguishes Postext from every conventional layout engine is its native fluency with publications that blend running prose with other visual languages: sequential comics, written music, and interactive learning materials. Across all three, the engine's core discipline stays intact: artwork and visual styles live in resources and configuration, while scripts, musical notes, and questions with answers live directly in the chapter Markdown.

## Comics: panels, speech balloons, and zero-retouch translation

In traditional comic production, translating a title into another language forces letterers to paint out words baked into artwork and manually re-letter every balloon inside a graphics editor. Postext flips that workflow on its head:index{term="comics"} by starting from **clean, text-free artwork**.

:index{term="comic strips"}On each illustration you annotate once its crop safe area, the mouth anchor of every speaking character, and the face regions balloons must avoid. You then write the script straight in the chapter using `:::page` (for a full comic page) or `:::strip` (for an inline or floating strip inside an article), slicing panels with compact grid syntax like `30 [30 | 20 | *] / *` and writing each line of dialogue cleanly (`editor: …`, `sfx: …`).

The engine letters:index{term="lettering"} every balloon at a uniform type size, shapes balanced oval silhouettes, aims each tail directly toward the speaker's mouth, joins consecutive utterances from the same character into double-lobed balloons, and **never shrinks the lettering** to cram a long translation. In Arabic or Japanese (manga) editions, it automatically flips panel progression right to left—and even sets vertical Japanese lettering—without modifying a single illustration.

The strip in :ref{id="guide-strip"} was lettered live as this chapter composed: its three artwork files contain zero embedded text, and all speech bubbles spring from three lines of Markdown.

:::strip{split="* | * | *" span=page placement=top caption="Comic strip lettered automatically by Postext. The three wordless panels are shared across every language; the speech balloons and sound effect come from three lines in this chapter's Markdown." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: The German translation runs one line long on page 212!
::panel{art=strip-screen}
designer: Relax—we adjust the paragraph, never the whole page.
::panel{art=strip-book}
sfx: THWACK!
:::

## Musical scores engraved straight from text

**Musical notation**:index{term="musical notation"} is likewise written directly inside chapters using fenced code blocks, just like programming listings. Postext supports four established formats used across the music world:

- **ABC:** terse, readable, and fast to type for melodies, method books, and songbooks.
- :index{term="musical notation!ABC and MusicXML"}**MusicXML:** the universal interchange format exported by MuseScore, Dorico, Sibelius, and Finale.
- **MEI:** the scholarly encoding standard for critical editions and musicology.
- **Humdrum:** widely adopted in harmonic analysis and choral repertoires.

Under the hood, Postext integrates **Verovio** (the Music Encoding Initiative's engraving engine) to engrave scores to the exact column measure, break long pieces cleanly into systems across columns and pages without ever slicing a staff, and emit pure vector glyphs paired with accessible text descriptions. Better still, the music engraver loads lazily only when a book actually includes notation, so a plain novel pays zero overhead.

The short melody below comes directly from six lines of ABC notation sitting inside this chapter file:

```abc {alt="Short melody in G major set in three-four time"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
```

## Exercises and workbooks: from paper to the digital classroom

:index{term="teacher's edition"}:index{term="answer keys"}Typesetting a workbook by hand is notoriously error-prone: fill-in blanks must match in length so they never give answers away, choices must keep consistent house styling, the back-of-book answer key must stay synced with every prompt, and the teacher's edition must overprint answers cleanly in accent ink.

In Postext, every activity is written inside a `:::exercise` … `:::`:index{term="exercises"} block in intuitive Markdown any teacher can read immediately. Task checkboxes (`- [ ]` / `- [x]`) create multiple-choice items; words wrapped in double brackets (`[[answer]]`) become evenly sized write-in blanks; arrows (`A -> B`) generate matching pairs. :ref{id="exercise-types"} surveys all **twelve exercise kinds** built into the engine, including auto-generated word searches, crosswords, and vertical column arithmetic.

The three blocks below are live exercises testing this guide. In PDF they print ready for pencil; in HTML and EPUB you can answer them and check your score immediately:

:::exercise{level=1}
Which item always belongs in Postext's configuration and never inside a chapter's Markdown?

- [ ] The wording of headings and body paragraphs
- [x] The colour of each part's opener band
- [ ] Which figure a sentence cites
:::

:::exercise{bank level=2}
Complete each sentence from the word bank. Two extra words are distractors:

1. A figure floats into the first free slot after its [[citation]].
2. The Knuth–Plass algorithm evaluates the [[whole]] paragraph.
3. A composed page relies on a named [[template]].

::bank[margin | column]
:::

:::exercise{level=2}
Match each output format with its natural publishing destination:

- PDF/X -> Commercial print press
- EPUB 3 -> E-book reader
- SCORM -> Learning platform
:::

## Answer keys, teacher's editions, and SCORM courses

:index{term="exercises!hints and solutions"}Every gradable activity feeds its **answer key** (including `:::hint` cues and `:::solution` explanations). One configuration switch chooses how solutions render: hidden, inline beneath each task, grouped at chapter end, gathered into a back-of-book `:::solutions` chapter, or overlaid in accent colour to generate a **teacher's edition** without duplicating a single chapter file.

In HTML and EPUB, students answer directly on screen with instant feedback and full screen-reader support. For learning platforms such as **Moodle**, the **SCORM**:index{term="SCORM"} exporter packages the book as a compliant course tracking visited pages, scores, and attempts while preserving the exact printed layout.

:::callout{type="try"}
Switch to the **HTML** tab along the top bar of the Sandbox and answer the three exercises on this page. Click *Check* to test interactive grading, then switch back to **PDF** to compare the printable workbook sheet.
:::

## Writing a comic strip in Markdown

Although :ref{id="guide-strip"} looks hand-lettered, its entire source takes eight lines: `split` divides the width into three equal panels (`* | * | *`), `::panel` links each text-free drawing, and each speaker resolves its mouth anchor:

```markdown {title="strip-sample.md"}
:::strip{split="* | * | *" span=page}
::panel{art=strip-proof}
editor: It runs one line long!
::panel{art=strip-screen}
designer: Adjust the paragraph.
::panel{art=strip-book}
sfx: THWACK!
:::
```

:index{term="comics!balloon styles"}Balloon shapes switch inline with braces next to the speaker—such as `maya{whisper}:` for whispers, `maya{thought}:` for thought clouds, `maya{shout}:` for bursts, or `caption:` for narrative boxes—without ever touching panel geometry or source art.

## Authoring exercises with hints and solutions

Each `:::exercise` block accepts difficulty badges (`level=1..3`), activity icons, a word bank (`::bank`), plus optional `:::hint` cues and `:::solution` answer-key explanations:

```markdown {title="exercise-sample.md"}
:::exercise{level=2}
Fill in: a paragraph breaks [[whole]].

:::hint
Recall how Knuth–Plass evaluates lines.
:::

:::solution
Knuth–Plass weighs every line in the
paragraph before committing break points.
:::
:::
```

## Shipping an educational book as a Moodle course

For curriculum authors and school publishers, turning a printed textbook into an online course traditionally meant rebuilding the same material twice. Postext's **SCORM** export preserves the exact book aesthetic—typefaces, vector diagrams, equations, engraved scores, and composed pages—while adding standard SCORM 1.2 / 2004 telemetry: visited-page progress, weighted exercise grading, retry limits, and keyboard-accessible feedback.

:::callout{type="concept" title="One manuscript, four educational products"}
From a single Markdown workbook you can ship simultaneously the **printed student book**, the **printed teacher's edition** with colour solutions, the **interactive EPUB 3**, and the **SCORM course** for virtual classrooms.
:::

## Customising comic, music, and exercise styles

All three specialised domains inherit your publication's visual identity through dedicated configuration blocks without modifying chapter text:

- **Comics (`comics`):** sets the single uniform lettering face and size (`lettering`), balloon themes (dialogue, thought, whisper, shout, and `sfx`), panel gutter thickness, and reading direction (`artDirection: "rtl"` for manga).
- **Music (`scoreStyle`):** selects the engraving font (Bravura, Leland, or Petaluma), staff height in millimetres, bar numbering, and inter-system spacing.
- **Exercises (`exerciseStyles`):** customises the numbered badge (square, rounded, or circular in the part colour), choice markers (circles, checkboxes, or letters), blank-line weight, difficulty pips, and word-bank framing.

As a result, a language workbook, a sight-singing method, or a graphic-novel imprint keeps effortless aesthetic consistency with the rest of your catalogue.

## Guided View in EPUB and external score import

:index{term="comics!EPUB Guided View"}When exporting a comic to fixed-layout EPUB 3, Postext uses exact panel coordinates to emit **Guided View** navigation: on phones and small tablets readers step panel by panel in exact reading order (Western or manga) without awkward pinch-zooming.

Similarly, full scores exported from MuseScore, Dorico, or Sibelius can be registered as `score` resources in MusicXML or MEI, cited via `:ref{id="…"}`, and numbered with captions and automatic multi-page system breaks.

## Mixing prose, comics, scores, and activities in one book

What makes these specialised blocks especially practical is that they never live in separate silos. A music conservatory textbook can explain harmonic cadence in two balanced columns, engrave a four-bar Bach chorale right beneath the explanation, float an annotated comic strip showing common sight-reading mistakes, and close the lesson with three auto-gradable ear-training exercises—all on the same baseline grid and using the same colour palette.

Because every one of those blocks resolves into the exact same Virtual Document Tree, numbering, running heads, cross-references, and analytical index entries work identically across all of them. When you switch the book's locale or print a teacher's edition with answers overlaid in accent ink, every panel balloon, staff measure, and exercise solution stays tightly synchronised with zero manual re-exporting.

With composed pages, comics, music, and interactive workbooks covered, Part IV moves from composition to delivery—starting with the live Sandbox workspace and Postext's four digital output formats.

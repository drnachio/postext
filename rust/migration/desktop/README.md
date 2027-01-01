# Desktop publication checks

The [reports](../results/validators/desktop/) of 31 December 2026 contain the names and hashes
of the inputs, the application versions and the results. Only use fresh
copies of trusted examples. Keep the documents, application-generated
previews and review metadata outside the repository.

## Recreate the Word and Acrobat inputs

From the repository root, with the fonts of the public presets available,
run the following against the native CLI. Choose a new output directory.

```sh
python3 -B rust/migration/desktop/replay.py /path/to/postext-native /tmp/postext-checks
```

This checks all nine input files against the hashes of the desktop run.
It packs the two languages of *Señales* from the checkout, omitting cached
layouts. The Word run used a fixed creation second on replay and the PDF
run used the Unix epoch. All nine files made by the 2.0.0 build matched
the native files used in the applications byte for byte. The replay
program stops on the first mismatch. It never starts an application.

### Microsoft Word for Windows

[Word 16.0.20625](../results/validators/desktop/word.json) opened each
of the five inputs, saved it under another name and reopened the copy.
On both opens compare the main text, other stories, text frames, tables,
images, paragraphs and pages. Export a PDF and check the first and last
page. All comparisons passed. The three short files have two pages each.
The editable and formatted Spanish magazine files have 50 and 69 pages
respectively. The latter has eight blank pages before sections that start
on a recto. The ordinary space in `24 €` permits a line break in Word.
All three native writers preserve U+00A0 when given a nonbreaking space.

The unedited returns gave no edits or comments on native import. On a
separate semantic copy, turn on tracking, replace `proofword` with
`revisedword`, comment on `cliff` and save. Word retained the revision
and the exact comment anchor on reopening. The original and revised
readings were verified using Word's revision ranges and the stored XML.
The hidden window did not allow the separate Accept and Reject commands.

```sh
# Run in the disposable replay directory. The second command edits the copy.
postext-native import-docx edited.docx source/proof.md --dry-run --json
postext-native import-docx edited.docx source/proof.md --json
postext-native import-docx edited.docx source/proof.md --json
```

The first application changed exactly the nine ASCII letters in
`proofword`. The comment was returned against offsets 21 to 26 in the
source. Repeating the import produced zero edits and identical Markdown.

### Adobe Acrobat Pro

[Preflight results](../results/validators/desktop/acrobat.tsv) use
Acrobat Pro 26.003 on macOS, with all corrections disabled. Each of the
four input files opened with two pages and 42 and 9 words. All passed the
PDF syntax check. The PDF/X-4 and PDF/A-4 profiles and the PDF/UA-1
syntax check reported no errors. The input hashes were unchanged.

This installation lacked the PDF/A-2u and PDF/UA-2 profiles. Its separate
PDF/A-2b check reported one discrepancy on the 2u file, the advertised
conformance letter U where this profile expected B. veraPDF 1.28.0 passed
2u and 2b on that file, UA-1 on the UA-1 document and both 4 and UA-2 on
the combined file. Keep those validator results separate from Acrobat
checks and from human reading order.

## Adobe InDesign

The [report](../results/validators/desktop/indesign.tsv) retains all 52
observations from InDesign 21.6.1.79 and 22.0.1.10 on one Mac. Each
application opened 13 native files, exported an IDML from each and then
opened that IDML. In both passes recompose, check overset stories and
cells, export a PDF proof and insert a character in the first nonempty
story. Close without saving the edit. The counts before the edit were
stable and the insertion worked on every pass. The local proof preset
was PDF/X-3:2002. No story or cell overflowed.

Use [roundtrip.jsx](../idml/roundtrip.jsx) with the absolute path of a
fresh directory as argument one and `proof` as argument two. Put only
the test IDMLs and their matching `Document fonts` folder in `input/`.
Use separate directories for different versions of the same family.
The script writes `report.tsv` and `roundtrip/` with the returned IDMLs,
PDFs, story lines, direction, composer, font status and edit counts.
The optional proof also reverses two conditions named `audience: …`
and exports another PDF before discarding the change.

Generate the input set with `postext-native idml FILE --fonts -o OUTPUT`.
The font directory must contain faces the author may supply. Use
`--offline --font-dir DIR` to select the exact faces for the language
controls.

| Files | Source and options |
| --- | --- |
| plain | [plain.md](plain.md) |
| composed | English `magazine-threaded-frames` cookbook bundle |
| arabic-reflow | [arabic.md](arabic.md), `--set direction=rtl --set locale=ar --lines reflow`, Noto Naskh Arabic body and Noto Kufi Arabic headings |
| vertical-reflow | [vertical.md](vertical.md), `--set locale=ja --set layout.writingMode=vertical-rl --lines reflow`, Noto Serif JP body and Noto Sans JP headings |
| japanese-keep, japanese-reflow | [punctuation.md](punctuation.md), same Japanese settings with `--lines keep` and `--lines reflow` |
| ruby-keep, ruby-reflow | [ruby.md](ruby.md), same two Japanese settings |
| versions | Spanish `teacher-and-student-textbook` cookbook bundle, original TrueType faces |
| student-active, student-all, teacher-active, teacher-all | Same book with each combination of `--variant student` or `teacher` and `--conditions active` or `all`, using the CFF control below |

The magazine kept the initial, the text around the pull quote and the
last lines of the columns. The Arabic title and body used right-to-left
paragraphs and stories. All 444 characters of the Japanese passage
appeared in order in 13 columns on each proof with no isolated leading
stop. The second IDML kept four ruby annotations, including per-character
and grouped readings. Both proofs printed them.

Two qualifications matter for the classroom book.

- The original TrueType run reported two unavailable entries for
  Source Serif 4 Regular on both opens. InDesign returned an unavailable
  CFF record with the same PostScript name. The proof embedded the
  supplied TrueType faces. With the [static Source Serif 4.004R OTFs](https://github.com/adobe-fonts/source-serif/releases/tag/4.004R)
  and unchanged Source Sans 3 TTFs all four combinations had zero
  missing fonts. This control does not resolve [#2830](https://github.com/drnachio/postext/issues/2830).
- Switching the conditions hid and restored the teacher notes, including
  after the second open. The edition variable and the exercise markings
  stay with the initially composed edition. **For students, generate a
  separate file with `--variant student --conditions active`.** The
  two-page student file omits teacher notes and answer markings. An
  all-conditions file is an editable master that contains teacher
  material. See [#2831](https://github.com/drnachio/postext/issues/2831).

### Orca with Evince on Linux

The [reader record](../results/validators/desktop/orca.json) covers ten
files in a disposable Debian 13 ARM64 guest on 31 December 2026. It
contains input SHA-256 digests, selected utterances and counts. We
recorded what Orca 48.1 sent to speech synthesis while navigating
Evince 48.1. Speech Dispatcher used a null audio sink. There was no
listening panel or test of pronunciation.

1. Recreate `ua1.pdf` and `a4-ua2.pdf` above. Generate the
   [mixed-direction examples](../CONFORMANCE.md#mixed-directions-in-the-native-pdf-2417)
   in both 1.149.1 and 2.0.0. Check the tagged text and the words
   Poppler extracts separately from the reader.
2. Start a clean X11 display and D-Bus session for each file. Enable
   the GTK accessibility bridge and turn off the Evince caret prompt
   in that test account. Start `orca --debug-file events.out -e speech`,
   open the file in Evince and activate its window. Use only disposable
   accounts and test documents as the debug file can contain screen text.
3. Press F7, Home, Ctrl+Home, Right and Left. Step down 19 times,
   press Ctrl+End and step up eight times. Allow about a quarter second
   per step. Inspect `SPEECH OUTPUT` in the debug file. Ignore timestamps,
   voice attributes and directional formatting controls when comparing
   the strings. Key echo and repeated output can vary with timing.
4. In a separate pass on each two-page proof inspect the page text and
   roles through AT-SPI. Navigate to the line ending in the amount on
   the first page, press End and step left by word.

Both two-page proofs announced the title, opening paragraph, individual
header names, two list items, the second page and its closing sentence.
Evince exposed one document frame, two pages and no heading, table or
cell roles. Orca joined each amount to its row name in the table. On
the last body line on page one it stopped at “and”. The AT-SPI page
text included “24 €.” and Ctrl+Left from the line end announced it.

The four paired specimens retained the source text in both tagged trees.
Orca spoke some English words in reverse order when English shared a
line with Hebrew and Arabic. Vocalised Arabic broke up. This affected
both writers. Three pairs had identical event sequences. The fourth
had an extra key echo on 1.x. This is a reader interoperability
limitation tracked in [#2832](https://github.com/drnachio/postext/issues/2832).
The result applies to this combination of reader and viewer.

### Comparing Linux viewers and a second PDF writer (#2832)

On 1 January 2027 the same Debian 13 ARM64 guest ran the checks above
with Orca 48.1 and AT-SPI 2.56.2. Alongside the two Postext proofs we
made a two-page tagged table with Cairo 1.18.4, Pycairo 1.27 and DejaVu
Sans. Recreate it in a test environment with Pycairo installed.

```sh
work=/tmp/postext-checks
python3 -B rust/migration/desktop/reader-control.py "$work/cairo.pdf"
for file in "$work/cairo.pdf" "$work/ua1.pdf" "$work/a4-ua2.pdf"
do
  pdfinfo -struct-text "$file"
done
```

All three logical trees have separate cells with the strings `Épreuves`,
`42`, `Abricot`, `18` in row order. The Postext page content also has
four separate marked cells in that order. Reuse the isolated desktop
procedure above for each viewer and file. Enable caret navigation with
F7 in Evince and Papers. In Papers and Okular click the document before
the Home sequence. After the last step record Select All and Copy in the
test display. Inspect platform roles and text separately from speech.

| Viewer | Page roles per two-page proof | Orca output on this path |
| --- | ---: | --- |
| Evince 48.1 | 2 | Reached the body and last sentence of all three files. Both data rows ran together as `Épreuves42` and `Abricot18` |
| Papers 48.3 | 0 | Reported the caret mode toast and keys. No body text |
| Okular 25.04.2 | 0 | Reported the window and controls. No body text or selection in this mode |

The rows already ran together in Poppler GLib 25.03.0 page text and
Evince's AT-SPI text. Evince exposed no table, cell or heading roles
in any of the three proofs. Papers copied exactly the text Evince
copied, including the joined rows. In Papers the selected text for
each of the four mixed-direction pairs was identical between Postext
1.149.1 and 2.0.0. Neither Papers nor Okular exposed page roles or
spoke the mixed-direction paragraphs with this sequence. These runs
do not establish what other accessibility tools or modes expose.

As a separate experiment, temporary copies of the Postext UA-1 file
added a space glyph after each row label or appended a space through
`ActualText` on its marked cell. Neither separated the words in
Evince. A nested `Span` carrying the padded `ActualText` made both row
labels disappear from the copied text and speech. All three experiments
had identical MuPDF pixels at 144 dpi. They were discarded. The writer
keeps the original tagged cells, searchable labels and Unicode mappings.
The [reader limitation](https://github.com/drnachio/postext/issues/2832)
still matters for accessible delivery.

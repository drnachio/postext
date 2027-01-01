# Desktop publication checks

The [reports](../results/validators/desktop/) of 31 December 2026 and 1 January 2027 contain the names and hashes
of the inputs, the application versions and the results. Only use fresh
copies of trusted examples. Keep the documents, application-generated
previews and review metadata outside the repository.

## Recreate the Word and Acrobat inputs

From the repository root, with the fonts of the public presets available,
run the following against the native CLI. Choose a new output directory.

```sh
python3 -B rust/migration/desktop/replay.py /path/to/postext-native /tmp/postext-checks
```

This checks all ten input files against the hashes of the desktop run.
It packs the two languages of *Señales* from the checkout, omitting cached
layouts. The Word run used a fixed creation second on replay and the PDF
run used the Unix epoch. All ten files made by the 2.0.0 build matched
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
five input files opened with two pages and word counts of 42 and 9.
All passed the PDF syntax check. The PDF/X-1a, PDF/X-4 and PDF/A-4
profiles and the PDF/UA-1 syntax check reported no errors. The input
hashes were unchanged.

On 1 January the two press proofs used the same source, title and
FOGRA39 profile. In Acrobat Pro 26.0032221, run **Verify compliance**
for PDF/X-1a:2003 on `x1a-2003.pdf` and PDF/X-4:2010 on `x4.pdf`,
then check each for PDF syntax errors. Use the profiles with checks
and no fixups. All four checks returned zero errors, warnings,
informational messages and fixes. The [full collection](../CONFORMANCE.md#what-is-checked-of-pdfx)
uses the project's own reader.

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

### Classroom font checks on 1 January 2027 (#2830)

The Spanish `teacher-all.idml` with the original TrueType faces was
byte-identical on the three desktops. Its SHA-256 starts with
`7e18fd50fb9dd788`. InDesign 21.6.1.79 and 22.0.1.10 on one Mac
returned two unavailable records for SourceSerif4-Regular on each
open. Their IDML identified an unavailable CFF face with the same
PostScript name. The Mac had another source of this family. On
Windows, InDesign 2025 Beta 20.4.0.59 reported neither Source Serif 4
nor Source Sans 3 available before opening the files. It then
reported the five supplied faces installed for the document and
zero missing entries on both opens. Neither machine required an
installation for the test. The computers also differ in application
version. These observations cannot isolate a single cause.

Use the `Document fonts` directory from `--fonts` alongside the IDML
and again alongside the re-export. Keep the two kinds of face in
separate test directories. For the second set, use the
[static Source Serif 4.004R OTFs](https://github.com/adobe-fonts/source-serif/releases/tag/4.004R)
with the same Source Sans 3 TTFs. This set had no missing entries
on any of the three desktops. Changing the outline format can move
a line even if both files identify the same family. Compare like
with like and check the page breaks after a change.

The Windows export-only run used High Quality Print. The two Mac
runs used PDF/X-3:2002. A per-character font query on Windows did
not return a usable face. We checked the actual PDF subsets against
the supplied files with PyMuPDF 1.27.2.3 and fontTools 4.63.0.
The [check](classroom-fonts.py) examines the embedded format and
the outlines of every nonempty glyph except `.notdef`, decomposing
composites. It ignores glyph numbers, subset prefixes and hints.
It does not certify character mappings or file identity.

| Classroom proofs | TrueType PDFs / subsets | CFF control PDFs / subsets |
| --- | ---: | ---: |
| InDesign 20.4.0.59 Beta | 12 / 84 | 20 / 120 |
| InDesign 21.6.1.79 | 4 / 28 | 12 / 72 |
| InDesign 22.0.1.10 | 4 / 28 | 12 / 72 |

All 404 subsets matched their respective faces. Replacing the
reference Regular face with Bold under the same filename failed the
check. Keep Adobe's missing-font warning. Removing font metadata can
mask a real substitution. Check the actual proof before delivery.

```sh
python3 rust/migration/desktop/classroom-fonts.py "$TTF" --serif ttf
python3 rust/migration/desktop/classroom-fonts.py "$OTF" --serif otf
# When using the mixed-language Mac directory, select the classroom file.
python3 rust/migration/desktop/classroom-fonts.py "$MAC" --serif ttf --pattern 'versions*.pdf'
```

### Switching classroom editions (#2831, #2843, #2844)

The original 31 December proofs switched the notes but retained the
opening edition's variable and answer shapes. InDesign 20.4 on
Windows also extended the visible teacher condition over the next
shared heading and instruction. Switching to the student hid 103
characters in the story, including 85 non-space characters in the
PDF. Neither the overset counts nor a comparison of the two opens
detected this. An empty `AppliedConditions` list only helped until
Adobe wrote the next IDML.

**Use `--variant student --conditions active` for learners.** The
all-conditions document is a master and may contain hidden answers.
For a compatible pair of classroom editions, the writer puts the
changed words, edition label and anchored answer shapes under their
audience conditions. The first shared range after a visible audience
paragraph belongs to both audiences. If the geometry cannot be paired
or the output mode cannot carry the anchors, check the warnings and
export each active edition separately.

Compare each proof with the *first*, unswitched proof of the intended
edition. Comparing two switched files or using the second open of
the old control as a reference can hide a regression. The old IDML
re-export moved the heading 2.8347 pt and teacher notes 8.1024 pt
left. Adobe retained all four insets for frames on a spread but only
one inset for frames in a story. Keeping the preferences on an object
style as well as the anchored frame preserves the intended positions.

The [classroom record](../results/validators/desktop/classroom.tsv)
covers the Spanish and English projects from
`cookbook/teacher-and-student-textbook`, with the CFF faces above.
All three desktops opened the same ten input files twice. Each open
had zero overset stories, overset cells and missing fonts. The
Mac script inserted a character and verified the increase of one in
the first editable story after each proof. The Windows run exported
without editing. Neither the edit nor a condition change was saved
into the input.

- In each version of InDesign, four three-page masters, two opens
  and two audience states gave 48 page images. All 144 pages matched
  the new writer's direct proof of the intended edition, both as text
  and as RGB pixels at 144 dpi. This includes toggling from a teacher
  copy to a student copy and the reverse. All 144 agreed in text
  with the former writer's direct proofs.
- Of the twelve direct master PDFs, eleven also matched the old
  writer pixel for pixel. On Windows the English teacher's page two
  changed 159 pixels around “Review”. Adobe exported “ Review the
  answers” as a separate PDF text object starting at 416.076 pt.
  The old continuous text advanced to 416.08133 pt. The largest
  difference in glyph origins was 0.00534058 pt. Text, faces, sizes
  and line breaks agreed. The difference was the same after reopening
  and switching to the teacher edition. The record preserves it.
- All twelve active deliveries (two pages each) kept the same text and
  pixels on reopening. The archive check also reads hidden stories.
  It found no conditional ranges or hidden answers in the active
  student deliveries. The English lesson uses “denser” twice before
  the gap. A third use is the answer.
- The six Spanish reflow inputs matched their unswitched controls
  and both opens agreed. Switching a reflow master changes the notes
  and leaves the original answer marks and label. The CLI reports
  `exercise.byAudience` and `variable.byAxis`. These are separate
  deliveries. The 144-page switch check excludes reflow.

Rebuild the ten files from the repository root with the five faces
listed above in a separate directory. Set `OLD` to the executable
from `e9f3194751`. The [input check](classroom-inputs.py) verifies the
input hashes for both writers and the current warnings and stories.
Use fresh destinations.

```sh
checks=rust/migration/desktop
python3 -B "$checks/classroom-inputs.py" "$OLD" "$FONTS" "$CONTROL" --original
python3 -B "$checks/classroom-inputs.py" "$NEW" "$FONTS" "$UPDATED"
for edition in teacher student
do
  cp "$CONTROL/input/$edition-flow.idml" "$UPDATED/input/$edition-flow-control.idml"
done
```

Run the [InDesign script](../idml/roundtrip.jsx) above on each
directory. For export-only runs, use `classroom` instead of `proof`
as the second argument and add `--without-edit` to the commands
below. This records initial family availability and leaves interaction
preferences alone.

```sh
python3 -B "$checks/classroom.py" "$CONTROL" "$UPDATED" --language es \
  --control-name es --candidate-name es --active-name es-active --reflow-name flow --measure
python3 -B "$checks/classroom.py" "$CONTROL" "$UPDATED" --language en \
  --control-name en --candidate-name en --active-name en-active --measure
```

The [comparison](classroom.py) checks for unchanged visible text,
answer counts and labels. It requires exact page dimensions and
pixels between new direct, switched and reopened proofs. Without
`--measure` it also requires identical pixels against the old writer,
so it flags the Windows difference above. With `--measure` the last
column records each changed page, pixel count and maximum absolute
glyph displacement in points against the old writer. `=` means equal
pixels and `-` means no old comparison. `switchChars` gives the two
post-switch story counts, one per open. The record omits the intermediate
PDFs and the test fonts.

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

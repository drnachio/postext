# Music notation

Verovio engraves plain-text notation at column width, splitting scores into **systems** (one staff line/block) so long pieces break across columns/pages. Styling lives in `scoreStyle` / `scoreStyles`.

## 1. Formats & fences

| Fence / ext | Format | Notes |
|---|---|---|
| ```` ```abc ```` / `.abc` | ABC 2.1 | Single-voice melodies & `w:` lyrics (**1 voice only**; `V:`/`%%score` ignored). |
| ```` ```musicxml ```` / `.musicxml` | MusicXML 4.0 | Dorico/Sibelius/Finale/MuseScore; unzip `.mxl` first; keep external. |
| ```` ```mei ```` / `.mei` | MEI 5 | Scholarly/early music (Verovio native). |
| ```` ```humdrum ```` / ```` ```kern ```` / `.krn` | Humdrum `**kern` | Chorales/4-part harmony; tab-separated spines, bass first (preserve tabs). |

Plain ```` ```xml ```` stays code; `{listing}` renders as code; `scoreStyle.enabled: false` disables fences.

```markdown
```humdrum {#ex-cad style="small" alt="Four-part cadence in G major"}
**kern	**kern	**kern	**kern
*clefF4	*clefGv2	*clefG2	*clefG2
*k[f#]	*k[f#]	*k[f#]	*k[f#]
*M4/4	*M4/4	*M4/4	*M4/4
4GG	4B	4d	4b
4D	4d	4f#	4a
=	=	=	=
1GG	1B	1d	1g
==	==	==	==
*-	*-	*-	*-
```
```

- **Attrs:** `id`/`#id`, `alt` (def embedded title+composer e.g. ABC `T:`/`C:` or MusicXML `<work-title>`/`<creator>`, unprinted), `style` (`scoreStyles`), `listing`. Unnumbered; breaks between systems; snaps next para to grid.

## 2. Numbered examples: `score` resources

```json
{ "id": "ex-cadence", "typeId": "example", "kind": "score", "caption": "Authentic cadence in G major",
  "file": "resources/ex-cadence.musicxml" }
```
Inline: `"score": { "format": "abc|musicxml|mei|humdrum", "source": "...", "styleId": "small" }`.
`typeId: "example"` uses localized **Example** (`{h1}.{n}`); embed `::resource{id="ex-cadence"}`, cite `:ref{id="ex-cadence"}`. Resource scores float whole (single-page); multi-page belongs in fences. CLI `postext pdf chapters/ --resources res/` auto-imports `.abc`/`.musicxml`/`.mei`/`.krn`.

## 3. Configuration: `scoreStyle` & `scoreStyles`

`ScoreStyleConfig` (`scoreStyle`) sets defaults; `NamedScoreStyleConfig` (`scoreStyles[]`) adds `id`, `name?` and overrides any field:
- `enabled` (`boolean`, def `true`): `false` renders fences as listings.
- `staffSize` (`Dimension`): 5-line height (school 6-7mm, textbook 5-6mm, running 4-5mm, hymnal 4mm).
- `musicFont`: `'Bravura'` | `'Leland'` | `'Petaluma'` (jazz) | `'Leipzig'` | `'Gootville'`.
- `textFont`: lyrics/directions face (def body; wide syllables auto-scale).
- `spacing`: horizontal density (`>1` spreads, `<1` packs). `barNumbers`: `'none' | 'system' | 'every'`.
- `systemGap`, `marginTop`, `marginBottom`: `Dimension`. `color`: `ColorValue` (def body text).
- `minSystemsAtBreak`: min systems kept at break (`< 2 * minSystemsAtBreak` moves whole).

## 4. Porting, outputs & traps

- Detect staves/music fonts (`Bravura`/`Maestro`/`Opus`/`Petrucci`/`Sonata`); prefer MusicXML/MEI, hand-key ABC/Humdrum, or proof OMR. Rastral height -> `staffSize`; tune `spacing` for bars/system (source breaks ignored).
- **Outputs:** Vectors in Canvas/HTML/EPUB (inline SVG) and tagged PDF (`Figure`+alt). Word `semantic`/`formatted` keep source in *Postext Source* content control for `import-docx`; `--variant facsimile` exports images.
- **Traps:** 1-voice ABC only; tabs->spaces breaks Humdrum; embedded titles feed `alt` only; Verovio (~3.7 MB) loads lazily.

# Diagrams and charts as code (postext ≥ 1.120)

Postext draws flowcharts, sequence, state, class and entity–relationship
diagrams, pie, XY and quadrant charts, Gantt charts, timelines, mind maps,
Git graphs and user journeys from **Mermaid** source in the Markdown, and
graphs from **Graphviz DOT**, **D2** and **PlantUML** (≥ 1.133, §1b). The drawing is Postext's own (no browser, no Mermaid runtime),
vector in every output, set in the book's fonts and styled by `diagrams`
(configuration.md §18c), never by the Markdown.

When porting, a diagram that the source shows as a picture but that is
plainly boxes and arrows (a process, a protocol, a data model, a simple
chart) is better rewritten as Mermaid: it then follows the book's typeface,
colours and edition (one-colour print, ink-only) instead of carrying the
look of the tool that drew it. Keep as pictures the diagrams that are
illustrations (perspective, artwork, maps, photos with labels).

## 1. Types

| First line | Drawn as |
|---|---|
| `flowchart TD|LR|BT|RL`, `graph …` | boxes in every Mermaid shape, labelled and chained edges, `&` fans, subgraphs |
| `sequenceDiagram` | participants/actors, messages, activations, notes, `loop` `alt` `opt` `par` `critical` `break` `rect`, `autonumber` |
| `stateDiagram-v2` | states, `[*]`, composite states, `<<choice>>` `<<fork>>` `<<join>>`, notes |
| `classDiagram` | members, relations and cardinalities, `namespace`, `<<annotation>>` |
| `erDiagram` | entities with attributes and PK/FK, crow's-foot relations |
| `pie` | slices with their share, percent in the book's language |
| `xychart-beta` | bar and line series |
| `quadrantChart` | quadrants, points, axis labels |
| `gantt` (≥ 1.133) | sections, tasks with ids/`after`/durations/dates, `done` `active` `crit` `milestone`, `dateFormat`, `axisFormat` (strftime), `tickInterval`, `excludes weekends`/weekdays/dates, `weekend friday`; axis labels in the book's language; column width |
| `timeline` (≥ 1.133) | `section`s, `period : event : event`, continuation lines `: event`; across, or down the page when narrow |
| `mindmap` (≥ 1.133) | indent tree, shapes `[ ]` `( )` `(( ))` `)) ((` `) (` `{{ }}`, `:::class`; two-sided tree; `::icon()` warns `styleIgnored` |
| `gitGraph` (≥ 1.133) | `commit` (id, tag, type), `branch` (order), `checkout`/`switch`, `merge`, `cherry-pick`; `LR`, `TB:`, `BT:` |
| `journey` (≥ 1.133) | `section`s, `task: score: actor, actor` (1–5), actor key |

Any other Mermaid type (`sankey-beta`, `block-beta`, `packet-beta` …)
prints as an empty box with a `diagram` warning (`typeUnsupported`): keep
those as pictures, or as code with `{listing}`.

## 1b. Graphviz DOT, D2 and PlantUML (postext ≥ 1.133)

The fence language picks the reader; each draws with the same engine,
fonts and themes as Mermaid.

| Fence | Reads | Drawn as |
|---|---|---|
| `dot`, `graphviz` | `digraph`/`graph`, chains, `node`/`edge` defaults, `label` `shape` `style` `color` `fillcolor` `fontcolor` `dir` `arrowhead` `arrowtail` `taillabel` `headlabel` `minlen` `rankdir`, record/HTML labels as text, `cluster_*` subgraphs as groups | flowchart (default shape ellipse) |
| `d2` | shapes + labels, `shape` (incl. `sql_table`/`class` as row boxes), `->` `<-` `<->` `--` with labels and chains, containers, `direction`, `style.fill/stroke/stroke-dash` | flowchart |
| `plantuml`, `puml` | sequence (participant kinds, `as`, `->` `-->` `->>` `->x`, `++`/`--`, `activate`, `return`, notes, `alt`/`else`/`loop`/`opt`/`par`/`group`, `box`, `autonumber`) and class (`class` `abstract` `interface` `enum`, `<<stereotype>>`, members, `{static}` `{abstract}`, relations with multiplicities and labels, `extends`/`implements`, `package`, notes) | sequence / class |

Unread lines → `syntaxError` with the line; the source tool's own look
(DOT `fontname`, `skinparam`, D2 `style.font-size`) → `styleIgnored`;
other PlantUML kinds (activity, use case, state, component, mindmap,
gantt) → `typeUnsupported`. Warnings carry `format`. Graphviz layout
attributes (`rank`, `nodesep`, ports) are not followed.

`diagrams.inputs` (default all four) lists the languages drawn; a fence
in a language left out prints as code. Port a manual whose `dot` blocks
are listings to read with `inputs: ['mermaid']`.

## 2. In the text: a fence

````markdown
```mermaid {caption="How an order is handled" #fig:order}
flowchart TD
  A[Order received] --> B{In stock?}
  B -->|yes| C[Pack and ship]
  B -->|no| D[Order from supplier] --> C
```
````

| Attribute | Effect |
|---|---|
| `caption="…"` | numbered resource of `diagrams.resourceType` (default `figure`), floats like figures |
| `#fig:id` / `id=…` | id for `:ref`; else `diagram-<hash of the source>` |
| `type=…` | another resource type (`type=scheme`) |
| `placement=here|top|bottom|auto|paragraph` | as for resources |
| `size=page` | spans the text block |
| `width=60%` / `width=8cm` | narrower than the column |
| `align=left|center|right` | when narrower |
| `alt="…"` | alt text; default: a description written from the diagram |
| `theme=…` | another theme for this diagram |
| `nudge="A:1.5,-0.5 B:0,2"` | ≥ 1.134 layout hints: node `A` moved 1.5 em right and 0.5 em up from where the layout puts it (em of the node labels); written by dragging the box in the Sandbox (Design mode) |
| `reveal=steps|none` | ≥ 1.134 a sequence diagram one message at a time in the HTML output, or whole (over `diagrams.stepReveal`) |
| `listing` | stays a code listing |

No caption: unnumbered, `placement: here`, set where it is written. A
diagram can also be a stored resource: `{ kind: 'diagram', diagram: {
format: 'mermaid', source, theme?, nudge?, reveal? } }` placed with
`::resource` (`nudge` there is `{ A: { x: 1.5, y: -0.5 } }`).

Links (≥ 1.134): a node's `click A "https://…" "tooltip"` (also `click A
href "…" "…" _blank`, DOT `URL`/`href`, D2 `link`) makes the node a link in
the HTML output, the EPUB (both renditions) and the Folio, the tooltip its
title; `#id` targets an anchor or resource of the book. Callbacks are not
run (their tooltip stays); scripts (`javascript:`) are dropped. Print and
PDF are unchanged. When porting a web manual whose diagrams link to its
pages, keep the `click` lines: the HTML and EPUB editions keep the links.

Layout hints: only graph diagrams (flowchart, state, class, ER, and DOT/D2
graphs) take them. A hint survives edits that keep the node's id; one whose
node is gone is dropped with a `staleHint` warning. Port the source's own
manual placements only when the computed layout reads clearly worse.

A diagram is never split across columns or pages. With `diagrams.fit:
'column'` (the default) it is scaled down to its column's width and, from
1.120.1, to the page's height with its caption; a source whose labels wrap
in a longer language comes out smaller, so check `textTooSmall`.

## 3. Mapping a source's diagram style

1. Pick the theme nearest the source: `book` (body font, text colour, thin
   lines, no fills), `classic`, `ink` (black lines, one-colour print),
   `blueprint`, `sketch`; or Mermaid's own (`mermaid-default`,
   `mermaid-neutral`, `mermaid-dark`, `mermaid-forest`, `mermaid-base`)
   when the book shows diagrams as on the web.
2. Set what differs in `diagrams` (`font`, `node`, `edge`, `group`,
   `note`, `spacing`, `textColor`, `background`, `palette`), and per type in
   `diagrams.types.<flowchart|sequence|state|class|er|pie|xychart|quadrant>`.
3. Colour by meaning with classes: the Markdown writes `A:::critical` or
   `classDef critical`, the config gives `critical` its look in
   `diagrams.classes`. Never copy `style A fill:#…` lines into the port:
   under `sourceStyles: 'classes'` (default) they are dropped with a
   warning.
4. More than one look in a book (a handout style next to the main one):
   `diagramThemes` entries that `extends` a theme, picked per fence with
   `theme=…`.

## 4. Checks

`diagram` warnings name the resource and a `problem`: `syntaxError`
(a line was left out), `typeUnsupported`, `styleIgnored`, `unknownClass`,
`unknownTheme`, `chartDataMissing`, `scaled` (under `diagrams.minScale`,
0.75 — use `size=page`, split it, or turn `LR` into `TD`), `hairline` and
`textTooSmall` (under `diagrams.print`), `staleHint` (≥ 1.134, a `nudge`
naming a node the diagram lost). A port ends with none of them.

Iterate on each diagram by itself before building the book (postext ≥ 1.136):

```bash
postext diagram my-book --id fig:login --json --check-only   # scale in its column, printed mm, min stroke/text pt, warnings
postext diagram my-book --id fig:login -o /tmp/login.png --dpi 150   # look at it; -f pdf for the print size
postext diagram my-book --all --check-only --json --fail-on syntaxError,scaled,hairline,textTooSmall,staleHint
```

It draws in the book's fonts, `diagrams` and themes at the width of the
column the figure prints in (`--width page` for `size=page`), fitted to the
page with its caption as the book fits it, and reports the same `problem`s,
fields and lines as `postext check` — in a fraction of a second. Turn `LR`
into `TD` while `scaled` comes back; `--nudge B:1.5,-1` tries a layout hint
without writing it; the entry's `nodes` (boxes in px) and `em` say where a
hint would move a box. Exit 3 when a diagram does not draw.

Books stored with config rules ≤ 23 whose text holds a `mermaid` fence are
opened with `diagrams.enabled: false` (listings, as before); set it `true`
to draw them. Books stored with rules ≤ 24 whose text holds a `dot`,
`graphviz`, `d2`, `plantuml` or `puml` fence are opened with
`diagrams.inputs: ['mermaid']`.

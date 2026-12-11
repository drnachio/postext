# Diagrams and charts as code (postext ≥ 1.120)

Postext draws flowcharts, sequence, state, class and entity–relationship
diagrams and pie, XY and quadrant charts from **Mermaid** source in the
Markdown. The drawing is Postext's own (no browser, no Mermaid runtime),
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

Any other Mermaid type (`gantt`, `timeline`, `mindmap`, `gitGraph` …)
prints as an empty box with a `diagram` warning (`typeUnsupported`): keep
those as pictures, or as code with `{listing}`.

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
| `listing` | stays a code listing |

No caption: unnumbered, `placement: here`, set where it is written. A
diagram can also be a stored resource: `{ kind: 'diagram', diagram: {
format: 'mermaid', source, theme? } }` placed with `::resource`.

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
`textTooSmall` (under `diagrams.print`). A port ends with none of them.

Books stored with config rules ≤ 23 whose text holds a `mermaid` fence are
opened with `diagrams.enabled: false` (listings, as before); set it `true`
to draw them.

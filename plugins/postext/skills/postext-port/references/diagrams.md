# Diagrams and charts as code

Native vector rendering (no browser/Mermaid runtime) in book fonts, ink, and `diagrams` theme across Canvas, HTML, PDF, and EPUB. **JATS XML omits fenced diagrams (don't `:ref` them in JATS; use a `kind: "svg"` resource for JATS `<fig>`), and semantic/formatted `postext docx` warns `docx.resourceMissing` on fences (use a `kind: "diagram"` resource or `--variant facsimile`).** Keep illustrations, maps, and labelled photos as picture resources.

## 1. Supported languages & types

- **Mermaid** (```` ```mermaid ````, all 13 `DiagramTypeName`): `flowchart` (`TD|LR|BT|RL`, `graph`, subgraphs, `&`, `click`; 1.148+: subgraph `direction LR` inside `TB` honoured even with edges crossing out (laid out as a block, edges run on to the node), `~~~` ranks/aligns only (no route, no room); `T1 ~~~ T2` between subgraph ids stacks tiers; portrait single column: <=4–5 boxes per `LR` row before `scaled`, else `TB` with short `LR` subgraphs or `size=page`), `sequence` (`sequenceDiagram`, `loop/alt/opt/par/critical/break/rect`, `autonumber`), `state` (`stateDiagram-v2`, `[*]`, `<<choice|fork|join>>`), `class` (`classDiagram`, `namespace`), `er` (`erDiagram`), `pie`, `xychart` (`xychart-beta`), `quadrant` (`quadrantChart`), `gantt` (`after`, `dateFormat/axisFormat/tickInterval/excludes/weekend`), `timeline`, `mindmap` (`:::class`; `::icon()`->`styleIgnored`), `gitgraph` (`gitGraph`), `journey`. Unsupported (`sankey-beta`, `block-beta`, `packet-beta`...) warn `typeUnsupported`.
- **Other inputs** (`diagrams.inputs`, def `['mermaid','dot','d2','plantuml']`; omitted->code): `dot/graphviz`->flowchart (`cluster_*`, `URL/href/tooltip`; `rank/nodesep`/ports ignored); `d2`->flowchart (`sql_table/class`, containers, `direction`, `style.*`, `link/tooltip`); `plantuml/puml`->sequence & class only (`typeUnsupported` else).

## 2. Fences, resources & links

````markdown
```mermaid {caption="Order flow" #fig:order size=page align=center note="v2"}
flowchart TD
  A[Order] --> B{In stock?} -->|yes| C[Ship]
  B -->|no| D[Restock] --> C
```
````

- **Attrs:** `id/#id` (`:ref`, def `diagram-<hash>`), `caption` (float of `diagrams.resourceType`, def `figure`; absent->`here`), `type note alt placement=here|top|bottom|auto|paragraph size=page/span=page width=60%|8cm|0.6 align=left|center|right|start|end theme nudge="A:1.5,-0.5"` (em; missing->`staleHint`), `reveal=steps|none listing`.
- **Resource:** `{ kind:"diagram", typeId:"figure", caption, diagram:{ format, source, theme?, nudge?, reveal? } }` via `::resource{id="..."}`.
- **Links/splits:** `click/URL/href/link` work in HTML/EPUB/Folio (`#id` links; callbacks/`javascript:` dropped). Never splits across pages/columns.

## 3. Configuration: `diagrams`, `diagramThemes` & `diagramStyle`

Cascade: theme (`book classic ink blueprint sketch mermaid-default|neutral|dark|forest|base`) -> `diagrams` -> `diagrams.types.<DiagramTypeName>` -> fence `theme`.

- **`DiagramsConfig` (`diagrams`):** `enabled inputs` (`DiagramInput[]`), `theme resourceType fit` (`'column'|'natural'`), `minScale` (`0.75`), `align` (`'left'|'center'|'right'`), `classes` (`DiagramClassConfig[]`), `types sourceStyles` (`'classes'|'ignore'|'honour'`, def `'classes'`->`styleIgnored`), `print` (`{ minStrokeWidth?, minTextSize?, thickenStrokes? }`, `0.25pt`/`6pt`/`true`: 1.148+ a column-scaled diagram draws sub-`minStrokeWidth` strokes at it, no `hairline`; rules<28 pinned `false`), `stepReveal`, + `DiagramStyleLayer`.
- **`DiagramThemeConfig` (`diagramThemes[]`):** `id name extends sketch grid` (`{ color?, step? }`), `classes types sourceStyles`, + `DiagramStyleLayer`.
- **Mermaid `%%{init: …}%%`** (1.146): read on one line or over several (GitHub/Obsidian/LLM style), before `%%` comments; its `theme`/`themeVariables` follow `sourceStyles` (`styleIgnored` under the book look). Unclosed `%%{` is a comment line only.
- **`DiagramStyleLayer`:** `textColor background palette`, `font` (`DiagramFontConfig`: `family size labelSize titleSize weight titleWeight`), `node` (`DiagramNodeConfig`: `fill stroke strokeWidth radius paddingX paddingY maxWidth textColor shadow dash`), `edge` (`DiagramEdgeConfig`: `color width routing` `'orthogonal'|'spline'|'straight'`, `cornerRadius arrowHead` `'filled'|'open'|'line'`, `capSize labelBackground textColor`), `group` (`DiagramGroupConfig`: `fill stroke strokeWidth textColor padding radius dash titleAlign` `'left'|'center'`), `note` (`DiagramNoteConfig`: `fill stroke textColor`), `spacing` (`DiagramSpacingConfig`: `node rank`).
- **`DiagramClassConfig` (`classes[]`):** `id name`, `node` (`fill stroke strokeWidth textColor dash fontWeight`), `edge` (`color width dash`).
- **`DiagramStyleConfig` (`diagramStyle`):** `singleInk inkColor inlineFonts`.
- **Legacy:** `configVersion<=23` + `mermaid`->`diagrams.enabled: false`; `<=24` + DOT/D2/PlantUML->`diagrams.inputs: ['mermaid']`.

## 4. Verification, CLI & WebMCP

- **Warnings (`kind:'diagram'`, `problem`, `format`):** `syntaxError typeUnsupported styleIgnored unknownClass unknownTheme chartDataMissing scaled` (`TD`/`size=page`/split), `hairline textTooSmall staleHint`. Target: 0.
- **CLI (`postext diagram`, exit 3):** `postext diagram book/ --all -o out/ --svg-fonts embed --pad 2mm --background paper --check-only --json --fail-on syntaxError,scaled,hairline,textTooSmall,staleHint` (`-f svg|pdf|png|webp|jpeg --id --index --lang --width --fit --theme --nudge --dpi --quality --pattern --strict --watch --design`).
- **WebMCP (`sandbox_render_diagram`):** By `id` (+`chapter`) or `source`+`format` (`nudge`, `output:"png"|"svg"`) -> `scale printedMm minStrokePt minTextPt nodes em warnings` + PNG or raw SVG.

# Geometrie, Anker, Marken und Seitenbearbeitung {#geometria-edicion lead="Einen Markdown-Bereich in exakte Seitenpixel zu übersetzen – und umgekehrt jeden Klick oder Tastenanschlag zurück in den Quelltext – macht Markierungen, Kommentare, revisionsfeste Notizen und direktes Schreiben auf der gesetzten Seite möglich." summary="Geometrie-API, revisionsfeste Anker, sieben Korrekturmarken und direkte Seitenbearbeitung"}

:index{term="Integration!Geometrie und Anker"}Eine der stärksten Eigenschaften von Postext ist sein lückenloses Gedächtnis: Jede Zeile im `VDTDocument` kennt genau ihre UTF-16-Indizes im ursprünglichen Markdown. Auf diesem Fundament verwandeln vier unabhängige, kombinierbare Module – Geometrie, Anker, Marken und Bearbeitung – statische Seiten in voll interaktive Flächen, sowohl im `postext-viewer` als auch auf Ihrem eigenen Renderer.

## Zwischen Markdown und Seite übersetzen

Die sechs zentralen Geometriefunktionen exportieren `postext` und `postext/geometry`. Sie arbeiten rein lesend, lösen nie einen Neuumbruch aus und nutzen exakt dieselbe Positionsrechnung wie Canvas-, HTML- und PDF-Renderer. Deshalb funktionieren sie ohne Sonderlogik bei Blocksatz, Silbentrennung, bidirektionalem Text, Vertikalsatz, Initialen, gedrehten Vorlagenrahmen sowie Comic-Sprechblasen auf jeder Seite, wie :ref{id="dev-geometry-anchors"} zeigt.

Zwei dieser Funktionen übersetzen einen Markdown-Bereich oder eine Cursorposition in präzise Seitenkoordinaten (`rangeRects`, `caretRect`), während drei Gegenstücke jeden Mausklick oder Fingertipp zurück auf Zeichen-, Wort- oder Absatzebene abbilden (`caretAt`, `wordAt`, `blockAt`) – ergänzt um `caretNear` für Klicks in den Stegen. Alle sechs Abfragen laufen direkt auf dem `VDTDocument` in Mikrosekunden, selbst bei schnellem Ziehen mit 60 Hz flüssig im Browser.

### Boxen aus Bereichen: `rangeRects` und `caretRect`

`rangeRects()` liefert pro zusammenhängendem Zeilenstück im Bereich ein `TextRect`-Objekt, geordnet nach Seite und logischer Lesereihenfolge. Überquert eine Auswahl einen Seitenumbruch, mehrere Spalten oder mischt Arabisch und Deutsch in derselben Zeile, erhalten Sie stets ausschließlich die echten visuellen Zeilenstücke. Jedes dieser Fragmente enthält:

- **`rect`:** die achsenparallele Begrenzungsbox im Bogen – ausreichend für ungedrehte horizontale Seiten.
- **`quad`:** die vier exakten Ecken des Polygons entlang der Schreibrichtung – unverzichtbar für Vertikalsatz, gedrehte Rahmen und schräge Sprechblasen.
- **`baseline` und `fontSize`:** das genaue Grundliniensegment (ideal für Unterstreichungen) sowie den Schriftgrad dieses Stücks in Pixeln.

Für eine Schreibmarke zwischen zwei Zeichen gibt `caretRect()` eine `CaretLine` (`from` und `to`) bereits passend zur Rahmen- oder Schreibrichtung zurück. An einem automatischen Zeilenumbruch – oder einer bidirektionalen Grenze – entspricht derselbe Index zwei sichtbaren Orten: Zeilenende und nächster Zeilenanfang. Die Eigenschaft `affinity` (`'upstream'` oder `'downstream'`) klärt, an welcher Seite der Cursor haftet; speichern Sie sie stets mit dem Index, damit die Schreibmarke beim Neuzeichnen nicht springt.

### Vom Seitenpunkt zum Text: `caretAt`, `wordAt` und `blockAt`

In Gegenrichtung werten drei Funktionen Klicks bei Bogenkoordinaten `(x, y)` in abgestufter Körnung aus:

- **`caretAt()`** findet die nächstgelegene Zeichengrenze samt `affinity` und `blockId`. In leeren Stegen gibt es `null` zurück; wünschen Sie selbst außerhalb der Spalte immer den nächsten Textpunkt, nutzen Sie `caretNear()`.
- **`wordAt()`** weitet diesen Punkt über `Intl.Segmenter` in der Dokumentsprache (auch Chinesisch und Japanisch) auf das ganze Wort aus, bleibt innerhalb des Blocks und klammert anliegende Markdown-Zeichen wie `**` oder `_` aus.
- **`blockAt()`** liefert den gesamten Bereich des getroffenen Absatzes oder Blocks, selbst über Spalten- oder Seitenumbrüche hinweg – ideal für absatzbezogene Kommentare.

Alle Abfragen achten auf Feinheiten der Typografie: Ein Klick auf linke oder rechte Hälfte einer Initiale setzt den Cursor davor oder dahinter, hängende CJK-Interpunktion landet hinter dem Zeichen, und bei überlappenden Rahmen gewinnt der oberste.

:::callout{type="syntax" title="Angeklicktes Wort auf einem Canvas markieren"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### Präzise Cursor-Haltepunkte und mehrkapitelige Bücher

Alle Funktionen teilen ein einheitliches Modell möglicher Cursor-Positionen: Es berücksichtigt echtes *Kerning* Zeichen für Zeichen, deckt die volle Höhe neben Initialen ab, betritt `:chip[…]`-Marken, durchläuft Übungsaufgaben sowie Auswahloptionen und dreht in Titelbändern oder Sprechblasen sauber mit. Tabellenzellen, *Ruby*-Glossen und automatische Aufgabennummern bleiben dagegen bewusst cursorfrei.

Zieht eine zusammengesetzte Seite Inhalte aus einem Nachbarkapitel heran, trennen die Optionen `ownChapter` und `chapter` eindeutig, zu welcher Markdown-Datei jeder Bereich gehört. Zudem bietet `postext/geometry` Bausteine wie `moveCaret()` und `blockFrameMatrix()` für eigene Pfeiltasten-Navigation auch in RTL- und Vertikalsatz.

## Anker, die Überarbeitungen überleben

Ein nackter Zahlenbereich `{ start, end }` stimmt nur so lange, wie darüber kein Komma geändert wird. Fügt die Autorin am Kapitelanfang zwei Zeilen hinzu, rutschen sämtliche späteren Kommentare auf falsche Wörter.

Das Modul `postext/annotate` löst dies mit reinen String-Funktionen – ohne DOM, ohne Canvas und identisch in Browser, Worker und Server. Statt bloßer Indizes speichern Sie einen **Textanker**:index{term="Textanker"} aus `textAnchor()`. Dieses kleine JSON-Objekt merkt sich Originalbereich, exakten Text sowie bis zu 32 Zeichen Kontext davor und danach (`before`, `after`), stets sauber ohne Zerschneiden von UTF-16-Surrogatpaaren. Auch leere Bereiche (`start === end`) für Einfügepunkte oder Lesezeichen werden unterstützt.

Beim Öffnen einer überarbeiteten Fassung ruft Ihr System `resolveAnchor()` auf. Die Suche läuft deterministisch von streng nach flexibel: zuerst Prüfung der alten Position, dann Suche mit vollem Kontext, danach schrittweise Halbierung des Kontexts (16, 8, 4 Zeichen pro Seite) und zuletzt – bei nichtleeren Bereichen – Suche nach dem Fragment allein. Bei Gleichstand rät Postext niemals: Gibt es mehrere Treffer auf der aktiven Stufe, bricht es ab und liefert bis zu 64 Kandidaten. :ref{id="dev-anchor-states"} fasst die vier Status und den empfohlenen Umgang damit zusammen.

### Kontrollierte Änderungen anwenden: `applyEdits` und `mapOffset`

Ändert Ihre eigene Anwendung den Text – etwa beim Annehmen von Korrekturvorschlägen –, müssen übrige Anker nicht blind neu gesucht werden. `applyEdits()` wendet eine Liste nicht überlappender Änderungen in einem Durchgang an und liefert neues Markdown, sämtliche nachgeführten Anker (mit `touched`-Flag, falls ein Edit den Ankertext selbst traf) sowie eine JSON-serialisierbare `OffsetMap`.

Mit dieser Karte überführt `mapOffset()` jede weitere Position – den Cursor einer Kollegin, eine aktive Auswahl oder den Lesestand – sicher in die neue Fassung, wahlweise `'before'` oder `'after'` an Einfügestellen.

In Ihrer Datenbank bewährt sich ein klares Schema: eine Revisionstabelle je Kapitel (`markdown` unverändert plus optionale `edit_map`) und dazu Kommentare mit Kapitel-Revisions-Paar, Anker-JSON sowie Status (`placed`, `touched`, `ambiguous`, `detached`) für lückenlose Nachvollziehbarkeit.

## Sieben fertige Korrekturmarken zum Zeichnen

Sind die Anker im aktuellen Markdown aufgelöst, verwandelt `layoutAnnotations()` jede Markierung in Vektorformen zum Zeichnen auf dem Canvas (`paintAnnotations()`) oder als SVG-Überlagerung (`annotationsSvg()`), während `annotationAt()` erkennt, welche Marke unter einem Klick liegt.

:ref{id="dev-annotation-marks"} zeigt das visuelle Muster aller sieben Markentypen, :ref{id="dev-mark-kinds"} ihre Felder. Sämtliche Proportionen skalieren mit dem Schriftgrad des markierten Textes: Durchstreichungen treffen die optische Mitte der Kleinbuchstaben, Unterstreichungen respektieren die Grundlinie (bzw. den rechten Rand im Vertikalsatz) und die Standardfarben erfüllen mindestens 3:1 Kontrast auf weißem wie dunklem Papier.

Zudem löst `layoutAnnotations()` Kollisionen auf jeder Seite von selbst: Kapseln benachbarter Ersetzungen oder Einfügungen weichen seitlich aus, und Randfähnchen für Notizen stapeln sich geordnet im Außenrand (`noteSide: 'nearest'`, `'start'` oder `'end'`), ohne sich zu überdecken oder den Bogen zu verlassen.

Auch auf RTL- und vertikalen Seiten laufen Marken ohne Zusatzcode richtig mit: Fähnchen wechseln an den Start- oder Endrand, Kapseln drehen mit dem Rahmen. Über Optionen steuern Sie `fontFamily`, `highlightOpacity` (Standard 0,35), `paper` (für dunklen Grund) und `pages` für Teilseiten. Berechnen Sie `layoutAnnotations()` nur bei Änderungen an Dokument oder Marken, nie pro Frame.

Auf eigenem Canvas zeichnen Sie erst die Seite, dann die Marken darüber; als SVG über Seitenbildern trägt jede Marke `<g data-annotation="id" data-kind="…">`, und `annotationAt()` findet Treffer auf Klick. So funktionieren Auswahl, Hover-Effekte und Randnotizen auch ohne den vollständigen Viewer zuverlässig in jedem eigenen Frontend.

:::callout{type="syntax" title="Marken berechnen und als Canvas oder SVG zeichnen" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'Druck' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## Direkt auf der gesetzten Seite schreiben

:index{term="Integration!Seitenbearbeitung"}Anzeigen und Markieren decken Lektüre und Lektorat ab; viele Redaktionssysteme gehen noch weiter: Autoren klicken direkt in eine gesetzte Spalte und tippen wie in einer Textverarbeitung, während Zeilen, Spalten, Fußnoten und Übungen in Echtzeit mitfließen, ohne je die Buchansicht zu verlassen.

Postext bietet drei Einstiegsstufen je nach Ihrem Datenmodell:

1. **Fertiger Editor:** Nutzen Sie `createPageEditor()` oder `<PageEditor>`, wenn Sie Markdown speichern. Ein Aufruf koppelt editierbaren Viewer, Worker, Verlauf und Voraus-Layout.
2. **Eigene Schleife auf Markdown:** Aktivieren Sie `editable: true` mit `applyEdit()`, wenn Sie Worker oder Undo-Verlauf selbst steuern.
3. **Eigenes Dokumentmodell:** Bei eigenem Knotenbaum oder CRDT sendet der Viewer `edit`-Events in Markdown-Indizes zur Übersetzung in Ihre eigenen Operationen.

### Der Bearbeitungsmodus (`editing: true`)

Drucksatz und direktes Tippen stellen ganz verschiedene Anforderungen an unsichtbare Leerzeichen. Im Druck streicht Postext überflüssige Zeilenend-Leerzeichen und leere Absätze; beim Schreiben dagegen müssen Leertaste und Eingabetaste den Cursor sichtbar weiterbewegen und eine neue Zeile öffnen.

`editing: true` in `PostextContent` löst diesen Konflikt bei identischer Gestaltung: Innen- und Anfangsleerzeichen bleiben erhalten, Endleerzeichen hängen über (`hangingSpaces`), ohne den Blocksatz zu sprengen, und leere Absätze oder Übungsteile erhalten echte Cursor-Haltepunkte. Beim Export nach PDF oder EPUB setzen Sie ohne `editing: true`, sodass der Drucksatz wieder makellos bereinigt ist.

### Seiteneditor und Voraus-Layout (*Layout Ahead*)

`postext-viewer/editor` verbindet alle Teile zu einem flüssigen Schreibgefühl (:ref{id="dev-editing-loop"}). Bei jedem Anschlag aktualisiert `applyEdit()` das Markdown samt sicherer Syntax-Maskierung (`syntax: 'text'`), während `createHistory()` Tastenfolgen sinnvoll zu Rückgängig-Schritten bündelt.

Um jedes Zeichen noch vor dem nächsten 60-Hz-Bild ohne Warten auf den Worker zu zeigen, aktiviert der Editor `ahead: true` (`createLayoutAhead`): Er setzt den aktiven Absatz lokal in **8,3 ms Median** neu (194 von 200 Tasten), während der Web Worker im Hintergrund das gesamte Kapitel aktualisiert und `setDocument()` flimmerfrei tauscht.

### Oberfläche anbinden und sicher speichern

Werkzeugleisten schließen nahtlos an: `apply()` führt beliebige `inputType`-Befehle aus (Fett, Kursiv, Link), `undo()` und `redo()` steuern den Verlauf, und `onEdit` mit `preventDefault()` schützt gesperrte oder freigegebene Bereiche. Für externe Änderungen dienen `setMarkdown()`, `setConfig()` und `settled()`; speichern Sie Text im Event `change` und aktualisieren Sie Ihr Begleit-DOM erst in `layout`. In React kommt `<PageEditor>` aus `postext-viewer/editor/react` (damit reine Viewer keinen Worker mitladen), und bei eigenem Modell liefert `editable: true` jede Taste, Einfügung und IME-Eingabe als `edit`-Event.

:::callout{type="syntax" title="Kompletten Editor in einem Aufruf starten" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

### Vier Regeln vor dem Freischalten der Seitenbearbeitung

Prüfen Sie vier einfache Grundsätze, bevor Autoren in Ihrer Anwendung live auf gesetzten Seiten schreiben:

- **Bearbeiten und Drucken strikt trennen:** Aktivieren Sie `editing: true` ausschließlich während der interaktiven Eingabe, damit überhängende Leerzeichen und leere Absätze ansteuerbar bleiben; beim Export nach PDF, EPUB oder finalen Korrekturabzügen bleibt das Flag ausgeschaltet, damit der Drucksatz makellos bereinigt ist.
- **Den Schreib-Frame konsequent freihalten:** Sichern Sie das neue Markdown im synchronen `change`-Event (mit vernünftigem *Debounce* zum Server oder lokalen Speicher), aktualisieren Sie Seitenzähler, Gliederungsbäume oder Seitenleisten im DOM aber ausschließlich im nachgelagerten `layout`-Event.
- **Worker über Kapitel hinweg teilen:** Übergeben Sie Ihre bestehende Instanz von `createLayoutWorker()` über die Option `worker`, damit einmal übertragene Schriften beim Kapitelwechsel im Speicher bleiben, und rufen Sie beim Abbau der Ansicht konsequent `destroy()` auf.
- **An realen langen Kapiteln messen:** Testen Sie schnelles Tippen, Eingabetaste und Rücktaste an realen Kapiteln Ihres Katalogs, damit die Latenz stets unter einem 60-Hz-Frame bleibt.

Achten Sie außerdem auf klare Schreibrechte: Über `onEdit` mit `preventDefault()` sperren Sie freigegebene Absätze, Fußnoten oder Vorlagenblöcke gezielt gegen versehentliche Änderungen, während der übrige Text frei bearbeitbar bleibt. In mehrsprachigen Redaktionen schützt dies zugleich strukturelle Marker wie `:ref` und `:::frame` vor ungewolltem Überschreiben.

Nachdem Geometrie, revisionsfeste Anker, sieben Korrekturmarken und direkte Seitenbearbeitung im Browser zuverlässig sitzen, bringt das Schlusskapitel dieselbe Engine auf den Server und behandelt Speicher, Leistung, CSP und Diagnose im Produktivbetrieb sowie automatisierte Prüfungen und Exporte über Node und die Kommandozeile.

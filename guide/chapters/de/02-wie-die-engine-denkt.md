# Wie die Engine denkt {#engine lead="Hinein gehen Markdown-Text und eine Design-Konfiguration; heraus kommt ein virtueller Baum, in dem jedes Zeichen, Bild und jede Linie exakte Millimeter-Koordinaten trägt. Dazwischen liegt eine schnelle Pipeline, die ohne DOM misst und in Millisekunden konvergiert." summary="Vom Eingang zu vier Ausgaben: Parsing, DOM-freie Messung, WASM und Konvergenz"}

Wer ein Werkzeug meistern will, sollte verstehen, wie es innen arbeitet. Obwohl Postext anspruchsvolle Satzentscheidungen löst, bleibt seine Architektur erstaunlich klar: Es arbeitet als **deterministische Pipeline** ohne Nebenwirkungen, dargestellt in :ref{id="pipeline-architecture"}. Geben Sie dasselbe Markdown, dieselbe Konfiguration und dieselben Schriften hinein, erhalten Sie heute, morgen, auf Ihrem Laptop und auf dem Produktionsserver identische Seiten.

Dieser Determinismus verändert den Arbeitsalltag grundlegend. Es gibt keine undurchsichtigen Binärdateien, die Schaden nehmen, und keine rätselhaften Abweichungen zwischen Bildschirmvorschau und Druckdatei. Alles erwächst aus einer einzigen Quelle und durchläuft stets vier überprüfbare Stufen: semantisches Parsing, exakte Messung, Umbruch und Rendering.

## Das Was vom Wie trennen: Inhalt und Konfiguration

Die Pipeline empfängt drei eigenständige Zutaten, die niemals vermischt werden:

1. **Inhalt in erweitertem Markdown.** Beschreibt Struktur und Bedeutung: Kapitel, Überschriften, Absätze, Listen, Formeln, Bildverweise, Fußnoten, Registereinträge, Übungen oder Vorlagenseiten. Optional enthält das erste Kapitel YAML-Metadaten (Titel, Untertitel, Autor).
2. **Design-Konfiguration (`config`).** Sammelt sämtliche Formregeln: Seitenformat, gespiegelte Stege, Schriftfamilien, Zeilenabstand, Überschriften- und Kastenstile, Farbpalette, Kolumnentitel, Seitenvorlagen sowie Druck- und 3D-Parameter.
3. **Ressourcen und Schriften.** Vektorgrafiken, Fotos, Tabellenmodelle, Videos sowie Schriftdateien (`.woff2`, `.ttf` oder `.otf`), damit jedes System mit denselben exakten Zeichenbreiten rechnet.

Durch diese Dreiteilung wird dasselbe Manuskript allein per Konfigurationswechsel zum einspaltigen Taschenbuch, zum anderthalbspaltigen Lehrbuch oder zum zweispaltigen Magazin – ohne ein einziges Wort im Text anzutasten.

:::callout{type="concept" title="Eine unverrückbare Gestaltungsregel"}
Lesertext gehört immer in die Kapitel oder Ressourcen (Legenden und SVG-Texte); die Konfiguration speichert ausschließlich Form und Regeln. So erfordert weder eine Textkorrektur noch eine Übersetzung jemals Eingriffe im Layout.
:::

## Schritt 1: Semantisches Parsing des Manuskripts

:index{term="Parser (AST)"}Sobald ein Kapitel eintrifft, durchläuft der **Parser** das erweiterte Markdown und erzeugt eine strukturierte Liste von Blöcken: Überschriften samt Attributen, Absätze mit fetten, kursiven oder Code-Läufen, Container (`:::callout`, `:::exercise`, `::::page`), Direktiven (`:::toc`, `:::index`), Formeln und Fußnoten.

Gleichzeitig prüft er die innere Stimmigkeit: Zeigen alle `:ref{id="…"}`-Verweise auf deklarierte Ressourcen? Welche Querverweis-Anker (`{#engine}`) existieren? Gehört zu jeder Fußnotenziffer eine Definition? Gefundene Mängel brechen den Satz nicht ab, sondern erscheinen im Bedienfeld **Prüfung** mit exakter Zeilenangabe zum sofortigen Beheben.

## Schritt 2: Text messen ohne DOM

:index{term="Messung ohne DOM"}Bevor die Engine entscheidet, wo eine Zeile umbricht oder wie viele Zeilen in eine Spalte passen, braucht sie die reale Breite jedes Wortes. Der naive Weg im Browser fügt Text in verborgene DOM-Knoten ein und liest deren Maße aus. Das erzwingt ständig teure Stil- und Geometrie-Neuberechnungen (*Reflows*) und blockiert die Oberfläche Hunderte Millisekunden lang.

Postext berührt das DOM überhaupt nicht, wie :ref{id="measurement-speed"} zeigt. Stattdessen fragt es Glyphenmetriken direkt über einen schlanken Canvas-Kontext ab – im Browser oder per Canvas-Bibliothek in Node und CLI – und puffert die Breite jedes Wortes, jeder Silbe und jedes Leerzeichens je Schrift, Schnitt und Größe im Cache.

Reine Arithmetik auf gepufferten Metriken arbeitet **300- bis 600-mal schneller** als DOM-Abfragen. Zugleich achtet die Engine auf geladene Schriften: Lädt eine Google-Font-Familie oder `.woff2`-Datei noch, wartet sie oder misst sofort nach Eintreffen neu, sodass keine trügerischen Spätverschiebungen entstehen.

## Schritt 3: Zeilenumbruch in WebAssembly

:index{term="WebAssembly (WASM)"}Die rechenintensivste Aufgabe ist der **optimale Zeilenumbruch** nach Knuth–Plass (Kapitel 4). Neben einer identischen TypeScript-Fassung als sofortigem Rückfall läuft der Kern als **aus Rust kompiliertes WebAssembly-Modul** von kaum dreißig Kilobyte.

Das WASM-Modul kompiliert im Hintergrund, ohne das erste Zeichnen zu verzögern, beschleunigt den Absatzumbruch um das Zwei- bis Dreifache und liefert Zeichen für Zeichen identische Umbrüche. Jede erzeugte Zeile landet im Cache unter ihrem Text, ihrer Schrift, Spaltenbreite und ihren Satzoptionen – wer einen Absatz bearbeitet, misst nur genau diesen Absatz neu.

:::callout{type="figures" title="Die Engine in Zahlen" placement="top"}
:::columns{count=3 breaks="2,4"}
**300–600× schneller**
Canvas-Metriken plus Arithmetik vermeiden DOM-Reflows und setzen ganze Kapitel zwischen zwei Tastenanschlägen neu.

**7 Durchgänge in Schleife**
Struktur, Messung, Umbruch, Spalten, Gleitobjekte, Ausgleich und Raster konvergieren in höchstens 5 Runden.

**30 KB WebAssembly**
Der in Rust geschriebene Knuth–Plass-Umbruch läuft nativ schnell und liefert bitgenau gleiche Ergebnisse überall.

**4 Ausgaben aus 1 Baum**
Canvas, HTML, PDF/X und EPUB 3 lesen dieselben Koordinaten aus dem Virtuellen Dokumentbaum (VDT).

**Inkrementeller Satz**
Ändert sich ein Absatz, setzt Postext nur sein Kapitel neu und zieht nachfolgende Folios ohne Vollaufbau nach.

**100 % deterministisch**
Keine verborgenen Zustände, keine Fensterabhängigkeit: gleiche Eingaben ergeben stets identische Seiten.
:::
:::

## Schritt 4: Sieben Durchgänge und eine Konvergenzschleife

:index{term="Konvergenzschleife"}Sind die Wörter gemessen, läuft der eigentliche Seitenaufbau in **sieben gekoppelten Durchgängen**:

1. **Struktur des Inhalts:** ordnet Überschriften, Absätze, Container und Verweise in der logischen Kapitelfolge.
2. **Messung und Umbruch:** zerlegt jeden Absatz optimal auf die genaue Breite von Spalte oder Rahmen.
3. **Seiten- und Spaltenverteilung:** füllt Seiten und Spalten unter Beachtung von Stegen, Auftakten und Paritätsregeln.
4. **Platzierung der Gleitobjekte:** setzt jede Abbildung, Tabelle, jedes Video und jeden Gleitkasten an den ersten freien Platz nach dem Verweis.
5. **Konfliktlösung:** verhindert alleinstehende Überschriften am Spaltenfuß, eliminiert Schusterjungen und Hurenkinder und verankert Fußnoten spaltentreu.
6. **Ausgleich der Spalten:** gleicht gegenüberstehende Spaltenhöhen mit behutsamer Elastizität bei Abständen und Überschriften an.
7. **Vertikaler Rhythmus:** führt den folgenden Absatz exakt auf das gemeinsame Grundlinienraster zurück.

Diese Phasen beeinflussen sich gegenseitig: Das Retten einer alleinstehenden Überschrift kann ein Bild weiterschieben, was wiederum den Spaltenausgleich verändert. Deshalb umklammert die **Konvergenzschleife** aus :ref{id="convergence-loop"} die Durchgänge: platzieren, Konflikte prüfen, günstigste Korrektur anwenden und wiederholen, bis sich nichts mehr ändert – höchstens fünf Runden lang, stets mit der niedrigsten Gesamtstrafe.

## Was bei jedem Tastenanschlag geschieht

:index{term="Web Worker"}Tippen Sie in der Sandbox, wirft die Engine nicht das ganze Buch weg. Sie parst und misst nur den bearbeiteten Absatz neu, setzt das aktive Kapitel in einem *Web Worker* für flüssige 60 Bilder pro Sekunde und aktualisiert Folios, Kolumnentitel und Verzeichnisse späterer Kapitel nur, wenn sich die Seitenzahl dieses Kapitels ändert.

:index{term="inkrementeller Satz"}Folgt die nächste Taste vor Abschluss der Rechnung, bricht der Worker den überholten Lauf kooperativ ab und bearbeitet sofort den neuesten Stand. Zudem merkt sich der Worker in langen Kapiteln Absatz-Messbänder (`tapesKey`) und reicht unveränderte Seitenobjekte unverändert durch. So reagiert selbst ein reich bebildertes Handbuch so direkt wie ein schlichter Texteditor – völlig flimmerfrei.

## Der Virtuelle Dokumentbaum (VDT)

:index{term="Quellkarte (Source Map)"}Das Endergebnis der Pipeline ist der **Virtuelle Dokumentbaum** (:index{term="VDT (Virtueller Dokumentbaum)"}VDT): eine unveränderliche Struktur aus Seiten, Spalten, Blöcken, Zeilen, gemessenen Glyphen, Abbildungen, Tabellen, Zierlinien und echten Koordinaten in Millimetern und Punkt. Jede Zeile trägt zudem eine Quellkarte mit dem genauen Zeichenindex im Markdown – ein Klick auf ein Wort in der Vorschau setzt den Editorcursor exakt dorthin.

Der VDT weiß nichts von HTML, Canvas oder PDF. Genau diese strikte Trennung garantiert, dass sämtliche Renderer – von der interaktiven Vorschau im Browser über den PDF/X-Generator für die Druckerei bis zum 3D-Buch in Folio – exakt dasselbe Satzbild zeichnen, ohne Überraschungen beim Export. Als schlichtes, vollständig serialisierbares Datenobjekt lässt sich der VDT ebenso in automatisierten Unit-Tests inspizieren, zwischenspeichern oder zwischen zwei Git-Ständen Seite für Seite auf ungewollte Layout-Regressionen vergleichen.

:::callout{type="syntax" title="Die Engine aus Code aufrufen"}
In jeder JavaScript- oder TypeScript-Anwendung reichen vier Zeilen, um ein komplettes Buch zu setzen und ein druckfertiges PDF zu erzeugen, das Zeichen für Zeichen der Sandbox entspricht:

```js {title="setzen.js"}
import { buildDocument } from 'postext';
import { renderPdf } from 'postext-pdf';

const vdt = await buildDocument(
  markdown,
  config,
);
const pdf = await renderPdf(vdt, config);
```
:::

## Den Satz prüfen und debuggen

:index{term="Prüfung!check --json"}Ein großer praktischer Vorteil eines expliziten virtuellen Baums besteht darin, dass Sie **jede einzelne Entscheidung der Engine nachvollziehen** können. Mit `postext check --json` auf der Kommandozeile oder über das Bedienfeld **Prüfung** in der Sandbox meldet Postext auf Seite und Zeile genau, ob eine Abbildung weitergewandert ist, ein Codeblock seinen Rahmen sprengt, eine Glyphe in der Schrift fehlt oder zwei Vorlagenrahmen sich überdecken.

Darüber hinaus protokolliert der VDT Konvergenzwerte (`converged: true`), typografische Strafpunkte pro Absatz sowie exakte Quellbereiche im Markdown. So bauen Teams automatische Satzprüfungen direkt in ihre Build-Pipeline ein, die fehlerhafte Releases bei Überläufen, Kontrastmängeln oder defekten Verweisen zuverlässig anhalten, bevor eine Datei das Haus verlässt.

:::callout{type="try"}
Öffnen Sie das Bedienfeld **Prüfung** in der Sandbox und verändern Sie testweise eine `:ref{id="…"}`-ID in diesem Kapitel: Die Engine meldet den defekten Verweis sofort mit Seitennummer und führt Sie per Klick an die exakte Zeile zurück.
:::

Diese volle Transparenz trennt Postext grundlegend von einer undurchsichtigen Blackbox: Jeder einzelne Hinweis trägt Seitenzahl, Fehlerkategorie und genaue Zeichenposition im Markdown, sodass Layout-Audits in der kontinuierlichen Integration genauso verlässlich und nachvollziehbar laufen wie automatische Softwaretests. Verschiebt eine Textkürzung, eine neue Abbildung oder eine längere Übersetzung eine Tabelle aus ihrem Abschnitt, erzeugt eine zu lockere Zeile oder verletzt einen Steg, erkennt die Engine das Problem lange vor dem Andruck oder der Veröffentlichung.

Mit dem klaren Blick unter die Haube – Markdown, Konfiguration, DOM-freie Messung, optimaler Absatzumbruch, Konvergenzschleife und VDT – lernen Sie im nächsten Kapitel das gesamte Schreibvokabular kennen, um saubere, ausdrucksstarke und über alle Formate hinweg wiederverwendbare Kapitel zu verfassen.

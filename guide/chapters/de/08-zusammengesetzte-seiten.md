:::part{number="III" title="Jenseits des Fließtexts" palette="band=#1f7a6d"}
8. Zusammengesetzte Seiten: Vorlagen und Rahmen
9. Comics, Musikpartituren und interaktive Übungen
:::

# Zusammengesetzte Seiten: Vorlagen und Rahmen {#composed lead="Nicht jede Seite ist ein fortlaufender Spaltenfluss. Schulbücher, Übersichtsblätter, Infografiken und Kataloge entstehen aus festen Rahmen mit klarer Zuordnung. Postext trennt sauber: Die Struktur wohnt in der Vorlage, die Wörter im Markdown." summary="Seitenvorlagen, benannte Rahmen, Überlaufkaskade, Doppelseiten und beschriftete Karten"}

In den bisherigen Kapiteln arbeiteten wir mit Seiten im **Fließsatz**: Sie schreiben Absätze und überlassen der Engine die Verteilung auf Spalten und Seiten. Ein großer Teil der Verlagspraxis dreht diesen Ablauf jedoch um. Denken Sie an eine Schulbuch-Doppelseite, ein kompaktes Übersichtsblatt, eine Magazin-Infografik oder einen Produktkatalog: Zuerst steht die räumliche Architektur – ein Titelband, ein Kartenraster, eine Kennzahlenspalte, eine beschriftete Karte –, erst dann füllt der Inhalt jedes Feld.

Postext löst diese Welt mit **zusammengesetzten Seiten**:index{term="zusammengesetzte Seiten"} und bleibt seiner goldenen Regel treu: **In der Vorlage steht kein einziges Wort.** Koordinaten, Größen, Raster und Rahmen leben ausschließlich in der Konfiguration; Texte, Bilder und Kartenbeschriftungen leben stets sauber im Markdown des Kapitels, bereit für jede Übersetzung.

## Seitenvorlagen, Rahmen und Gruppen

:index{term="Seitenvorlagen"}Eine **Seitenvorlage** steht unter `pageTemplates` in der Konfiguration und wirkt als Bauplan eines Seitentyps (niemals einer einzelnen Seite). Wie :ref{id="composed-template-flow"} zeigt, vereint jede Vorlage drei Bausteine:

1. **Rahmen (`frames`):** Rechtecke mit semantischem Namen (`title`, `lead`, `card`, `key`), definierter Breite, fester oder minimaler Höhe sowie einem Stil aus den `calloutStyles` des Buches. Ändern Sie dort Rahmenlinie oder Schrift, passen sich alle Seiten dieser Vorlage gemeinsam an.
2. :index{term="Rahmen und Raster"}**Gruppen und Raster (`groups`):** Stapeln Rahmen vertikal, reihen sie nebeneinander oder verteilen Karten in einem wiederholbaren **Raster (`grid`, `repeat`)**. Wächst eine Karte durch eine längere Übersetzung, weichen darunterliegende Rahmen sauber mit nach unten, ohne sich je zu überdecken.
3. **Dekoration (`decoration`):** Farbbänder, Linien, geometrische Flächen und Vektorverbinder, die erst gezeichnet werden, wenn alle Rahmen ihre endgültige Größe kennen – so hängt eine Zierlinie immer bündig am unteren Rand eines variablen Rahmens.

:index{term="Vorlagenvererbung (extends)"}Vorlagen kennen zudem **Vererbung** (`extends`) sowie **Varianten** für gerade und ungerade Seiten: Unterscheiden sich zwei Seitentypen nur in einer Spalte oder Hintergrundfläche, erbt der zweite vom ersten und nennt allein die Abweichung.

## Wie das Markdown eine Vorlage füllt

Im Kapitel eröffnet ein vierfacher Doppelpunkt (`::::page` mit `template="sheet"`) die zusammengesetzte Seite und schließt sie wieder mit `::::`. Darin füllt jeder Block `:::frame{slot="…"}` exakt den benannten Rahmen – sauber lesbar, frei von Millimetermaßen und Inline-Stilen:

:::callout{type="syntax" title="Aufbau einer zusammengesetzten Seite" placement="top"}
```markdown
::::page{template="sheet"}
## Postext auf einen Blick

Kurze Einleitung im Flussrahmen.

:::frame{slot="card" label="Schreiben"}
Erweitertes Markdown und Direktiven.
:::

:::frame{slot="key" label="Kurzbefehle"}
Mit :chip[Cmd+K] sofort suchen.
:::
::::
```
:::

Entscheidend für Barrierefreiheit: Screenreader, PDF/UA und fließendes EPUB lesen die Seite stets in der **Reihenfolge der Blöcke im Markdown**, nicht nach Zeichenreihenfolge der Boxen. Die logische Leserführung des Autors bleibt also jederzeit gewahrt.

## Was geschieht, wenn der Text nicht hineinpasst

:index{term="Überlaufkaskade"}In der Praxis – besonders bei längeren Übersetzungen – passt ein Text selten auf Anhieb exakt in einen festen Rahmen. Statt Wörter blind abzuschneiden oder den Nachbarrahmen zu überdecken, durchläuft Postext die **vierstufige Überlaufkaskade** aus :ref{id="overflow-cascade"} und stoppt beim ersten Schritt, der das Problem löst:

1. **Wachsen und verschieben:** Bei automatischer Höhe dehnt sich der Rahmen nach unten und schiebt abhängige Nachbargruppen geordnet mit, ohne Überlappungen zu erzeugen.
2. **Flexiblen Raum abgeben:** Als nachgiebig markierte Nachbarrahmen geben behutsam Innenabstand oder Weißraum ab, um den zusätzlichen Inhalt harmonisch aufzunehmen.
3. **Feinjustierung (`fit`):** Soweit die Vorlage es gestattet, setzt die Engine Text oder Abbildung innerhalb enger typografischer Grenzen minimal straffer, ohne die Lesbarkeit zu opfern.
4. **Fortsetzung und Hinweis:** Reicht keiner dieser drei Schritte aus, fließt der Überhang geordnet in einen verketteten Folgerahmen oder auf eine Fortsetzungsseite weiter (samt automatischem Hinweis *Fortsetzung auf Seite …*) und protokolliert jeden Ausweichschritt millimetergenau im Bedienfeld **Prüfung**.

Damit behalten Redakteure und Übersetzer selbst bei dicht gepackten Schulbuch- oder Katalogseiten stets volle Kontrolle über jede Abweichung vom ursprünglichen Entwurf.

## Doppelseiten, Verbinder und beschriftete Karten

Zusammengesetzte Seiten machen nicht an einer Einzelseite halt:

- :index{term="Doppelseitenvorlagen"}**Doppelseitenvorlagen:** Eine Vorlage überspannt beide Seiten eines aufgeschlagenen Paars als zusammenhängende Fläche für Zeitstrahlen, Panoramakarten oder Magazinauftakte – mit genauer Kontrolle, welche Elemente über den Bund laufen dürfen und welche ihn respektieren.
- :index{term="dynamische Verbinder"}**Dynamische Verbinder (`connectors`):** Gerade Linien, rechtwinklige Knie oder Baumverzweigungen verknüpfen zwei Rahmen – oder einen Rahmen mit einem Punkt auf einem Foto – und bleiben fest angedockt, selbst wenn Text die Rahmenhöhe verändert.
- :index{term="beschriftete Karten"}**Karten und Diagramme mit lebenden Etiketten (`:::figure` + `::label`):** Die Grafik bleibt wortfrei; jeder Ortsname oder anatomische Begriff steht im Markdown an normierten Bildkoordinaten samt Führungslinien und automatischer Kollisionsprüfung. Eine ganze Landkarte zu übersetzen bedeutet schlicht, ihre `::label`-Zeilen zu übersetzen – ganz ohne Vektorprogramm.

## Vorlagen visuell in der Sandbox bearbeiten

Obwohl sich jede Vorlage sauber als Code oder Skript schreiben lässt, bringt die Sandbox einen interaktiven **Design-Modus** mit: Auf einer zusammengesetzten Seite blendet er Raster, Stege und Rahmenkanten ein. Sie wählen Boxen direkt per Klick, verschieben oder skalieren sie in Millimetern und entscheiden, ob die Änderung für die gesamte Vorlage gilt oder nur eine abgeleitete Variante dieser Seite erzeugt.

Die nächste Seite liefert das lebende Beispiel: Sie entsteht aus der Vorlage `sheet` in der Konfiguration dieses Leitfadens, gefüllt aus den Schlusszeilen genau dieses Kapitels.

## Stresstests (+30 %) und automatische Prüfung

Bei Werken mit Dutzenden Vorlagenseiten – etwa naturwissenschaftlichen Schulbüchern oder mehrsprachigen Katalogen – sollte vor jeder Übersetzung feststehen, dass weder Überläufe noch Überdeckungen drohen.

Postext automatisiert diese Prüfung direkt in `postext check` sowie im Skript `composed_check.py` mit drei gezielten Kontrollen:

- :index{term="Überläufe (frameOverflow)"}**`frameOverflow` und `frameCovered`:** Melden sofort jeden überlaufenden oder teilweise verdeckten Rahmen samt exakter Millimeterempfehlung.
- **`labelOverlap` und `labelOverflow`:** Prüfen in jeder Sprache, ob Karten- und Diagrammetiketten kollidieren oder die Bildgrenze überschreiten.
- :index{term="Stresstest (--stress)"}**Lesereihenfolge und Stresstest (`--stress 1.3`):** Verifizieren die exakte Markdown-Reihenfolge im getaggten PDF und simulieren 30 % längere Texte, um Engstellen schon vor der Übersetzung aufzuspüren.

:::callout{type="try"}
Blättern Sie auf die nächste Seite (*Postext auf einen Blick*), aktivieren Sie in der Sandbox-Vorschau den **Design-Modus** und klicken Sie eine der sechs Karten an. Prüfen Sie das dreispaltige Raster und ändern Sie im Bedienfeld **Text** einen Satz in einer Karte – das Übersichtsblatt reagiert augenblicklich.
:::

## Wann Fließsatz, wann zusammengesetzte Seite?

Beide Modelle mischen sich nahtlos im selben Buch: Wählen Sie **Fließsatz** für erzählende Kapitel, Essays und längere Erklärungen, und greifen Sie zu **zusammengesetzten Seiten** (`::::page`) für Auftakttafeln, Datenblätter, Infografiken, Karten oder Übungsseiten, bei denen die räumliche Beziehung Teil der Aussage ist.

Eine einfache Entscheidungsfrage hilft sofort: Ginge Verständnis verloren, falls zwei Boxen auf verschiedene Seiten rutschten? Lautet die Antwort ja, schützt eine Vorlage mit Rahmen und Rastern diese visuelle Bindung zuverlässig über künftige Bearbeitungen und längere Übersetzungen hinweg – bei unveränderter Typografie, Teilfarbe und barrierefreier Lesefolge.

Auf der gegenüberliegenden rechten Seite sehen Sie das reale Ergebnis: Die Vorlage `sheet` setzt alle sechs Karten und die Fußleiste direkt aus dem Markdown am Ende dieses Kapitels.

::::page{template="sheet"}

## Postext auf einen Blick

Ein Buch in Postext entsteht aus zwei getrennten Teilen: sauberem Inhalt in erweitertem Markdown und deklarativem Design in der Konfiguration. Ändern Sie eines von beiden, und jede Seite, jedes Verzeichnis und jeder Verweis setzt sich im Bruchteil einer Sekunde neu.

:::frame{slot="card" label="1 · Schreiben"}
Verfassen Sie **erweitertes Markdown** in Ihrem Editor oder im Bedienfeld *Text* der Sandbox.

Nutzen Sie Überschriften (`#`, `##`), Verweise `:ref` für Bilder und Tabellen, Kästen `:::callout`, Fußnoten `[^1]`, Formeln `$…$`, Code, Comics `:::strip`, Partituren `abc` und Übungen `:::exercise`.

Der Text nennt niemals Millimeter – nur Bedeutung.
:::

:::frame{slot="card" label="2 · Gestalten"}
Beschreiben Sie das Erscheinungsbild in der **Konfiguration** oder im Bedienfeld *Design*.

Steuern Sie Format, gespiegelte Stege, Grundlinienraster, Spalten, Schriften, Sonderfarben, Initialen, Teiltitel, Kästen und Seitenvorlagen.

Speichern Sie jeden Stil als wiederverwendbares Design für ganze Buchreihen.
:::

:::frame{slot="card" label="3 · Setzen"}
Die Engine parst den Text, misst **ohne DOM auf dem Canvas** (300–600× schneller) und bricht ganze Absätze in WebAssembly nach **Knuth–Plass** um.

Sieben Durchgänge in Schleife gleichen Spalten aus, vermeiden Schusterjungen, Hurenkinder und Waisenwörter, platzieren Gleitobjekte und bauen den **Virtuellen Dokumentbaum (VDT)**.
:::

:::frame{slot="card" label="4 · Prüfen"}
Das Bedienfeld **Prüfung** und `postext check` überwachen das gesamte Buch während der Arbeit.

Sie melden defekte Verweise, zu schwachen Kontrast (WCAG AA/AAA), Fotos unter 300 dpi, fehlende Glyphen, Rahmenüberläufe und Text in der Konfiguration.

Ein Klick führt exakt zur betroffenen Markdown-Zeile.
:::

:::frame{slot="card" label="5 · Veröffentlichen"}
Aus einer Berechnung entstehen **fünf synchrone Ausgaben**:

- **Canvas & Folio 3D:** Live-Vorschau und 3D-Buch mit echtem Papier.
- **HTML:** Web-Lektüre mit Videos und aktiven Übungen.
- **PDF & PDF/X:** Barrierefreies PDF/UA oder CMYK-Druckdaten.
- **EPUB 3 & SCORM:** Festes/fließendes E-Book und Moodle-Kurse.
:::

:::frame{slot="card" label="6 · Automatisieren"}
Das ganze Werk reist in einer offenen **`.postext`**-Datei mit Kapiteln, Konfiguration, Ressourcen und Schriften.

Kompilieren Sie per `postext build --watch`, tauschen Sie mit **Word (`.docx`)** und **InDesign (`.idml`)**, betten Sie den React-Viewer ein oder automatisieren Sie mit **WebMCP** und `postext-port`.
:::

:::frame{slot="key" label="Kurzbefehle und Lesehinweis"}
Dieses gesamte Blatt ist eine **echte zusammengesetzte Seite** (`::::page{template="sheet"}`): Kopfband, 3×2-Kartenraster und diese Fußleiste stammen aus der Vorlage `sheet`, alle Wörter aus dem Markdown von Kapitel 8. In der Sandbox suchen Sie mit :chip[Cmd+F] / :chip[Ctrl+F], machen Änderungen mit :chip[Cmd+Z] rückgängig und schließen Dialoge mit :chip[Esc].
:::

::::

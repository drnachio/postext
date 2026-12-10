# Seite, Grundlinienraster und Spalten {#columns lead="Ist die Zeile der Puls eines Buches, so ist die Seite seine Architektur. Großzügige Stege, eine angenehme Satzbreite, ein gemeinsames Grundlinienraster und bündig schließende Spalten machen aus einem Textdokument ein gestaltetes Werk." summary="Geometrie der Doppelseite, Satzbreite und Durchschuss, Spalten, Raster und Ausgleich"}

Noch bevor ein Leser das erste Wort aufnimmt, spürt er die Proportion einer aufgeschlagenen Seite. Ein zu knapper Bundsteg zwingt dazu, den Buchrücken aufzubrechen; ein zu schmaler Außensteg lässt die Daumen in den Text ragen; ungleich lange Spalten wirken unfertig. In Postext wird diese gesamte Architektur einmalig in exakten physikalischen Maßen festgelegt.

:index{term="Spaltenabstand (Gutter)"}:index{term="Anschnitt (Bleed)"}:ref{id="page-geometry-spread"} vereint sämtliche Maße einer aufgeschlagenen Doppelseite in einer Übersicht: die **Beschnittlinie** (*Trim*), die 3 Millimeter **Anschnitt**, damit Farbflächen ohne weiße Blitzer bis an den Rand reichen, **gespiegelte Stege**, **lebende Kolumnentitel**, den **Spaltenabstand** und das **Grundlinienraster**, das den gesamten Satzspiegel auf beiden Seiten millimetergenau zusammenhält.

## Seitengeometrie und bewährte Formate

:index{term="gespiegelte Stege"}Ein Buch in Postext nutzt entweder eines der branchenüblichen Standardformate aus :ref{id="preset-sizes"} oder freie Maße in Millimetern, Zoll oder Punkt. Bei `margins.mirror: true` gelten linker und rechter Rand als **Bundsteg (innen)** und **Außensteg (Beschnitt)** und spiegeln sich automatisch zwischen gerader (Verso) und ungerader Seite (Recto).

:index{term="Seitenformate"}Auch die Seitenzählung folgt der Logik des Buches: Verwenden Sie arabische Ziffern, kleine römische Zahlen (`i, ii, iii`) für den Vorspann oder starten Sie die Zählung ab Kapitel 1 neu – der Viewer unterscheidet stets klar zwischen gedrucktem Folio und physischer Blattposition im Druckbogen. Das schützt vor Zählfehlern bei Umschlägen, Registern und Sondertafeln.

## Satzbreite, Schriftgrad und Durchschuss: das Dreieck

:index{term="Satzbreite und Durchschuss"}In der Typografie gehören drei Größen untrennbar zusammen: der **Schriftgrad**, der **Zeilenabstand** (Grundlinie zu Grundlinie, *Durchschuss* plus Kegel) und die **Satzbreite** der Spalte. Wächst die Spaltenbreite, benötigt das Auge mehr Zeilenabstand, um den Anfang der nächsten Zeile treffsicher zu finden.

Dieser Leitfaden misst 210 × 280 Millimeter bei 20 Millimetern Steg an beiden Seiten – ein Satzspiegel von 170 Millimetern Breite. Einspaltig gesetzt ergäbe das über 115 Zeichen pro Zeile und ermüdete rasch. Geteilt in zwei Spalten mit 7,5 Millimetern Spaltenabstand misst jede Spalte 81,25 Millimeter und fasst 50 bis 62 Zeichen in Lora 9,5 pt auf 15,6 pt Zeilenabstand: mitten im idealen Lesebereich.

:::callout{type="concept" title="Faustregel für Satzbreite und Durchschuss"}
Peilen Sie stets **45 bis 75 Zeichen pro Zeile** (inklusive Leerzeichen) sowie einen Zeilenabstand vom **1,35- bis 1,5-Fachen des Schriftgrads** an. Wechseln Sie bei breiten Formaten (DIN A4, Magazin, 21 × 28 cm) auf zwei oder anderthalb Spalten, statt Zeilen über die gesamte Breite zu spannen.
:::

## Drei Spaltenstrukturen für jede Buchgattung

Postext bietet drei Spaltenmodelle für unterschiedliche Publikationsformen, abgebildet in :ref{id="column-structures"}:

1. **Einspaltig (`single`):** ideal für Romane, Essays, Biografien und Formate bis 15 × 23 cm, in denen fortlaufendes Lesen einen ruhigen Block schätzt.
2. **Zweispaltig (`double`):** der Klassiker für Magazine, Fachhandbücher, Kataloge und große Leitfäden; verbindet flottes Tempo mit ein- oder zweispaltigen Tabellen, Diagrammen und Kästen.
3. :index{term="anderthalbspaltiges Layout"}**Anderthalbspaltig (`one-and-a-half`):** eine breite Hauptspalte am Bund und eine schmale Marginalspalte am Außenrand für Bilder, Definitionen, Hinweise oder Symbole – das bevorzugte Modell moderner Lehrbücher.

Zwischen den Spalten bestimmen Sie den Spaltenabstand (`gutterWidth`) und bei Bedarf eine feine vertikale Trennlinie, die vor seitenbreiten Bändern, Abbildungen und Überschriften sauber aussetzt.

## Hierarchische Überschriften ohne verwaiste Köpfe

Überschriften der Ebenen `#` bis `######` strukturieren Text und Verzeichnis. Jede Ebene definiert Schrift, Größe, Gewicht, Farbe, Zählmuster (`{1}.{2}` für Dezimalgliederung oder leer für schlichte Titel wie hier) sowie optionalen Seitenumbruch mit gerader oder ungerader Parität.

:index{term="Initialen (dropCap)"}Die Voreinstellung `headings.keepWithNext` verhindert zuverlässig, dass eine Überschrift allein am Spaltenfuß steht, ohne mindestens zwei Zeilen ihres Folgeabsatzes mitzunehmen. Ebene 1 erlaubt zudem eine **automatische Initiale** (`dropCap`) am ersten Absatz – genau wie das große Fraunces-Initial mit drei Wörtern in Kapitälchen am Anfang jedes Kapitels – samt einem randabfallenden Kapitelauftakt.

## Das Grundlinienraster: unsichtbare Harmonie

Hält man ein gut gedrucktes Buch gegen das Licht, liegen die Zeilen von Vorder- und Rückseite exakt übereinander, und auf der Doppelseite stehen linke und rechte Spalte auf gleicher Höhe. Diese Registerhaltigkeit schafft das **Grundlinienraster**:index{term="Grundlinienraster"}.

In Postext gibt der Grundzeilenabstand (hier 15,6 Punkt) den Takt vor. Unterbricht ein anders hohes Element diesen Takt – eine Überschrift in Bricolage Grotesque, ein Kasten, eine Liste oder eine abgesetzte Formel –, ergänzt die Engine exakt den Bruchteil Abstand, den der nächste Grundtext braucht, um wieder bündig einzurasten, wie :ref{id="baseline-and-balance"} zeigt.

## Spalten, die auf gleicher Höhe enden

Nichts verrät einen flüchtigen Satz schneller als eine linke Spalte bis zum Fußsteg neben einer rechten, die drei Zeilen früher abbricht. Postext verhindert das mit einem **dreistufigen Spaltenausgleich**:index{term="Spaltenausgleich"}:

1. **Luft über Überschriften:** Gibt bis zu einer Rasterzeile über Zwischenüberschriften zu oder zieht sie ab, bevor Fließtext angetastet wird.
2. **Blockabstände:** Verteilt feine Ausgleichsbeträge vor und nach Listen, Kästen oder Blockzitaten.
3. **Absatzdichte:** Als letztes Mittel auf reinen Textseiten bittet die Engine Knuth–Plass, einen geeigneten Absatz ohne Lesbarkeitsverlust eine Zeile kürzer oder länger zu setzen.

Am Kapitelende greift der entsprechende Schlussausgleich: Statt die linke Spalte ganz zu füllen und die rechte halb leer zu lassen, verteilt Postext die Schlusszeilen symmetrisch auf beide Spalten.

## Seitenbreite Bänder und strikte Regelkontrolle

:index{term="seitenbreite Bänder"}Kapitelüberschriften, breite Panoramagrafiken, umfangreiche Tabellen oder dunkle Kennzahlenkästen können über den gesamten Satzspiegel laufen (`span: "page"`). Quert ein solches Band die Seite auf halber Höhe, gleicht Postext die Spalten *oberhalb* sauber aus, ehe der Text darunter weiterfließt – die Lesereihenfolge bleibt stets eindeutig.

Wünschen Sie in einem Projekt strenge Regeln – etwa ungeteilte Listen oder eng geführte Gleitobjekte –, stellen Sie jede Regel auf `allow`, `warn` (Hinweis in der Prüfung) oder `avoid` (die Engine sucht selbst eine gültige Lösung).

:::callout{type="try"}
Öffnen Sie **Design › Seite und Spalten**, wechseln Sie probeweise von *Zweispaltig* auf *Einspaltig* oder blenden Sie in der Canvas-Leiste das Grundlinienraster ein. Sie sehen unmittelbar, wie jede Grundzeile selbst nach Überschriften und Kästen punktgenau auf den Hilfslinien landet.
:::

## Vier erprobte Rezepte für den Satzspiegel

Wenn Sie ein neues Buch planen und nach stimmigen Grundmaßen für Seitenformat, Stege und Spalten suchen, liefern diese vier druckerprobten Kombinationen einen verlässlichen Startpunkt:

- **Roman oder literarischer Essay (150 × 230 mm):** einspaltiger Satzspiegel für ruhiges Langlesen, gespiegelte Stege von 22 mm innen und 18 mm außen, Serifenschrift in 10,5 pt auf 15 pt Zeilenabstand sowie ein klassischer Erstzeileneinzug von 4,5 mm.
- **Fachhandbuch oder Leitfaden (210 × 280 mm):** zweispaltige Anlage mit 7,5 mm Spaltenabstand, 20 mm Seitenstegen und 9,5 pt auf 15,6 pt Zeilenabstand – genau die bewährte Architektur dieses Buches.
- **Lehrbuch oder Wissenschaftsband (190 × 260 mm):** *anderthalbspaltig* mit einer 110 mm breiten Hauptspalte am Bund und einer 42 mm breiten Marginalspalte außen für Definitionen, Symbole, Fußnoten und kleine Schaubilder.
- **Geschäftsbericht oder technische Dokumentation (DIN A4, 210 × 297 mm):** eine ruhige Hauptspalte mit großzügigen 28-mm-Stegen oder zwei Spalten mit 9 mm Abstand, sobald Vergleichstabellen, Kennzahlen, grafische Auswertungen und statistische Anhänge überwiegen.

## Seitenparität und saubere Übergänge

:index{term="Seitenparität"}Im gebundenen Buch liegen Seiten immer paarweise gegenüber: **Verso** (gerade, links) und **Recto** (ungerade, rechts). Über `breakBefore.parity` bestimmt jede Überschriftenebene präzise, wie neue Abschnitte eröffnen:

- **`any`:** startet unmittelbar auf der nächsten Seite ohne weiße Vakatseiten – ideal für rein digitale Berichte und kompakte Handbücher.
- **`odd` oder `even`:** erzwingt eine rechte oder linke Eröffnung, fügt aber kein leeres Blatt ein, wenn die nächste Seite bereits die gewünschte Parität trägt.
- **`always-odd`:** beginnt Teile und Kapitel stets auf einer rechten Seite und lässt links bewusst eine ruhige, unbedruckte Seite frei – die klassische Regel dieses Leitfadens.

:::callout{type="concept" title="In Doppelseiten denken"}
Leser sehen im aufgeschlagenen Buch fast nie eine Einzelseite, sondern immer ein gegenüberliegendes Paar. Aktivieren Sie im Canvas regelmäßig die Doppelseitenansicht und prüfen Sie stets das gemeinsame visuelle Gewicht beider Seiten zueinander.
:::

## Die Seitengeometrie in der Konfiguration

In `config.page` genügen wenige klare Zeilen mit echten Millimeterangaben, um das gesamte Grundgerüst eines Buches reproduzierbar festzuhalten:

```json {title="geometrie.json"}
"page": {
  "width":  { "value": 210, "unit": "mm" },
  "height": { "value": 280, "unit": "mm" },
  "margins": { "mirror": true }
}
```

Kombinieren Sie diese Basis mit `layout` für Spaltenzahl und Spaltenabstand sowie mit dem automatischen Spaltenausgleich und prüfen Sie den fertigen Satzspiegel anschließend direkt im aufgeschlagenen Buch von **Folio 3D**. So erkennen Sie sofort, ob Bundsteg, Kolumnentitel und Proportionen harmonieren, bevor Sie das erste Kapitel finalisieren.

Im nächsten Kapitel bevölkern wir diesen sorgfältig bemessenen Satzspiegel mit allem, was neben dem Fließtext ein reiches Buch ausmacht: Gleitabbildungen, mehrseitige Tabellen, gestaltete Kästen, Fußnoten und das automatische Register.

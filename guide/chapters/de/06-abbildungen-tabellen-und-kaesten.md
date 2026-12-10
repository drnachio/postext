# Abbildungen, Tabellen, Kästen und Fußnoten {#boxes lead="Ein lebendiges Buch besteht nicht nur aus Fließtext. Rund um den Haupttext wirken Vektordiagramme, mehrseitige Tabellen, gestaltete Kästen, Inline-Marken, Fußnoten und ein Register zusammen, das jeden Begriff wiederfindet." summary="Gleitobjekte, sichere Bereiche, Tabellen, SVG-Vektoren, Kästen, Chips, Fußnoten und Register"}

Alles, was den Fließtext begleitet, ohne selbst ein gewöhnlicher Absatz zu sein – Illustrationen, Fotos, SVG-Diagramme, Datentabellen und Videos –, heißt in Postext **Ressource**. Die klare Trennung von Ressource und Markdown zahlt sich sofort aus: Bilddatei, Alternativtext, Legende und Platzierungsregel stehen an einer einzigen Stelle, während die Engine Nummerierung und optimale Positionierung im Satzspiegel übernimmt.

## Wie Abbildungen gleiten – ohne je den Faden zu verlieren

:index{term="Gleitobjekte (Floats)"}Verweisen Sie im Text mit `:ref{id="…"}` auf eine Grafik – wie hier auf :ref{id="float-placement-safezone"} –, setzt die Engine das nummerierte Etikett (*Abb. 6.1*) und sucht den ersten geeigneten freien Platz **nach** der Erwähnung, strikt in der dort gezeigten Reihenfolge: erst den Fuß derselben Spalte, dann Kopf und Fuß der nächsten Spalte und für breite Stücke (`span: "page"`) Kopf oder Fuß der Folgeseite.

Vier Grundsätze sorgen dafür, dass kein Gleitobjekt je Verwirrung stiftet:

- **Nie vor dem Verweis** und niemals verzerrt gestaucht, um sich in eine winzige Lücke zu zwängen.
- **Reihenfolge pro Sequenz gewahrt:** Abb. 6.2 erscheint nie vor Abb. 6.1, doch eine wartende Tabelle blockiert keine Abbildungen.
- **Kapitelgrenzen bleiben fest:** Kapitelauftakte und Teiltitel bilden verlässliche Barrieren, sodass keine Grafik je ins nächste Kapitel wandert.
- **Registerhaltig am Grundlinienraster:** Obere Bänder wie untere Legenden rasten exakt im Takt des Nachbartextes ein.

:index{term="Konturumfluss"}:index{term="sicherer Bereich (safeArea)"}:index{term="Bildtafeln (plate)"}Alle wichtigen Felder für die Platzierung fasst :ref{id="placement-options"} zusammen. Über das normale Gleiten hinaus lässt sich ein Foto als **Bildtafel** anlegen (`plate: true` oder `plate: "bleed"` randabfallend ohne Kolumnentitel), Text darf Rahmen oder Freistellerkonturen umfließen (`wrap: "contour"`), und ein **sicherer Bereich** (`safeArea`) schützt das Hauptmotiv, wenn die Engine zum Spaltenausgleich wenige Millimeter Rand knapp beschneidet.

## Scharfe Vektoren, geteilte Tabellen und Videos mit QR-Code

:index{term="SVG-Vektorgrafiken"}**SVG**-Diagramme zeichnet Postext nativ als Vektoren in Canvas, HTML und PDF: Bézierkurven, Haarlinien, Transparenzen und Schnittmasken bleiben bei jeder Vergrößerung gestochen scharf, wie :ref{id="vector-rosette"}, :ref{id="vector-chart"} und :ref{id="vector-clip"} belegen. Noch besser: Text innerhalb von SVGs bleibt echter, eingebetteter, markierbarer und durchsuchbarer PDF-Text – und lässt sich pro Sprache übersetzen, ohne ein Zeichenprogramm zu öffnen. Für Einfarbendruck färbt eine Option alle Grafiken nach Helligkeit auf eine einzige Druckfarbe um.

:index{term="Tabellen!wiederholte Kopfzeile"}:index{term="Tabellen!geteilte"}**Tabellen** sind strukturierte Ressourcen mit wiederholbaren Kopfzeilen, verbundenen Zellen, Ausrichtungen und globalen Stilen. Überschreitet eine Tabelle die Seitenhöhe, teilt Postext sie sauber über mehrere Seiten, wiederholt die Kopfzeilen, ergänzt *(Forts.)* am Fuß, weist auf die Fortsetzung hin und zerschneidet niemals verbundene Zellen.

:index{term="Videos mit QR-Code"}**Videos** zählen als reguläre Ressource (*Video 1.1*). In HTML, EPUB und direkt auf der 3D-Seite von Folio laufen sie per Klick ab; im Druck-PDF setzt Postext das Standbild samt Wiedergabesymbol und QR-Code zum Öffnen ab Papier.

## Kästen, Verschachtelung und Inline-Marken

Für Definitionen, Tipps, Übungen oder Randbemerkungen dient `:::callout{type="…"}`:index{term="Kästen"}. Die Konfiguration definiert beliebig viele Stile – dieser Leitfaden nutzt *Ausprobieren*, *Kernidee*, *Im Markdown*, *Technische Anmerkung*, *Herausgestelltes Zitat*, *Randbemerkung* und *In Zahlen* – samt Hintergrund, Linie, Streifen, Ecken, Typografie sowie Fluss- oder Gleitverhalten.

:index{term="Kästen!verschachtelt"}Kästen lassen sich sogar **ineinander verschachteln** – etwa ein kurzer Versuch innerhalb einer technischen Anmerkung – oder innen per `:::columns` mehrspaltig ausgleichen:

:::callout{type="note" title="Zwei Kästen in einem Block"}
Dieser äußere Kasten ist eine *Technische Anmerkung* mit `keepTogether: true` und bleibt deshalb zusammen mit dem inneren Kasten als untrennbare Einheit zusammen.

:::callout{type="try"}
Suchen Sie diesen Block im Bedienfeld **Text** und entfernen Sie die schließende Zeile `:::` des inneren Kastens. Das Bedienfeld **Prüfung** markiert sofort den ungeschlossenen Block.
:::

Nach dem inneren Kasten setzt der äußere nahtlos in seinem eigenen Stil fort.
:::

Soll ein Einschub den Hauptlesefluss nicht zerschneiden, genügt `placement="bottom"` oder `"top"`, damit er wie eine Abbildung an den Spaltenrand gleitet – genau wie die goldgerahmte Randbemerkung unten.

:index{term="Kästen!gleitend"}:::callout{type="aside" placement="bottom" title="Gleitender Kasten mit Markierung"}
Der Stil *Randbemerkung* verzichtet auf eine Flächenfüllung zugunsten einer schmalen Spalte aus goldenem Punkt und senkrechter Linie (`marker`) und gleitet an den Spaltenfuß, ohne den Satz davor zu zerteilen.
:::

:index{term="Chips und Farbfelder (:chip)"}Mitten im laufenden Satz stehen zudem feine Mikrobausteine bereit: `:chip[Esc]` setzt die Tastenkappe :chip[Esc], `:chip[aktiv]{style="state"}` zeigt den Status :chip[aktiv]{style="state"}, und `:mark[Wort]` färbt :mark[wichtige Stellen] sanft ein, während `:swatch{color="#1f7a6d"}` ein Farbfeld :swatch{color="#1f7a6d"} direkt in den Satz einfügt.

## Fußnoten und automatisches Register

**Fußnoten**:index{term="Fußnoten"} notieren Sie mit `[^id]` unmittelbar am erläuterten Wort[^notiz-beispiel] und definieren sie an beliebiger Stelle im Kapitel per `[^id]: Text`. Postext nummeriert automatisch in Lesereihenfolge – pro Kapitel, durchs ganze Buch oder pro Seite neu –, setzt sie unter einer feinen Trennlinie an den Fuß derselben Spalte und hält Verweis und Note auf derselben Seite zusammen.[^notiz-ausgleich] Wer Endnoten am Kapitelende vorzieht, stellt `footnotes.placement` schlicht auf `'chapterEnd'`.

[^notiz-beispiel]: Dies ist eine echte Spaltenfußnote, weiter unten im Markdown definiert und von der Engine selbst nummeriert.

[^notiz-ausgleich]: Beim Spaltenausgleich zieht Postext die exakte Höhe aller Fußnoten ab, sodass beide Spalten bündig schließen.

Das **Register**:index{term="Register (Stichwortverzeichnis)"} speist sich aus Marken direkt am Erklärort: `:index[Begriff]` druckt das Wort und registriert es zugleich; `:index{term="PDF!barrierefrei"}` legt still einen Untereintrag an, ohne den Satz anzutasten. Am Buchende sortiert `:::index` alle Einträge nach dem jeweiligen Sprachalphabet – im Deutschen samt Umlauten –, fasst aufeinanderfolgende Seiten zu Bereichen zusammen und macht im PDF jede Ziffer zum klickbaren Link.

## Erweiterte Tabellen und eigene Ressourcentypen

Postext-Tabellen können weit mehr als schlichte Textzeilen. Jede Zelle unterstützt Inline-Markdown, mehrere Absätze, kurze Listen, eigene Zellfarben – etwa für Summenzeilen – sowie kleine Grafiken oder Symbole. Der globale Stil `tableStyle` bestimmt Schrift, Kopffüllung, Innenabstand und Linienführung (`grid`, `horizontal`, `outer`, `none`), und der Tabelleneditor in der Sandbox transponiert Zeilen und Spalten auf Knopfdruck.

Neben den drei Standardtypen (*Abbildung*, *Tabelle*, *Video*) deklarieren Sie beliebig viele **eigene Ressourcentypen**:index{term="Ressourcen!eigene Typen"} – *Karte*, *Tafel*, *Diagramm*, *Dokument* oder *Beispiel*. Jeder Typ trägt Singular, Plural, Kurzpräfix für Verweise (`Kt.`), Zählmuster (`{h1}.{n}` oder durchlaufend), Legendenstil und Vorgabeplatzierung.

## Kästen mit eigenem Layout und Querverweise

:index{term="Kästen!mit eigenem Design"}Braucht ein Kasten eine feste grafische Anlage – etwa eine Steckbriefkarte, zwei gegenübergestellte Werte oder Text über einer Form –, erhält sein Stil ein eigenes **Design** (`design` mit `setsContent: true`). Platzhalter wie `{boxText}`, `{boxText.1}` und `{boxText.2}` lesen jeden Absatz des `:::callout`-Blocks und setzen ihn an exakte Koordinaten, ohne ein einziges Wort in die Konfiguration auszulagern.

Für große Fachbücher verfeinern Attribute das Register weiter: `main` hebt die Hauptfundstelle fett hervor, `range="start"` und `range="end"` spannen mehrseitige Bereiche auf (*28–31*), und `see` sowie `seealso` erzeugen Querverweise (*siehe auch …*). So wächst das Register organisch mit dem Manuskript.

:::callout{type="concept" title="Eine Quelle für Fußnoten, Legenden und Register"}
Beim Umstellen von Kapiteln läuft nichts auseinander: Verschieben Sie einen Abschnitt aus Kapitel 6 nach Kapitel 3, nummeriert Postext alle Abbildungen neu, nimmt Fußnoten mit und aktualisiert jeden Registereintrag im selben Lauf.
:::

## Legenden, Bildnachweise, Alternativtexte und PDF-Master

Eine gute Legende leistet weit mehr als bloß eine lose Zeile unter dem Rahmen. In Postext regelt `captionStyle` den exakten Abstand zur Grafik, den Stil des Präfixes (*Abbildung 6.1* fett in der aktuellen Teilfarbe) sowie das Format der **Quellen- oder Lizenzzeile** (`note`) in kleinerem, ruhigem Grau für Datenherkunft, Bildnachweis oder Creative-Commons-Angabe. Zugleich dient der zugehörige `altText` sowohl barrierefreien PDF/UA-Dateien als auch Screenreadern im Web und im EPUB 3.

:index{term="PDF-Master (pdfFile)"}Liegt eine komplexe Vektorgrafik aus Adobe Illustrator oder ein technischer Plan bereits als CMYK-Vektor-PDF mit Sonderfarben oder speziellen Schriften vor, hinterlegen Sie ihn direkt als **Druck-Master (`pdfFile`)**: Im Browser zeigt Postext die schlanke SVG- oder PNG-Vorschau für flüssiges Arbeiten, im finalen Druck-PDF bettet die Engine jedoch verlustfrei den originalen Vektor-Master ein.

## Bewährte Praxis für Bilder und Kästen im Betrieb

Mit drei klaren Gewohnheiten bleiben selbst reich bebilderte Fachkapitel leichtgewichtig, barrierefrei und optisch ausgewogen:

- **Spannweite gezielt wählen:** Reservieren Sie `span: "page"` für breite Panoramadiagramme und vielspaltige Tabellen, und nutzen Sie `span: "column"` für kompakte Grafiken, kleine Schaltbilder und kurze Vergleichstabellen.
- **Pixelmaße (`width` und `height`) bei Rasterbildern angeben:** Kennt das Manifest das exakte Seitenverhältnis vorab, reserviert der Umbruch den präzisen Platz noch vor dem Bilddekodieren, sodass beim Laden keinerlei Sprünge entstehen.
- **Kästen knapp und lesbar halten:** Ein wirkungsvoller Kasten bündelt einen klaren Gedanken in vier bis acht Zeilen; wächst er über eine halbe Spalte hinaus, erlaubt `keepTogether: false` einen sauberen Spaltenumbruch mit mindestens zwei Zeilen auf jeder Seite.
- **Einheitlichen Maßstab bei Vektorgrafiken wahren:** Zeichnen Sie eigene SVG-Diagramme in einem festen Verhältnis (wie die 4 Einheiten pro Millimeter dieses Leitfadens), damit sämtliche Beschriftungen über alle Kapitel hinweg dieselbe optische Schriftgröße tragen.

:::callout{type="try"}
Klicken Sie im Sandbox-Canvas auf die Legende eines der drei Vektordiagramme dieses Kapitels, stellen Sie seine Platzierung im Bedienfeld **Ressourcen** von `auto` auf `top` und verfolgen Sie, wie sich die Seite sofort neu ausgleicht.
:::

Nachdem Abbildungen, Tabellen, Kästen, Fußnoten und das automatische Register aus einer einzigen Quelle zusammenspielen, skalieren wir diese Regeln im nächsten Kapitel auf vollständige Bücher – gegliedert in farbige Teile und veröffentlicht in beliebig vielen Sprachen und Schriftsystemen.

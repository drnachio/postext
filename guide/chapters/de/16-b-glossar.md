# Glossar {style="glossary" summary="Zentrale Fachbegriffe der Buchtypografie und der Postext-Engine"}

**Affinität (*affinity*).** Wert (`upstream` oder `downstream`), der festlegt, an welcher Seite die Schreibmarke haftet, wenn ein UTF-16-Index genau auf einen automatischen Zeilenumbruch oder eine Bidi-Grenze fällt.

**Anschnitt (*Bleed*).** Äußerer Rand von 3 mm über das Endformat hinaus, damit Farbflächen, Bänder und Fotos nach dem Beschneiden ohne weiße Blitzer bis an die Blattkante reichen.

**Auftaktband.** Deklarativer Kopfbereich am Kapitelanfang mit Nummer, Rubrik, Titel und Vorspann randabfallend in der aktuellen Teilfarbe.

**Automatischer Buchrücken.** Rückenbreite, die Postext automatisch aus der tatsächlichen Seitenzahl, der Papierstärke (`folio.paper`) und der Bindung (`production`) berechnet.

**Bearbeitungsmodus (`editing: true`).** Satzmodus in `PostextContent`, der überhängende Endleerzeichen (`hangingSpaces`), führende Leerzeichen sowie leere Absätze und Übungsteile als echte Cursor-Haltepunkte erhält.

**Bildtafel (`plate`).** Abbildung auf einer eigenen Seite (oder randabfallend im Anschnitt ohne Kolumnentitel und Folio) unmittelbar nach ihrem Verweis.

**Burasagari (hängende Satzzeichen).** Japanische Satzregel, bei der Komma oder Punkt leicht über den Zeilenrand hinausragen dürfen, um die Zeilendichte gleichmäßig zu halten.

**CSL (*Citation Style Language*).** Offener Standard für `postext-citeproc`, der Literaturverweise (`[@schluessel]`) und Bibliografien nach Stilen wie APA, Chicago oder IEEE formatiert.

**Design-Slot.** Deklarative Vektorkomposition (Flächen, Linien, Bilder und Texte mit Platzhaltern) für Umschläge, Kapitelauftakte, Teiltitel und lebende Kolumnentitel.

**Dynamischer Verbinder (`connector`).** Gerade oder rechtwinklige Vektorlinie zwischen Rahmen einer zusammengesetzten Seite, die selbst bei veränderter Rahmenhöhe angedockt bleibt.

**Endformat (*Trim*).** Physische Endgröße des beschnittenen Buches nach der Schneidemaschine (in diesem Leitfaden 210 × 280 mm).

**EPUB 3 (fest und fließend).** Offener E-Book-Standard. Im *festen* Modus bleibt das Druckbild erhalten; im *fließenden* Modus wählen Leser Schrift, Größe und Ränder frei auf ihrem Gerät.

**Fließsatz.** Klassischer Umbruch, bei dem Absätze, Listen, Fußnoten und Gleitobjekte fortlaufend über Spalten und Seiten fließen – im Gegensatz zu zusammengesetzten Vorlagenseiten.

**Folio und Folio 3D.** *Folio* bezeichnet die gedruckte Seitenzahl. **Folio 3D** ist zudem der WebGL2-Buchviewer, der Papier, Grammatur, Bindung, Stanzungen, Sonderfarben und Studiolicht simuliert.

**Furigana (Ruby).** Kleine Lesehilfe über oder neben einem japanischen Zeichen, in Postext in der knappen Form `{Kanji|Lesung}` notiert.

**Geschichtete Konfiguration.** Prinzip, das gemeinsame Buchregeln (`config`) von einzelnen sprach- oder schriftspezifischen Abweichungen (`localized`) innerhalb einer einzigen `.postext`-Datei sauber trennt.

**Gespiegelte Stege (`mirror: true`).** Regel, die linke und rechte Ränder als *Bundsteg* (innen) und *Außensteg* (Beschnitt) deutet und zwischen gerader und ungerader Seite exakt spiegelt, damit beide Hälften eines offenen Buches ausgewogen liegen.

**Gleitobjekt (*Float*).** Abbildung, Tabelle, Video oder Kasten mit Verweis `:ref{id="…"}`, den die Engine am ersten freien Platz nach der Erwähnung platziert – niemals davor.

**Grauwert, typografischer.** Optischer Eindruck einer ruhigen, gleichmäßig dichten Textfläche ohne weiße Gießbäche dank gut ausgewogener Wortabstände und stabilem Durchschuss.

**Grundlinienraster.** Gemeinsamer vertikaler Takt aus dem Zeilenabstand des Grundtexts, auf dem alle Zeilen spaltenübergreifend und registerhaltig durch das Papier einrasten.

**IDML.** Offenes XML-Format von Adobe InDesign, das Postext für Studio-Feinschliff exportieren sowie zur Migration bestehender Bücher analysieren kann.

**Initiale (*Drop Cap*).** Groß gesetzter Anfangsbuchstabe eines Kapitels über mehrere Zeilen des ersten Absatzes (`headings.levels[].dropCap`), oft gefolgt von Wörtern in Kapitälchen.

**Kaschida.** Kalligrafische Dehnung von Verbindungsstrichen im Arabischen für Blocksatz ohne Worttrennung oder unnatürliche Lücken.

**Kinsoku.** Chinesische und japanische Interpunktionsregeln, die schließende Zeichen am Zeilenanfang sowie öffnende Zeichen am Zeilenende verbieten.

**Knuth–Plass.** Dynamischer Programmieralgorithmus (in WebAssembly), der jeden Absatz mittels Boxen, Leim und Strafen ganzheitlich für ruhige Zeilenumbrüche bewertet.

**Kolophon.** Verlags- und Produktionsvermerk am Anfang oder Ende eines Buches mit Angaben zu Schriften, Satz und Lizenz der Ausgabe.

**Kolumnentitel (*Running Head*).** Kopfzeile mit Buchtitel auf geraden und Kapitelname auf ungeraden Seiten über dynamische Platzhalter wie `{chapterTitle}`.

**Konvergenzschleife.** Zyklus aus höchstens fünf Durchgängen, in dem Postext Blöcke platziert, Konflikte erkennt und die günstigste Korrektur anwendet, bis die Geometrie ruht.

**OffsetMap.** JSON-serialisierbare Verschiebungskarte aus `applyEdits()`, mit der `mapOffset()` beliebige UTF-16-Positionen (Cursor, Auswahl, Lesestand) sicher auf die neue Fassung überführt.

**Overscan.** Zusätzliche Nachbarseiten ober- und unterhalb des sichtbaren Bereichs, die `postext-viewer` vorgezeichnet hält (Standard: zwei) – für flüssiges Scrollen bei begrenztem Speicher.

**Papierstärke (Dicke).** Reale Blattdicke in Mikrometern (µm). Gemeinsam mit der Seitenzahl bestimmt sie die exakte Rückenbreite auf dem Druckumschlag und in Folio 3D.

**Parität (Verso und Recto).** Seitenlage im offenen Buch: Gerade Seiten (**Verso**) liegen links, ungerade (**Recto**) rechts.

**Partieller Lack (*Varnish*).** Selektive Druckveredelung (Glanz, Seidenmatt oder Matt) auf gewählten Zonen mit eigener Druckplatte und realistischer Lichtreaktion in Folio 3D.

**PDF/UA und PDF/X.** Zwei Standards aus Postext: **PDF/UA** liefert Struktur-Tags für Barrierefreiheit; **PDF/X** erstellt Druckdaten mit ICC-Profil, CMYK, Anschnitt und Sonderfarben.

**Platzhalter, dynamische.** Marken in geschweiften Klammern wie `{chapterTitle}`, `{pageNumber}` oder `{attr.lead}`, die Umschläge, Auftakte und Kolumnentitel direkt aus dem Markdown füllen.

**Postext-Paket (`.postext`).** Offenes, eigenständiges ZIP-Archiv mit `preset.json`, Markdown-Kapiteln je Sprache, Grafikressourcen, Schriften und Umschlagtexten (`cover.md`).

**PostextViewer (`postext-viewer`).** Offizielles Paket für den einbettbaren Seiten-Viewer mit virtualisiertem Canvas-Fenster, Markdown-Auswahl, Marken, Ebenen und Live-Bearbeitung.

**Preflight.** Automatische Druckvorstufenprüfung vor dem Export auf Bildauflösung (300 dpi), Farbraum, reines Schwarz im Fließtext, Anschnitt und Mindestlinienstärken.

**Prüfung (Bedienfeld).** Live-Audit in der Sandbox – entsprechend `postext check` –, das Überläufe, Kontrastmängel, schwache Bildauflösung oder verdeckte Rahmen samt Sprung ins Markdown meldet.

**Satzbreite.** Nutzbare Breite einer Textspalte. Für ermüdungsfreies Lesen liegt sie idealerweise zwischen 45 und 75 Zeichen pro Zeile.

**Schusterjunge, Hurenkind und Ausgangszeile (*Runt*).** Drei klassische Satzfehler: erste Absatzzeile allein unten, letzte allein oben und kurzes Einzelwort am Absatzschluss.

**SCORM.** Standard für interaktive E-Learning-Kurse (etwa für Moodle), erzeugt aus Büchern mit `:::exercise`-Blöcken direkt in der Sandbox.

**Sicherer Bereich (`safeArea`).** Geschütztes Rechteck über Foto oder Comic-Panel, damit die Engine Randstreifen knapp beschneiden kann, ohne je das Hauptmotiv anzuschneiden.

**Silbentrennung (*Hyphenation*).** Gesteuerte Trennung langer Wörter am Zeilenende nach den Regeln der jeweiligen Sprache für ausgewogenen Blocksatz.

**Sonderfarbe (*Spot Ink*).** Eigenständige Druckfarbe jenseits von CMYK (wie `PANTONE 871 C` in diesem Leitfaden), ausgegeben auf einer eigenen `Separation`-Platte im PDF/X.

**Spaltenabstand (*Gutter*).** Der Weißraum zwischen zwei Nachbarspalten einer Seite beziehungsweise der innere Steg am Buchfalz.

**Stanzung (`diecut`).** Physischer Ausschnitt durch ein oder mehrere Blätter aus `dieCuts.shapes`: Text umfließt die Öffnung, und das PDF enthält die technische Kontur `CutContour`.

**TapesKey.** Kapitelschlüssel für den Worker-Pool (`createLayoutWorker`), der Absatzmessungen zwischenspeichert und unveränderte Seiten ohne Flimmern direkt an `setDocument()` weiterreicht, sodass lange Kapitel flüssig reagieren.

**Teilfarbe (`band`).** Dynamisches Paletten-Token, das jeder `:::part`-Block per `palette` neu färbt und damit Teiltitel, Auftaktbänder, Überschriften, Folios und Verweise einfärbt.

**Textanker.** Kompaktes JSON-Objekt (`TextAnchor`) mit UTF-16-Bereich, Wortlaut und bis zu 32 Zeichen Kontext je Seite, um Marken nach Überarbeitungen zuverlässig wiederzufinden.

**TextRect.** Geometriefragment aus `rangeRects()` je zusammenhängendem Zeilenstück mit Begrenzungsbox `rect`, exaktem Polygon `quad` (für Drehung/Vertikalsatz), `baseline` und `fontSize`.

**Überdrucken (*Overprint*).** Druckregel, bei der eine Farbe (etwa reines Textschwarz oder Lack) ohne Aussparen über den Hintergrund druckt und weiße Passerblitzer verhindert.

**Verovio.** Bei Bedarf geladene Bibliothek für vektoriellen Notenstich aus ABC, MusicXML, MEI oder Humdrum.

**Virtueller Dokumentbaum (VDT).** Unveränderliche Zwischendarstellung eines gesetzten Buches mit genauen Koordinaten jeder Zeile, Glyphe und Grafik als gemeinsame Basis aller Ausgaben.

**Voraus-Layout (*Layout Ahead*).** Schnellpfad des Editors (`createPageEditor`), der den aktiven Absatz lokal in ~8 ms neu setzt, während der Web Worker das Kapitel im Hintergrund aktualisiert.

**WebMCP.** Werkzeugschnittstelle der Sandbox, über die KI-Agenten Bücher live im Browser prüfen, korrigieren und gestalten können.

**Zusammengesetzte Seite.** Seite aus einer Vorlage (`pageTemplates`) mit benannten Rahmen (`:::frame`), wiederholbaren Rastern und Verbindern – alle Formregeln leben in der Konfiguration, der gesamte Text im Markdown.

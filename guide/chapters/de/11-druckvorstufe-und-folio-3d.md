# Druckvorstufe, Veredelungen und Folio 3D {#press lead="Eine Druckerei stellt ganz andere Fragen als ein Bildschirm: Reicht die Bildauflösung, druckt Fließtext in reinem Schwarz auf einer Platte, gibt es Sonderfarben oder Stanzen und wie breit wird der echte Buchrücken? Postext löst all das und lässt Sie das Buch vor dem ersten Andruck in 3D in die Hand nehmen." summary="Prüfung, Kontrast, CMYK/ICC-Farben, Sonderfarben, Stanzen, Umschlag, PDF/X und Folio 3D"}

:index{term="Sonderfarben (PANTONE)"}Zwischen einer Datei, die am Monitor überzeugt, und einem druckreifen Bogen liegen entscheidende technische Details. Aus vier Farben (CMYK) aufgebauter Fließtext erzeugt beim kleinsten Passerversatz unscharfe Ränder; ein 90-dpi-Foto wirkt am Bildschirm passabel, matscht aber auf Bilderdruckpapier zu; ein Band ohne Anschnitt hinterlässt nach dem Schneiden weiße Blitzer. Postext bringt sämtliche Prüfungen und Werkzeuge der **professionellen Druckvorstufe** direkt in Engine und Sandbox mit – reproduzierbar bei jedem Export.

Dieses Kapitel begleitet diesen letzten Weg in die Druckerei: von laufenden Integritäts- und Kontrastprüfungen über ICC-Farbkonvertierung, metallische Sonderfarben, Stanzkonturen und die automatische Berechnung des Buchrückens bis zur physischen Begutachtung jedes gebundenen Exemplars in Folio 3D.

## Laufende Prüfung, Kontrast und Preflight

:index{term="Prüfung!Preflight"}Während Sie arbeiten, untersucht das Bedienfeld **Prüfung** (sowie `postext check` im Terminal) das gesamte Buch im Hintergrund in drei Prüfgruppen:

- **Integrität und Satz:** meldet defekte `:ref`-Verweise, fehlende Glyphen in Schriften, Rahmenüberläufe auf Vorlagenseiten, übersprungene Überschriftenebenen, stark aufgelockerte Zeilen sowie versehentlich in die Konfiguration geratenen Buchtext.
- :index{term="WCAG-Kontrast"}**Barrierefreiheit und WCAG-Kontrast:** berechnet das Kontrastverhältnis jeder Text-Hintergrund-Paarung – in Fließtext, Überschriften, Kästen, Tabellen und Code –, unterscheidet AA und AAA für kleine Schriftgrade und warnt bei kritischen Kombinationen.
- **Druck-Preflight:** prüft vor dem PDF-Export, ob jedes Foto in seiner gedruckten Endgröße die Mindestauflösung erreicht (Standard 300 dpi; Warnung unter 150 dpi), ob bei CMYK-Ausgabe keine unkonvertierten RGB-Bilder verbleiben, ob randabfallende Flächen mindestens 3 Millimeter Anschnitt besitzen und keine zu feinen Haarlinien ausbrechen.

## CMYK-Farbe, Sonderfarben und Veredelungen

:index{term="reines Schwarz (K100)"}:index{term="PDF!PDF/X-1a und PDF/X-4"}:index{term="CMYK und ICC-Profile"}Bildschirmfarben leben in RGB, doch Offset- und Digitaldruck arbeiten mit realen Druckfarben. Postext konvertiert das Buch über echte **ICC-Profile** (etwa *FOGRA39* in Europa oder *SWOP* in Nordamerika), hält Fließtext in **reinem Schwarz (`K = 100 %`)** mit gezieltem Überdrucken frei von Blitzern und schreibt standardkonforme **PDF/X-1a**- sowie **PDF/X-4**-Daten für die direkte Übergabe an die Druckerei.

Über die Vierfarbskala hinaus unterstützt die Palette **Sonderfarben** (*Spot Inks*, etwa Pantone) und **Veredelungen**:

- **Metallfarben und Folienprägung (*Foil*):** In diesem Leitfaden ist das Gold (`#d8a21b`) als metallisches `PANTONE 871 C` deklariert. Am Monitor erscheint es als klares Ockergold; im PDF/X reist es auf seiner eigenen `Separation`-Platte, und in Folio 3D schimmert es beim Kippen wie echtes Metall im Licht.
- :index{term="partieller Lack"}**Partieller Lack (Glanz, Seidenmatt oder Matt), Deckweiß auf dunklen Papieren und Leuchtfarben:** werden in Palette oder Umschlag angelegt und Platte für Platte in der Separationsvorschau der Sandbox kontrolliert – einschließlich wirtschaftlichem **Zweifarbendruck** (Schwarz plus eine Hausfarbe).

## Stanzungen und vollständiger Umschlagbogen

Manche Publikationen – Bilderbücher, Architekturkataloge, Sonderausgaben – durchbrechen das Papier mit einer **Stanze**:index{term="Stanzungen (Die-Cuts)"}. In Postext liegen Stanzformen unter `dieCuts.shapes`, während das Kapitel sie lediglich per `:::diecut{die="fenster"}` aufruft. Wie :ref{id="die-cut"} zeigt, umfließt Text das Fenster selbsttätig, die Rückseite spiegelt den Ausschnitt, im Druck-PDF erscheint die technische Kontur `CutContour` und Folio 3D zeigt den Durchbruch über mehrere Blätter hinweg.

:index{term="Umschlag und automatischer Buchrücken"}Für die Buchbinderei setzt das **Umschlagsystem** (`production` + `cover` + `cover.md`) den kompletten Druckbogen aus :ref{id="print-cover-imposition"}: Rückseite, Klappen, Falzmarken, Anschnitt, Lackaussparungen sowie einen **automatisch berechneten Buchrücken** aus realer Seitenzahl und tatsächlicher Papierdicke. Wechseln Sie das Papier oder kommen zwanzig Seiten hinzu, passen sich Rückenbreite und Rückentext sofort an; zudem pflegen Sie verschiedene Ausstattungen (etwa *Broschur* und *Hardcover*) mit eigener ISBN und Strichcode im selben Projekt.

## Das Buch als physisches Objekt: Folio 3D

Ein Satzbild besteht aus zweidimensionalen Ebenen, ein fertiges Buch jedoch aus Gewicht, Papierhaptik und Licht. Die Ansicht **Folio 3D**:index{term="Folio 3D"} (`postext-folio`) auf Basis von WebGL2 nimmt genau Ihre gesetzten Seiten und bindet sie in Echtzeit auf einem virtuellen Arbeitstisch.

:index{term="Folio 3D!Fadenzähler"}:index{term="Papiersorten (Folio)"}In Folio blättern Sie Seiten an der Ecke um, sehen die natürliche Blattwölbung zum Bund hin, prüfen Typografie oder Mikrotext mit dem eingebauten Fadenzähler, spielen Videos direkt auf der Seite ab und beurteilen, wie Bilder über den Bund laufen. :ref{id="paper-stocks"} stellt alle **sieben physischen Papiersorten** vor – vom 40-g/m²-Dünndruck bis zum 1250-g/m²-Pappbilderbuchkarton – samt Einfluss auf Opazität, Glanz und reale Blockstärke.

:index{term="Einlagen (:::paper)"}Zudem wählen Sie zwischen Klebebindung (*Perfect*), Festeinband mit geradem oder rundem Rücken, Spiralbindung, Rückendrahtheftung oder Pappbilderbuch, fügen per `:::paper{…}` andersartige Papierlagen ein (etwa Bildtafeln auf glänzendem Bilderdruck mitten in einem Werkdruck-Roman) und drehen das Buch unter einstellbarem Studiolicht über dem Arbeitstisch, um Glanzlack, Papiermaserung und metallischen Golddruck realistisch vor dem ersten Andruck zu prüfen.

:::callout{type="try"}
Wechseln Sie in der Sandbox-Leiste auf **Folio 3D**. Ziehen Sie eine Seitenecke zum Blättern, kippen Sie das Buch mit der rechten Maustaste und achten Sie auf den metallischen Glanz von `PANTONE 871 C` auf Titel und Linien. Öffnen Sie danach **Design › Folio** und wechseln Sie das Papier zu *Werkdruckpapier chamois*, um sofort zu beobachten, wie sich Rückenstärke, Opazität und Anmutung des Buches verändern.
:::

## Checkliste vor der PDF/X-Übergabe an die Druckerei

Prüfen Sie vor dem Versand der Reinzeichnung fünf Punkte unter **Export › Druckvorbereitung** oder mit `postext pdf --pdfx`:

1. **Farbprofil und Konvertierung:** Wählen Sie das geforderte ICC-Profil (*FOGRA39* für europäisches Bilderdruckpapier, *PSO Uncoated* für Naturpapier, *GRACoL* in Nordamerika) und prüfen Sie den Gesamtfarbauftrag (*TAC*).
2. **Anschnitt und Schnittmarken:** Aktivieren Sie `page.cutLines` und stellen Sie sicher, dass Teiltitel, Umschlag, Auftaktbänder und Bildtafeln 3 mm über das Endformat laufen.
3. **Reines Schwarz im Grundtext:** Vergewissern Sie sich in der Farbtabelle, dass der Haupttext ausschließlich auf der `K`-Platte überdruckend separiert und nicht vierfarbig aufgebaut ist.
4. **Sonderfarben- und Lackauszüge:** Schalten Sie im Separationsprüfer der Sandbox jede Platte (C, M, Y, K und `PANTONE 871 C`) einzeln zu und ab, damit nur beabsichtigte Elemente auf der Sonderplatte landen.
5. **Umschlagbogen und reale Papierstärke:** Exportieren Sie den Bogen per `postext cover` erst nach Festlegung des finalen Papiers in `folio.paper`, damit die Rückenbreite zehntelmillimetergenau zur Bindung passt.

## Metallfarben und Lacke in der Konfiguration anlegen

Eine Sonderfarbe mit Veredelung steht unmittelbar in der Hauspalette; jedes Element mit diesem Token erbt automatisch sowohl die PDF/X-Platte als auch den Metallglanz in Folio 3D:

:::callout{type="syntax" title="Metallische Sonderfarbe in der Palette"}
```json
{
  "id": "gilt",
  "value": {
    "hex": "#d8a21b",
    "model": "spot",
    "spot": {
      "name": "PANTONE 871 C",
      "cmyk": { "c": 15, "m": 38,
                "y": 100, "k": 3 },
      "finish": { "kind": "metallic" }
    }
  }
}
```
:::

## Papierlagen mischen und Folio 3D aus Code einbinden

Für einen Fotobogen oder Vorsatzblätter in anderem Papier umschließen Sie den Abschnitt einfach mit `:::paper` samt Sorte und Grammatur (etwa `coatedGloss` mit 170 g/m²): Beim Durchblättern in Folio 3D ändern sich Glanz, Opazität und Blattstärke genau an diesen Blättern. Für eine interaktive 3D-Vorschau im eigenen Onlineshop oder Verlagskatalog lädt das eigenständige Paket `postext-folio` jede `.postext`-Datei in wenigen Zeilen JavaScript über WebGL2 – samt realistischem Blättern, Lichtreflexen und Fadenzähler.

:::callout{type="concept" title="PDF/X-1a oder PDF/X-4 für Ihre Druckerei?"}
Wählen Sie **PDF/X-4**, wann immer Ihre Druckerei moderne Workflows nutzt: Es bewahrt native Transparenzen, Ebenen und ICC-Profile. Greifen Sie nur dann zu **PDF/X-1a**, wenn ein klassischer Betrieb reduzierte Transparenzen und reines CMYK fordert – Postext liefert beides unverändert aus demselben Buch.
:::

## Softproof am Bildschirm und 3D-Bindearten

:index{term="Softproof am Bildschirm"}Die Sandbox bietet einen gemeinsamen **Softproof** in Canvas und Folio 3D, der Papierweiß, realistisches Tiefschwarz auf Naturpapier und den Farbraum des gewählten ICC-Profils simuliert – samt Einzelansicht jeder Druckplatte (C, M, Y, K und Sonderfarben).

:index{term="Folio 3D!Bindearten"}Folio 3D bildet fünf Bindearten nach `production` und `folio` exakt ab: **Klebebindung (Broschur)**, **Festeinband** (gerader oder runder Rücken), **Rückendrahtheftung**, **Spiralbindung** und **Pappbilderbuch** – und zeigt im bewegten Licht unmittelbar das Spiel aus Glanzlack und Gold.

Prüfen Sie vor der Druckfreigabe auch das Aufschlagverhalten am Bund, kontrollieren Sie Legenden und Mikrotext im Fadenzähler im Maßstab 1:1 und laden Sie den Umschlagbogen mit fertig berechneten Falzmarken für die Buchbinderei herunter.

### Abschluss und Archivierung der Reinzeichnung

Lassen Sie vor der Druckfreigabe **Prüfung** im Preflight-Profil bis auf null Hinweise durchlaufen und archivieren Sie neben dem endgültigen PDF/X stets das komplette `.postext`-Paket samt Schriften und Ressourcen: So gelingt jede Nachauflage oder Übersetzung Jahre später exakt originalgetreu.

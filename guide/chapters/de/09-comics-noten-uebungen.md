# Comics, Musikpartituren und interaktive Übungen {#comics lead="Auf den ersten Blick wirken ein Comic, eine Partitur und ein Arbeitsheft fremd für eine Text-Engine. Doch alle drei teilen denselben Kern: strukturierten Klartext, auf den Postext präzise Regeln für Lettering, Notenstich und Auswertung anwendet." summary="Comic-Streifen und -Seiten, Notensatz mit Verovio, zwölf Übungstypen und SCORM"}

:index{term="Verovio (Notensatz)"}Was Postext von gewöhnlichen Satzsystemen abhebt, ist sein Verständnis für Bücher, die Prosa mit anderen visuellen Sprachen verbinden: Bildergeschichten, geschriebene Musik und interaktives Lernmaterial. In allen drei Fällen gilt dieselbe klare Trennung: Zeichnungen und Stile wohnen in Ressourcen und Konfiguration, während Dialoge, Noten und Aufgaben samt Lösungen im Markdown des Kapitels stehen.

## Comics: Panels, Sprechblasen und Übersetzung ohne Retusche

Im herkömmlichen Comic-Satz zwingt jede Übersetzung dazu, den Text mühsam aus den Zeichnungen zu retuschieren und jede Sprechblase neu zu setzen. Postext dreht diesen Ablauf um:index{term="Comics"} und beginnt bei **sauberen, textfreien Zeichnungen**.

:index{term="Comic-Streifen (:::strip)"}Auf jedem Bild markieren Sie einmalig den sicheren Zuschnitt, die Mundposition jedes Sprechers sowie Gesichter, die Sprechblasen freihalten müssen. Das Skript steht anschließend im Kapitel in `:::page` (ganze Comic-Seite) oder `:::strip` (gleitender Streifen im Artikel), mit knapper Rasterangabe wie `30 [30 | 20 | *] / *` und einer Zeile pro Wortmeldung (`editor: …`, `sfx: …`).

Die Engine lettert:index{term="Lettering"} alle Blasen in einheitlicher Schriftgröße, formt ausgewogene Ovale, richtet das Schwänzchen exakt auf den Sprecher, verbindet Doppelaussagen derselben Figur zu Zwillingsblasen und **verkleinert niemals die Schrift**, um langen Text hineinzuzwängen. In arabischen oder japanischen Ausgaben (Manga) dreht sich die Lesereihenfolge automatisch auf rechts-nach-links – bei Bedarf sogar vertikal –, ohne eine einzige Zeichnung anzufassen.

Der Streifen in :ref{id="guide-strip"} wurde live beim Setzen dieses Kapitels beschriftet: Die drei Bilder enthalten kein einziges Wort; die Texte stammen aus drei Zeilen Markdown.

:::strip{split="* | * | *" span=page placement=top caption="Automatisch von Postext geletterter Streifen. Alle drei textfreien Zeichnungen werden über Sprachausgaben geteilt; Sprechblasen und Soundwort entstehen aus drei Zeilen im Markdown dieses Kapitels." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: Die deutsche Fassung läuft auf Seite 212 eine Zeile über!
::panel{art=strip-screen}
designer: Keine Sorge: Wir feilen am Absatz, nicht an der ganzen Seite.
::panel{art=strip-book}
sfx: ZACK!
:::

## Musikpartituren direkt aus Klartext gestochen

Auch **Musiknotation**:index{term="Musiknotation"} schreiben Sie unmittelbar ins Kapitel – in umzäunten Blöcken genauso einfach wie Programmcode. Postext unterstützt vier etablierte Standards der Musikwelt:

- **ABC:** kompakt, menschenlesbar und rasch getippt für Melodien, Schulen und Liederbücher.
- :index{term="Musiknotation!ABC und MusicXML"}**MusicXML:** das Austauschformat aus MuseScore, Dorico, Sibelius und Finale.
- **MEI:** der wissenschaftliche Standard für kritische Ausgaben und Musikologie.
- **Humdrum:** verbreitet in der Harmonieanalyse und Chorliteratur.

Unter der Haube nutzt Postext **Verovio** (die Notensatz-Engine der Music Encoding Initiative), sticht die Partitur exakt auf Spaltenbreite, bricht längere Stücke sauber zwischen Systemen über Spalten und Seiten um – ohne je eine Notenzeile zu zerschneiden – und gibt jede Note als reinen Vektor samt Alternativtext aus. Zudem lädt der Notensetzer nur bei Bedarf, sodass ein reiner Roman keinerlei Ballast trägt.

Die folgende Melodie in G-Dur entsteht aus nur sechs Zeilen ABC-Notation direkt in dieser Kapiteldatei und wird live beim Umbruch gestochen:

```abc {alt="Kurze Melodie in G-Dur im Dreivierteltakt"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
```

## Übungen und Arbeitshefte: vom Papier ins digitale Klassenzimmer

:index{term="Lehrerausgabe"}:index{term="Lösungsschlüssel"}Ein Schul- oder Arbeitsbuch mit Übungen von Hand zu setzen ist notorisch fehleranfällig: Lücken müssen gleich lang sein, um keine Lösung zu verraten, Auswahlkreise müssen einheitlich sitzen, der Lösungsteil muss zur Aufgabennummer passen und die Lehrerausgabe druckt Antworten in Akzentfarbe.

In Postext steht jede Aufgabe in einem Block `:::exercise` … `:::`:index{term="Übungen"} in sofort verständlichem Markdown. Kontrollkästchen (`- [ ]` / `- [x]`) ergeben Multiple Choice; doppelte Klammern (`[[Antwort]]`) erzeugen gleichmäßig bemaßte Schreiblücken; Pfeile (`A -> B`) bauen Zuordnungen. :ref{id="exercise-types"} fasst alle **zwölf Übungstypen** zusammen – samt automatisch erzeugter Suchsel, Kreuzworträtsel und schriftlicher Rechenaufgaben.

Die drei folgenden Blöcke sind echte Übungen zu diesem Leitfaden. Im PDF lassen sie sich mit Bleistift bearbeiten; in der HTML- und EPUB-Ansicht prüfen Sie Ihre Antworten sofort:

:::exercise{level=1}
Welches Element wird in Postext stets in der Konfiguration festgelegt und niemals im Markdown eines Kapitels?

- [ ] Der Text der Überschriften und Absätze
- [x] Die Teilfarbe der Kapitelauftakte
- [ ] Auf welche Abbildung ein Satz verweist
:::

:::exercise{bank level=2}
Ergänzen Sie die Sätze aus dem Wortkasten. Zwei Wörter bleiben übrig:

1. Eine Abbildung gleitet an den ersten freien Platz nach ihrem [[Verweis]].
2. Der Knuth–Plass-Algorithmus prüft den [[ganzen]] Absatz.
3. Eine zusammengesetzte Seite nutzt eine [[Vorlage]].

::bank[Steg | Spalte]
:::

:::exercise{level=2}
Ordnen Sie jedes Ausgabeformat seinem natürlichen Ziel zu:

- PDF/X -> Professioneller Druck
- EPUB 3 -> E-Book-Lesegerät
- SCORM -> Lernplattform
:::

## Lösungsschlüssel, Lehrerausgabe und SCORM-Kurse

:index{term="Übungen!Hinweise und Lösungen"}Jede auswertbare Übung erzeugt automatisch ihren **Lösungsschlüssel** (mit Tipps `:::hint` und Erklärungen `:::solution`). Eine einzige Einstellung bestimmt den Ort der Antworten: ausgeblendet, direkt darunter, am Kapitelende, in einem Schlusskapitel `:::solutions` oder farbig überdruckt als **Lehrerausgabe** – alles aus derselben Datei.

In HTML und EPUB antworten Lernende direkt am Bildschirm mit Sofortrückmeldung und Screenreader-Unterstützung. Für Lernplattformen wie **Moodle** verpackt der **SCORM**-Export:index{term="SCORM"} das Buch als Standardkurs mit Seitenfortschritt, Punktewertung und Versuchszählung bei voll erhaltener Buchgestaltung.

:::callout{type="try"}
Wechseln Sie in der oberen Sandbox-Leiste zur Ansicht **HTML** und lösen Sie die drei Übungen dieser Seite. Klicken Sie auf *Prüfen*, um die interaktive Auswertung zu erleben, und schalten Sie danach auf **PDF** zurück, um die Druckfassung zu vergleichen.
:::

## So schreiben Sie einen Comic-Streifen im Markdown

Obwohl :ref{id="guide-strip"} wie klassisches Handlettering wirkt, umfasst sein Quelltext nur acht Zeilen: `split` teilt die Breite in drei Panels (`* | * | *`), `::panel` verknüpft jedes textfreie Bild und jeder Sprecher nutzt seinen Anker:

```markdown {title="streifen-beispiel.md"}
:::strip{split="* | * | *" span=page}
::panel{art=strip-proof}
editor: Läuft eine Zeile über!
::panel{art=strip-screen}
designer: Wir feilen am Absatz.
::panel{art=strip-book}
sfx: ZACK!
:::
```

:index{term="Comics!Sprechblasentypen"}Den passenden Blasentyp wählen Sie in geschweiften Klammern direkt am Sprecher – etwa `maya{whisper}:` für Flüstern, `maya{thought}:` als Gedanke, `maya{shout}:` als Ruf oder `caption:` für einen Erzählkasten –, ohne die Panelgeometrie oder Zeichnung zu verändern.

## Übungen mit Tipps und Lösungen verfassen

Mit `:::exercise` definieren Sie Schwierigkeitsgrade (`level=1..3`), Symbole, den Wortkasten `::bank[…]` sowie optionale Blöcke `:::hint` (Tipp am Bildschirm) und `:::solution` (Erklärung für den Lösungsteil):

```markdown {title="uebung-beispiel.md"}
:::exercise{level=2}
Ein Absatz bricht [[ganz]] um.

:::hint
Denken Sie an Knuth–Plass.
:::

:::solution
Knuth–Plass prüft alle Zeilen des
Absatzes, bevor Umbrüche feststehen.
:::
:::
```

## Ein Lehrbuch als Moodle-Kurs veröffentlichen

Für Schulbuchverlage und Bildungsteams bedeutete der Schritt vom gedruckten Heft ins Online-Lernen bisher doppelten Satz. Beim **SCORM**-Export von Postext bewahrt das Paket das komplette Erscheinungsbild – Typografie, Vektorgrafiken, Mathematik, Partituren und Vorlagenseiten – und ergänzt standardkonforme SCORM-1.2-/2004-Verfolgung: besuchte Seiten, gewichtete Aufgabenbewertung, Wiederholungslimits sowie volle Tastatur- und Screenreader-Bedienbarkeit.

:::callout{type="concept" title="Ein Manuskript, vier Verlagsprodukte"}
Aus einem einzigen Arbeitsheft in Markdown liefern Sie gleichzeitig das **gedruckte Schülerbuch**, die **gedruckte Lehrerausgabe** mit farbigen Lösungen, das **interaktive EPUB 3** und den **SCORM-Kurs** für die Lernplattform.
:::

## Stile für Comics, Noten und Übungen anpassen

Jedes dieser drei Spezialformate übernimmt die visuelle Identität Ihres Buches über einen eigenen Konfigurationsblock, ganz ohne Eingriffe in einzelne Kapiteldateien:

- **Comics (`comics`):** Legen die einheitliche Lettering-Schrift und -Größe (`lettering`), sämtliche Sprechblasenstile (Dialog, Gedanke, Flüstern, Ruf und Soundwort `sfx`), die Stegbreite zwischen Panels, die Rahmenstärke sowie die Zeichenrichtung (`artDirection: "rtl"` für Manga) zentral fest.
- **Notensatz (`scoreStyle`):** Wählen die gewünschte Notenschrift (Bravura, Leland oder Petaluma), die Systemhöhe in Millimetern, die automatische Taktnummerierung, Systemabstände sowie die Einbettung von Liedtexten unter dem Notensystem.
- **Übungen (`exerciseStyles`):** Gestalten die nummerierte Aufgabenplakette (eckig, abgerundet oder kreisrund in der aktuellen Teilfarbe), die Auswahlzeichen (Kreise, Kästchen oder Buchstaben), die Strichstärke der Schreiblücken, die Schwierigkeitspunkte und die Gestaltung des Wortkastens.

So wahren Sprachlehrbücher, Musikschulen, Liederbücher und Graphic Novels über Hunderte Seiten hinweg genau dieselbe typografische Geschlossenheit wie das übrige Verlagsprogramm.

## Geführtes Lesen im EPUB und Notenimport

:index{term="Comics!Guided View im EPUB"}Beim Export eines Comics als festes EPUB 3 nutzt Postext die exakten Panelkoordinaten automatisch für **Guided View**: Auf kleinen Displays und Smartphones springen Leser ohne lästiges Zoomen Panel für Panel in der korrekten Leserichtung (westlich oder Manga) durch jede Doppelseite.

Ebenso binden Sie umfangreiche Partituren aus MuseScore, Dorico oder Sibelius als `score`-Ressource in MusicXML oder MEI ein, zitieren sie gewohnt per `:ref{id="…"}` und erhalten eigene Nummerierung, Legende, automatischen Systemumbruch über Seiten hinweg sowie gestochen scharfen Vektordruck im finalen PDF.

Mit diesen Werkzeugen endet Teil III jenseits des klassischen Fließtexts. Im folgenden vierten Teil bringen wir alle gesetzten Seiten aus der interaktiven Sandbox in die digitalen Ausgaben und schließlich direkt in die professionelle Druckvorstufe.

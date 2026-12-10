:::part{number="II" title="Typografisches Handwerk" palette="band=#8f6408"}
4. Die Kunst der Zeile und des Absatzes
5. Seite, Grundlinienraster und Spalten
6. Abbildungen, Tabellen, Kästen und Fußnoten
7. Bucharchitektur und mehrsprachige Ausgaben
:::

# Die Kunst der Zeile und des Absatzes {#tipografia lead="Ein Absatz von verlegerischer Qualität wird nie Zeile für Zeile umbrochen. Postext prüft den gesamten Block zugleich, wägt Wortabstände, Trennstriche und Waisenwörter ab und wählt die ruhigste Textur für das Auge." summary="Knuth–Plass-Algorithmus, Silbentrennung, Weltschriften, Hurenkinder, Listen und Mathematik"}

:index{term="Grauwert, typografischer"}Der Unterschied zwischen einer Seite, die stundenlang zum Lesen einlädt, und einer, die schon im dritten Absatz ermüdet, liegt oft in etwas kaum bewusst Benanntem: dem **typografischen Grauwert**. Kneifen Sie vor einem gut gesetzten Buch die Augen leicht zusammen, wirkt jede Spalte wie eine ruhige graue Fläche – ohne weiße Gießbäche, die senkrecht durchs Bild rinnen, und ohne gepresste neben weit aufgerissenen Zeilen.

Browser und viele Editoren verfehlen diese Ruhe, weil sie **gierig** umbrechen: Sie packen so viele Wörter wie möglich in die erste Zeile, dehnen deren Abstände und gehen zur nächsten, ohne je zurückzublicken. Beginnt die zweite Zeile mit einem langen Kompositum, reißt die erste Zeile plötzlich auf und hinterlässt eine störende Lücke.

## Wie Postext Umbrüche entscheidet: Knuth–Plass

Um solche Sprünge zu verhindern, setzt Postext auf den Algorithmus von **Donald Knuth und Michael Plass**:index{term="Knuth–Plass-Algorithmus"} – dasselbe Verfahren, das den Satz von TeX berühmt gemacht hat. Statt isolierter Zeilen betrachtet die Engine den ganzen Absatz als Kette dreier Grundelemente, gezeigt in :ref{id="knuth-plass-comparison"}:

- :index{term="Boxen, Leim und Strafen"}**Boxen:** Wörter, Silben oder Formeln fester Breite, die sich nicht stauchen lassen.
- **Leim:** elastische Wortabstände mit natürlicher Breite und definiertem Spielraum, um sanft zu dehnen oder leicht zu schließen, ohne weiße Löcher oder gequetschte Zeilen zu erzeugen.
- **Strafen:** mögliche Umbruchstellen – etwa nach einem Trennstrich –, bewertet mit Strafpunkten je nach typografischer Güte.

Auf dieser Grundlage berechnet die Engine die Spannung jeder möglichen Zeile, teilt sie in vier Klassen (*eng*, *normal*, *weit*, *sehr weit*) und vergibt Zusatzstrafen für zwei aufeinanderfolgende Trennstriche oder den direkten Wechsel von sehr eng zu sehr weit. Dynamische Programmierung findet in Mikrosekunden den Weg mit den geringsten Gesamtkosten über den gesamten Absatz:

$$d = (1 + b + p)^2$$

Manchmal gewinnt eine um einen Millimeter gelockerte erste Zeile den vier Folgezeilen einen entspannten Fluss und verhindert einen Gießbach mitten in der Spalte. Diese ganzheitliche Sicht bleibt dem zeilenweisen Umbruch verschlossen; genau sie erklärt, weshalb ein Absatz aus Postext im :index{term="Blocksatz"}Blocksatz unmittelbar wie klassischer Buchdruck aus einem guten Verlag wirkt und sich über viele Seiten hinweg mühelos lesen lässt.

:::callout{type="concept" title="Blocksatz oder Flattersatz: beides optimiert"}
Obwohl man Knuth–Plass meist mit Blocksatz verbindet, wendet Postext ihn ebenso auf linksbündigen **Flattersatz** an. Statt extrem langer Zeilen im Wechsel mit kurzen Stummeln gleicht die Engine die rechte Flatterkante harmonisch aus, damit das Auge sicher geführt wird.
:::

## Silbentrennung und Sprachwörterbücher

In schmalen Spalten von 75 bis 85 Millimetern führt Blocksatz ohne Worttrennung unweigerlich zu Löchern – erst recht bei langen deutschen Zusammensetzungen. Postext bringt Liangs **Silbentrennungsmuster**:index{term="Silbentrennung"} für neun Sprachen sofort mit: Deutsch, Englisch, Spanisch, Katalanisch, Französisch, Italienisch, Portugiesisch, Niederländisch und Griechisch sowie Unterstützung für Russisch.

Jede Sprache folgt ihren eigenen Trennregeln: wie viele Zeichen mindestens vor und nach dem Trennstrich stehen (`leftmin` und `rightmin`), ob Großbuchstaben oder kurze Wörter getrennt werden dürfen und wie stark ein Trennstrich gegenüber Wortabständen zählt. Über ein eigenes Projektwörterbuch hinterlegen Sie Ausnahmen für Markennamen oder Fachbegriffe; fremdsprachige Einschübe markieren Sie mit `:lang[…]{lang="en"}`, damit sie nach den Regeln der jeweiligen Sprache getrennt werden.

## Schusterjungen, Hurenkinder, Ausgangszeilen und Hausregeln

Neben dem Wortabstand verraten kleine Mängel an Absatz- und Spaltenenden sofort einen nachlässigen Satz. :ref{id="widow-orphan-runt"} zeigt die drei Klassiker, die Postext an jedem Umbruch automatisch abfängt:

- :index{term="Schusterjunge und Hurenkind"}**Schusterjunge:** Die erste Zeile eines Absatzes bleibt allein am Spaltenfuß zurück, während der Rest auf die nächste Spalte wandert.
- **Hurenkind:** Die letzte Zeile eines Absatzes steht isoliert am Kopf einer neuen Spalte.
- :index{term="Ausgangszeile (Runt)"}**Zu kurze Ausgangszeile (*Runt*):** Ein einzelnes kurzes Wort – oder ein Rest unter zwanzig Zeichen – hängt verloren am Absatzende. Tritt dies ein, prüft die Engine den gesamten Absatz erneut, um das Wort einzubringen oder eine Begleitung aus der Vorzeile herunterzuholen, ohne den Grauwert zu stören.

Hinzu kommen bewährte *Hausregeln* der Buchtypografie: **Trennstrichleitern** (höchstens zwei oder drei Trennungen in Folge), **Wortwiederholungen** übereinander am Zeilenanfang oder -ende sowie eine **Mindestlänge der Schlusszeile**. Jede Regel lässt sich auf *zulassen*, *in Prüfung melden* oder *aktiv vermeiden* stellen.

## Schriftsysteme der Welt: Chinesisch, Japanisch und Arabisch

Professionelle Typografie endet nicht am lateinischen Alphabet. Postext behandelt **Chinesisch**, **Japanisch** und **Arabisch** als gleichberechtigte Satzsysteme und schaltet über `config.locale` die nativen Regeln jeder Tradition frei:

- :index{term="Furigana (Ruby)"}:index{term="Chinesisch und Japanisch (CJK)"}**Chinesisch und Japanisch (CJK):** Jedes Zeichen füllt ein einheitliches Geviert (*em*), Wortabstände und Trennstriche entfallen, und für Zeilenanfang wie -ende gelten strenge Interpunktionsverbote (*Kinsoku*), wie :ref{id="cjk-composition"} zeigt. Die Sprachregion (`zh-Hans-CN`, `zh-Hant-TW`, `ja-JP`) steuert automatisch die Kompression benachbarter Zeichen (wie *Kaiming*), hängende Satzzeichen (*Burasagari*), *Furigana*-Lesehilfen (`{Kanji|Lesung}`) und Betonungspunkte (*Boten*). Mit `writingMode: "vertical-rl"` dreht das gesamte Buch in vertikalen Satz von rechts nach links mit Rechtsbindung.
- :index{term="Kaschida (Arabisch)"}:index{term="Arabisch (Rechts-nach-links)"}**Arabisch und Rechts-nach-links-Schriften:** Mit `locale: "ar"` kehrt die Engine Leserichtung, Spaltenfolge, Bundsteg und Bindung um. Da arabische Buchstaben verbunden laufen, werden Wörter nie getrennt oder gesperrt; stattdessen nutzt Postext kalligrafische Dehnungen (*Kaschida*), bewahrt Vokalzeichen (*Harakat*), ersetzt Kursiv durch Halbfett und bettet lateinische Passagen exakt nach dem Unicode-Bidi-Algorithmus ein.

## Auszeichnung, Ziffern, Listen und Vektormathematik

Mikrotypografische Details runden das Bild einer Zeile ab:

- **Echte Schriftschnitte und Ziffern:** Kursiv und Fett nutzen stets echte Schnitte, niemals künstliche Schrägstellungen. Wählen Sie *Mediävalziffern* (ideal für literarischen Fließtext) oder *Tabellenziffern* (senkrecht bündig für Preislisten und Zahlenkolonnen).
- **Aufzählungen und nummerierte Listen:** Bis zu fünf Ebenen mit Punkt, arabischer, römischer oder alphabetischer Zählung, hängendem Einzug auf dem Raster und Farbe aus der Buchpalette.
- :index{term="Mathematik (MathJax)"}**Wissenschaftlicher Formelsatz:** Ausdrücke in LaTeX-Syntax – wie $e^{i\pi} + 1 = 0$ im Fließtext – rendert **MathJax als reine Vektorpfade** in Canvas, HTML, PDF und EPUB. Abgesetzte Gleichungen rasten auf der Grundlinie ein, beherrschen Matrizen, komplexe Brüche sowie Fallunterscheidungen und bewahren barrierefreien Text:

$$\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \qquad f(x) = \begin{cases} x^2 & \text{für } x \ge 0 \\ -x & \text{für } x < 0 \end{cases}$$

:::callout{type="try"}
Öffnen Sie **Design › Typografie** in der Sandbox und schalten Sie probeweise *Optimaler Zeilenumbruch* und *Waisenwörter vermeiden* ab. Beobachten Sie, wie sich Wortabstände und Absatzenden auf genau dieser Seite sofort verändern – und schalten Sie beides wieder ein, um die ruhige Textur beider Spalten im direkten Vergleich zu erleben.
:::

## Lyrik, Tabulatoren und bewusste Einzüge

Nicht jeder Text fließt als durchgehende Prosa. Für literarische, dokumentarische und tabellarische Gattungen mit gezielter Ausrichtung stellt Postext eigene typografische Satzmittel bereit, sodass niemand je auf Reihen aus Leerzeichen ausweichen muss:

- :index{term="Lyrik und Verssatz"}**Vers und Lyrik (`:::verse`):** Bewahrt exakt jeden Zeilenfall, originale Einrückungen des Manuskripts und Pausen zwischen Strophen. Mit `keepStanzas: true` bleiben kurze Strophen – etwa Haikus, Sonette oder Vierzeiler – sicher auf derselben Seite zusammen, und klassische arabische Dichtung richtet beide Halbverse automatisch an `||` aus.
- :index{term="Tabulatoren (:tab)"}**Echte Tabulatoren (`:tab`):** Speisekarten, Rollenverzeichnisse, Preislisten, Bewertungsbögen oder Formulare arbeiten mit klaren Tabstopps im Absatzstil (`tabStops`) – links, rechts, zentriert oder am Dezimalkomma ausgerichtet samt Führungspunkten oder feinen Linien. Im getaggten PDF gelten diese Führungspunkte als Artefakte, sodass Screenreader ohne Störung direkt „Kapitel 4, Seite 20“ vorlesen.
- :index{term="Zeilennummern"}**Zeilennummern am Rand (`lineNumbers`):** In kritischen Ausgaben, Klassikereditionen, Gesetzestexten oder Gedichtanthologien zählt die Engine automatisch jede fünfte Zeile sauber im Außensteg, ohne eine einzige Ziffer in den eigentlichen Text zu mischen.

## Mikrotypografie: bewährte Grundeinstellungen für den Start

Wenn Sie ein neues deutschsprachiges Buch von Grund auf entwerfen, sorgen diese fünf Einstellungen in `bodyText` bereits ab dem allerersten Entwurf für ein tragfähiges, ruhiges Satzbild:

1. **Optimalen Umbruch und deutsche Silbentrennung aktivieren:** Die Option `optimalLineBreaking` im Zusammenspiel mit deutscher `hyphenation` (`de`) beseitigt nahezu alle lockeren Zeilen, Gießbäche und unschönen Lücken bei langen zusammengesetzten Substantiven.
2. **Entweder Erstzeileneinzug oder Absatzabstand – nie beides:** In Büchern und Handbüchern bewahrt ein klassischer Erstzeileneinzug von 4 mm (`firstLineIndent`) ohne zusätzlichen Absatzabstand die ruhige Kontinuität des vertikalen Rhythmus auf dem Raster.
3. **Schutzregeln am Absatzende einschalten:** Die drei Optionen `avoidWidows`, `avoidOrphans` und `avoidRunts` greifen in der Konvergenzschleife Hand in Hand, ohne manuelle Zeilenkorrekturen zu verlangen.
4. **Auszeichnungsfarben an die Palette binden:** Belassen Sie `boldColor` und `italicColor` in ruhiger Grundtinte (`ink`) und reservieren Sie die Teilfarbe (`band`) gezielt für Überschriften, `:ref`-Verweise und Orientierungselemente, damit keine Seite unruhig wirkt.
5. **Grauwert in der Doppelseitenansicht prüfen:** Zoomen Sie den Canvas auf 50 % heraus, um die Gesamttextur fernab einzelner Wörter zu beurteilen – gleichmäßige Ränder ohne senkrechte weiße Kanäle sind das verlässlichste Qualitätsmerkmal guten Satzes.

:::callout{type="concept" title="Gute Typografie drängt sich nicht auf"}
Das schönste Lob für eine gelungene mikrotypografische Einstellung lautet, dass niemand sie bewusst bemerkt: Leser gleiten mühelos Seite um Seite voran, während die Engine still über jeden Wortabstand, Trennstrich und Absatzschluss wacht.
:::

Sobald die innere Architektur von Zeile und Absatz sicher beherrscht ist, folgt im nächsten Kapitel der logische nächste Schritt: der Aufbau des Gefäßes, das sie trägt – Seitenformat, gespiegelte Stege, Grundlinienraster und der Ausgleich gegenüberstehender Spalten.

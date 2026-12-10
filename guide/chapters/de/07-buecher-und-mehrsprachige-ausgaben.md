# Bucharchitektur und mehrsprachige Ausgaben {#languages lead="Ein Buch ist weit mehr als eine Folge loser Kapitel: Es braucht Umschlag, automatisches Inhaltsverzeichnis, farbige Teile, lebende Kolumnentitel und die Fähigkeit, in weitere Sprachen und Alphabete zu reisen, ohne Designarbeit zu verdoppeln." summary="Buchanatomie, Kapitelstile, Design-Slots, Teile und geschichtete Sprachausgaben"}

Bisher haben wir die Feinarbeit des Satzes betrachtet: Zeilen, Absätze, Spalten, Abbildungen und Fußnoten. Leser öffnen jedoch keine Einzeldokumente, sondern ein **Buch** mit Rhythmus, Hierarchie und Gedächtnis. In Postext liegt jedes Kapitel als eigene Markdown-Datei im Projektordner, und die Engine fügt alle Kapitel zu einer durchgehenden Folge zusammen, über die Folios, Kolumnentitel, Abbildungszähler und Register nahtlos hinweglaufen.

Die obere Hälfte von :ref{id="book-anatomy-editions"} zeigt die sechs tragenden Seitenrollen eines vollständigen Buches: Umschlag, Inhaltsverzeichnis, Teiltitel, Kapitelauftakte, Doppelseiten im Fließtext und Register. Jede dieser Rollen erwächst aus wiederverwendbaren Regeln der Konfiguration statt aus einzeln gezeichneten Seiten.

## Überschriftenstile, Kapitelstile und Design-Slots

:index{term="Überschriftenstile"}Nicht jeder Buchteil trägt dasselbe Gewand. Der Umschlag kennt weder Kolumnentitel noch Kapitelnummer; das Inhaltsverzeichnis läuft meist einspaltig mit Kolophon am Fuß; ein technischer Anhang braucht womöglich einen kleineren Schriftgrad oder drei Spalten; das Register kehrt unnummeriert zu zwei Spalten zurück. Jeder Abschnitt erhält seine eigene Stimme, ohne die Einheit des Buches zu sprengen.

Postext löst diese Vielfalt mit zwei klaren Mechanismen:

1. **Überschriftenstile (`headingStyles`).** Das Attribut `{style="contents"}` oder `{style="index"}` an einer `#`-Überschrift ruft ein komplettes Regelpaket auf: Zählung ja oder nein, Eintrag im Verzeichnis, gerade oder ungerade Eröffnung, Initiale (`dropCap: false`) sowie eigenen Auftakt und Kopfbereich.
2. :index{term="Kapitelstile"}**Kapitelstile (`chapterStyles`).** Ändern das Gesamtformat eines einzelnen Kapitels – etwa einspaltig für ein Vorwort oder anderes Papier für einen Bildteil – und erben alles Übrige vom Buchdesign.

Umschläge, Teiltitel, Auftakte und Kolumnentitel nutzen **Design-Slots**: deklarative Vektorlayouts aus Flächen, Linien, Bildern und Texten mit dynamischen Marken (`{title}`, `{chapterTitle}`, `{chapterNumber}`, `{partTitle}`, `{pageNumber}` oder `{attr.lead}`). Jedes Element ankert exakt an der Seite, am Anschnitt oder an einer Nachbarbox – so wächst das obere Auftaktband automatisch mit, wenn ein Titel zwei oder drei Zeilen braucht. Kein Buchtext wird je fest in die Konfiguration geschrieben; Platzhalter lesen stets aus dem Markdown. Dank dieser klaren Architektur genügt ein einziges Template für zwanzig Kapitel ganz unterschiedlicher Titellänge, ohne je ein einzelnes Auftaktband, eine Zierlinie oder einen lebenden Kolumnentitel von Hand neu anzulegen, auszurichten oder bei einer Übersetzung mühsam nachzujustieren.

## Teile, lebende Paletten und automatisches Inhaltsverzeichnis

:index{term="Teile und Paletten"}Umfangreiche Werke gliedert der Container `:::part` mit Nummer, Titel und eigener Farbe (zum Beispiel `palette="band=#8f6408"`). Dieser kurze Block am Kopf des ersten Teilkapitels leistet zweierlei zugleich:

- **Öffnet ein Teiltitelblatt auf einer rechten Seite:** Durch `always-odd` bleibt die gegenüberliegende linke Seite ruhig weiß, während rechts römische Ziffer, Titel und Kapitelübersicht des Teils eröffnen.
- **Färbt das gesamte Buch ab dieser Stelle dynamisch um:** Alle Elemente am Paletten-Token `band` – Auftaktbänder, Initialen, Zwischenüberschriften, Folios, Listenpunkte und Bildetiketten – übernehmen automatisch die neue Teilfarbe (Blau in Teil I, Gold in II, Petrol in III, Zinnoberrot in IV, Indigo in V), ohne einen einzigen Stil zu duplizieren.

:index{term="wiederverwendbare Designs"}:::callout{type="concept" title="Ein Design für eine ganze Buchreihe"}
Sie können das gesamte visuelle Regelwerk eines Buches – Palette, Schriften, Überschriftenstile, Kästen und Kolumnentitel – als eigenständiges **Design** speichern, per Klick auf jedes Manuskript anwenden oder per `--design` in der CLI eine komplette Verlagsreihe vereinheitlichen.
:::

:index{term="Inhaltsverzeichnis (:::toc)"}Das **Inhaltsverzeichnis** entsteht genau dort, wo `:::toc` steht. Es zeigt jeden Teil in seiner Farbe, jedes Kapitel mit Nummer, Titel in Fraunces, Kurzfassung aus `{summary="…"}`, Führungspunkten und exaktem Folio. Zugleich verhindert `toc.groups.keepTogether: true`, dass eine Teilüberschrift allein am Seitenfuß ohne ihre Kapitel zurückbleibt.

## Ein Buch, viele Sprachen und Schriftsysteme

:index{term="mehrsprachige Ausgaben"}Traditionell ist das Übersetzen gesetzter Bücher eine Qual: Pro Sprache entsteht eine eigene Satzdatei, und jede spätere Rand- oder Tabellenkorrektur muss zwölfmal von Hand wiederholt werden.

:index{term="geschichtete Konfiguration"}Postext beendet diesen Aufwand mit einer **einzigen mehrsprachigen `.postext`-Datei** und geschichteter Konfiguration, wie die untere Hälfte von :ref{id="book-anatomy-editions"} und :ref{id="edition-layers"} zeigen:

- **`config` (gemeinsame Basisschicht):** hält Seitenformat, Palette, Kastenstile, Vorlagen und gemeinsame Satzregeln. Ändern Sie einen Steg oder eine Teilfarbe, greift dies sofort in allen Sprachen.
- **Schlanke Sprachschicht (`localized.<id>.config`):** trägt nur die echten Abweichungen der jeweiligen Sprache – Sprachcode (`locale`), Trennwörterbuch, Schriftfamilien bei anderem Alphabet (Griechisch, Kyrillisch, Arabisch, CJK), Schreibrichtung sowie übersetzte Bildlegenden und SVG-Texte.
- **`chapters.<Sprache>`:** Jede Ausgabe besitzt ihren eigenen Ordner übersetzter Markdown-Kapitel. Wortfreie Bilder, Comic-Anker und sichere Bereiche werden genau einmal gespeichert.

## Übersetzen mit Blick auf die echte Seite

Beim Übersetzen aus dem Englischen ins Deutsche oder Spanische wächst Text oft um 15 bis 30 Prozent. Weil Postext Spalten und Gleitobjekte sofort neu berechnet, sehen Übersetzer unmittelbar, ob ein Titel auf drei Zeilen springt, eine Abbildung wandert oder eine Vorlagenkarte überläuft.

In der Sandbox bietet das Bedienfeld **Design** einen Umschalter zwischen *Alle Sprachen* (gemeinsame Basis) und einer einzelnen Sprachausgabe, und über das Buchmenü legen Sie direkt im Browser neue Sprachfassungen an.

:::callout{type="try"}
Klicken Sie unter **Design › Farben** auf *Teilfarbe* oder öffnen Sie das Menü **Designs** und testen Sie kurz *Roman* oder *Magazin* auf diesem Buch. Die gesamte Buchgestaltung wechselt in einer Sekunde ohne eine einzige Textänderung; nach dem Verwerfen kehrt der Leitfaden in sein Original zurück.
:::

## Ein Buch sauber in Ordnern und Kapiteln organisieren

Auf der Festplatte hält ein Postext-Projekt eine klare Struktur, die ideal mit Git zusammenarbeitet:

- **Geordnete Kapitel nach Sprache:** Jedes Kapitel liegt als eigene Markdown-Datei im Sprachordner (`chapters/de/`), in Reihenfolge aufgelistet in `preset.json`. Nur die erste Datei trägt YAML-Metadaten (`title`, `subtitle`, `author`) für Titel und Druckumschlag.
- :index{term="Bücher verbinden (postext join)"}**Teilprojekte vereinen (`postext join`):** Arbeiten mehrere Autoren oder Übersetzer parallel an getrennten Kapiteln, liefert jeder ein Teilpaket mit `{startAt=N}` am Auftakt; `postext join` fügt alle Kapitel geordnet ein, löst Namenskonflikte bei Ressourcen auf und wahrt das gemeinsame Design.
- :index{term="römische Zählung (:::numbering)"}**Flexible Zählung (`:::numbering`):** Setzen Sie den Vorspann römisch (`i, ii, iii`) und beginnen Sie Kapitel 1 wieder bei arabisch `1`, ohne die physische PDF-Seitenfolge zu stören.

## Lebende Kolumnentitel, Folios und Auftaktfüße gestalten

:index{term="Kolumnentitel und Folios"}Kopf- und Fußzeilen sind keine manuell wiederholten Texte, sondern **Design-Slots**:index{term="Design-Slots"}, gefiltert nach Parität (`parity: "even"` / `"odd"`) und Seitenrolle (`pages: "body"`, `"opener"` oder `"blank"`):

- **Auf Textseiten:** Die gerade Seite (Verso) zeigt links den Buchtitel, die ungerade (Recto) rechts das aktuelle Kapitel (`{chapterTitle}`) über einer feinen Linie; das Folio steht zentriert am Fuß in der Teilfarbe.
- **Auf Kapitelauftakten:** Der obere Kolumnentitel weicht dem farbigen Auftaktband, während das Folio unten zentriert an derselben Position bleibt (`pages: "opener"`).
- **Auf weißen Vakatseiten:** Sowohl Kolumnentitel als auch Folio entfallen (`pages: "blank"`), sodass jede linke Leerseite vor Teiltiteln und Kapiteln vollkommen ruhig bleibt.

## Schriften nach Alphabet und offene Ersatzschriften

:index{term="Ersatzschriften (Fallback)"}Jede Schriftfamilie deckt einen bestimmten Glyphenvorrat ab. Während die lateinischen Ausgaben aus Fraunces, Lora, Bricolage Grotesque und Geist laufen, wechseln die griechische und russische Ausgabe in ihrer `localized`-Schicht automatisch auf Schriften mit vollständiger Abdeckung, und Arabisch, Chinesisch sowie Japanisch nutzen eigens gestaltete Schriften. Bei kommerziellen Lizenzschriften markieren Sie `redistributable: false` und hinterlegen eine offene Ersatzschrift (`fallback`) gleicher Laufweite, um `.postext`-Pakete rechtssicher und ohne Umbruchverschiebung an Externe weiterzugeben.

## So fügen Sie einem bestehenden Buch eine neue Sprache hinzu

Steht die Erstausgabe und soll eine Übersetzung folgen, genügen vier klare Schritte im bestehenden Projekt:

1. **Neue Sprache im selben Paket anlegen:** Wählen Sie in der Sandbox *Bücher › Sprache hinzufügen …* (oder erstellen Sie `chapters/<Sprache>/` auf der Platte). Klonen Sie niemals das Projekt und duplizieren Sie `config` nicht, damit künftige Layout-Korrekturen automatisch überall greifen.
2. **Kapitel und Legenden übersetzen:** Übersetzen Sie die Markdown-Dateien und behalten Sie alle IDs (`{#engine}`, `:ref{id="…"}`, `slot="…"`) unverändert bei; in `localized.<Sprache>.resources` stehen nur die übersetzten Legenden, Tabellen und Alternativtexte.
3. **Nur echte Schriftunterschiede anpassen:** Wechseln Alphabet oder Leserichtung (etwa Arabisch, Chinesisch oder Japanisch), ergänzen Sie gezielt Schriften, Schreibrichtung und Interpunktionsregeln in `localized.<Sprache>.config`.
4. **Alle Ausgaben gesammelt prüfen:** Starten Sie `postext check` mit `--locale` für jede Sprachfassung und stellen Sie sicher, dass nirgends fehlende Glyphen, Überläufe oder unerwünschte Umbrüche auftreten, bevor Sie PDF oder EPUB ausgeben.

:::callout{type="concept" title="Eine Designänderung erreicht zwölf Sprachen sofort"}
Dank geschichteter Konfiguration überträgt jede Randkorrektur oder neue Überschriftengröße in `config` sich automatisch auf alle Sprachausgaben des Buches, ohne die Eigenheiten fremder Schriften oder Leserichtungen zu beschädigen.
:::

## Wie eine Sprachschicht deklariert wird

So knapp genügt die geschichtete Vererbung in `preset.json`, damit Deutsch, Englisch und Arabisch mit eigener Silbentrennung, Schriftwahl und Leserichtung im selben `.postext`-Paket zusammenleben:

```json {title="schichten.json"}
"localized": {
  "en": { "config": { "locale": "en-us" } },
  "ar": { "config": { "locale": "ar" } }
}
```

Alle übrigen Einstellungen – Seitenformat, gespiegelte Stege, Farbpalette, Kastenstile, Kolumnentitel und Seitenvorlagen – erbt jede Sprachausgabe automatisch von der gemeinsamen Basis in `config`. So bleibt der Wartungsaufwand selbst bei einem Dutzend Übersetzungen minimal.

## Alternative Designs risikolos testen

Unter **Design › Designs** in der Sandbox testen Sie gespeicherte Stile (*Roman*, *Handbuch*, *Magazin*) per Live-Vorschau – oder wenden sie über das Terminal mit `--design` gezielt auf einen Build an, ohne Ihr Projekt zu überschreiben. Gefällt das Ergebnis nicht, verwerfen Sie die Probe mit einem Klick, ohne ein einziges Wort im Text oder in Ihren Übersetzungen zu verändern.

Dasselbe Prinzip sauberer Trennung von Inhalt und Form trägt uns nun in Teil III weit über den klassischen Fließtext hinaus: zu zusammengesetzten Vorlagenseiten mit festen Rahmen, automatisch beschrifteten Comics, gestochenen Musikpartituren und interaktiven Übungsbüchern.

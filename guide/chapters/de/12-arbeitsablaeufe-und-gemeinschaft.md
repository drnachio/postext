# Professionelle Abläufe, Automation und Gemeinschaft {#tools lead="Die Sandbox ist erst der Anfang. Rund um die Engine greifen ein offenes Dateiformat, eine blitzschnelle Kommandozeile, Brücken in beide Richtungen zu Word und InDesign, KI-Agenten und eine offene Gemeinschaft unter MIT-Lizenz ineinander." summary=".postext-Paket, CLI, Word und InDesign, WebMCP, Skill postext-port und Roadmap"}

:index{term="WebMCP"}Wenn ein Verlag oder eine technische Redaktion Postext produktiv einführt, muss es sich in den realen Arbeitsalltag einfügen: Versionierung in Git, Autoren mit Word-Entwürfen, Gestalter mit InDesign-Feinschliff, CI-Server mit automatischem PDF-Build bei jedem *Commit* und KI-Assistenten, die ganze Buchbestände sauber migrieren, ohne Satzregeln zu verletzen.

## Ein ganzes Buch in einer Datei: `.postext`

Im Mittelpunkt des Ökosystems steht das Paket **`.postext`**:index{term="Dateiformat (.postext)"}, dessen inneren Aufbau und Verbindungen :ref{id="bundle-ecosystem"} zeigt. Technisch ist es ein offenes, transparentes ZIP-Archiv aus vier übersichtlichen Bestandteilen:

- **`preset.json`:** das Manifest mit Metadaten, gemeinsamer Konfiguration, Sprachschichten, Tabellen sowie der geordneten Liste aller Kapitel, Ressourcen und eingebetteten Schriften des Projekts.
- **`chapters/<Sprache>/*.md`:** die Kapitel in klarem Markdown – ideal für `git diff` und paralleles Lektorat.
- **`resources/`:** SVG-Diagramme, Fotos, Videovorschauen sowie Vektor-PDF-Master für den Druck.
- **`fonts/` und `cover.md`:** alle eingebetteten Schriften (`.woff2`, `.ttf`, `.otf`) sowie Rückseiten- und Rückentext für Druckumschlag, Buchrücken und die 3D-Ansicht in Folio.

Dieselbe `.postext`-Datei öffnet direkt in der Web-Sandbox, baut auf der Kommandozeile, lädt im Code über `openBundle()` und lässt sich ohne fehlende Verknüpfungen oder verlorene Schriften teilen.

## Die Kommandozeile (`postext`) und der Watch-Modus

:index{term="Kommandozeile (postext)"}Für automatisierte Pipelines oder die Arbeit im eigenen Editor (VS Code, Neovim, Cursor oder Antigravity) liefert Postext ein **eigenständiges plattformübergreifendes Programm** (`postext`, auch über `npx postext-cli`). Es benötigt keinen installierten Browser, führt die volle Engine aus und schreibt Bilder, PDF/X, EPUB 3, HTML, DOCX oder IDML in Sekunden.

:index{term="Watch-Modus (--watch)"}:ref{id="cli-commands"} listet die wichtigsten Befehle auf. Besonders hilfreich im Alltag ist **`--watch`**: Engine und Schriften bleiben im Speicher; bei jedem Speichern eines Kapitels oder einer neuen `preset.json` baut das ganze Buch in unter einer Sekunde neu und aktualisiert die gewünschten Seiten-JPEGs samt allen Meldungen aus `check`, ohne Fensterwechsel oder Positionsverlust.

:::callout{type="syntax" title="Schneller Ablauf im Terminal"}
```bash
# 1. Gesamtes Buch auf Hinweise prüfen
postext check buch/ --locale de

# 2. Live setzen (Seiten 6 bis 9)
postext build buch/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Druck-PDF/X und fließendes EPUB 3
postext pdf buch/ --pdfx -o druck.pdf
postext epub buch/ --reflow -o buch.epub
```
:::

## Zusammenspiel mit Word (`.docx`) und InDesign (`.idml`)

Kein Verlag stellt seinen Betrieb über Nacht um. Deshalb spricht Postext in beide Richtungen mit den meistgenutzten Formaten der Branche:

- :index{term="Word (.docx)"}**Microsoft Word (`.docx`):** Importiert Manuskripte unter Erhalt von Überschriften, Auszeichnungen, Fußnoten, Listen, Bildern und Tabellen. Umgekehrt erzeugt `postext docx` ein sauberes Word-Dokument mit echten Formatvorlagen, damit Lektoren im Änderungsmodus arbeiten und Korrekturen sauber zurückfließen.
- :index{term="InDesign (.idml)"}**Adobe InDesign (`.idml`):** `postext idml` exportiert das komplette Buch mit Musterseiten, Rastern, Absatz- und Zeichenformaten, verketteten Rahmen, Bildern und Schriften – wahlweise mit exakt bewahrten Postext-Zeilenumbrüchen (`--lines keep`) oder frei fließend für den InDesign-Setzer (`--lines reflow`). In Gegenrichtung analysiert `postext import-idml` ein InDesign-Paket und erstellt ein getreues Inventar aller Formate, Textflüsse, Sonderfarben und Ressourcen für eine saubere Migration ohne manuelle Rahmenreste.

Diese Brücke erspart Entweder-oder-Entscheidungen: Ihr Team schreibt und lektoriert in Markdown oder Word, setzt automatisch mit Postext und öffnet `.idml` nur dort im Satzstudio, wo ein Auftraggeber Handarbeit wünscht.

## KI-Agenten: WebMCP und der Skill `postext-port`

:index{term="Skill postext-port"}Postext ist von Grund auf für die Zusammenarbeit mit KI-Agenten auf zwei einander ergänzenden Wegen gebaut:

1. **WebMCP in der Sandbox:** In kompatiblen Browsern stellt die Sandbox strukturierte Werkzeuge bereit, mit denen ein Assistent Kapitel inspiziert, Prüfhinweise behebt, Designwerte abstimmt oder zusammengesetzte Seiten live kontrolliert – stets mit Rückgängig-Verlauf und Bestätigung vor kritischen Eingriffen.
2. **Skill `postext-port`:** Eine offene Sammlung aus Leitlinien, Messskripten und Prüfern (`lint_project.py`, `composed_check.py` und `port_audit.py`), die Agenten anleitet, ein PDF, eine Word-Datei oder ein InDesign-Paket sauber nach Postext zu überführen, jede gerenderte Seite gegen das Original zu prüfen und sicherzustellen, dass kein Text in der Konfiguration landet. :ref{id="skill-tutorial"} zeigt diesen Ablauf an einem realen Buch.

## Roadmap, Grundwerte und offene Lizenz

Postext wächst in vier Phasen, zusammengefasst in :ref{id="development-phases"}. Satzkern, erweitertes Markdown, Mehrsprachigkeit in fünf Schriftsystemen, Vorlagenseiten, Comics, Partituren, Übungen, PDF/X-Druckvorstufe und Folio 3D laufen bereits produktiv. Die nächsten Schritte – synchronisierte Marginalnoten, Textfluss beiderseits zentraler Abbildungen und kollaborative Bearbeitung – entstehen offen auf **github.com/drnachio/postext**.

Drei Grundwerte tragen das Projekt: **Treue zum typografischen Handwerk** statt schneller Abkürzungen, **Lesbarkeit von Format und Code**, damit jedes Buch noch in zwanzig Jahren öffnet, und **Offenheit unter MIT-Lizenz** für private, verlegerische und kommerzielle Nutzung. Beiträge sind jederzeit willkommen – ob knifflige Satzfälle als *Issue*, neue Designs oder Verbesserungen an diesem Leitfaden.

## Fünf erste Schritte zu Ihrem eigenen Buch

Wenn Sie in weniger als zehn Minuten vom Lesen ins Tun wechseln möchten, folgen Sie diesem bewährten Pfad:

1. **Öffnen Sie die Sandbox auf postext.dev** und starten Sie ein neues Projekt oder experimentieren Sie angstfrei an diesem Leitfaden (das Original lässt sich jederzeit wiederherstellen).
2. **Wählen Sie ein Grunddesign** (*Roman*, *Handbuch* oder *Magazin*) und legen Sie drei Konstanten fest: Seitenformat, Spaltenzahl und eine Palette aus zwei bis drei Farben.
3. **Schreiben oder importieren Sie ein erstes Kapitel** in Markdown (oder ziehen Sie eine `.docx`-Datei hinein) mit klaren Titeln, einem `:ref`-Verweis und einem `:::callout`-Kasten.
4. **Prüfen Sie das Ergebnis in Canvas und Folio 3D:** Kontrollieren Sie jede Doppelseite im Überblick, lösen Sie alle Meldungen im Bedienfeld **Prüfung** und checken Sie Kontrast und Auflösung.
5. **Exportieren und sichern Sie Ihr `.postext`:** Laden Sie Druck-PDF, EPUB 3 und das offene `.postext`-Paket für Git oder Ihr Team herunter.

## Wo die Gemeinschaft den größten Unterschied macht

Postext lebt von sehr unterschiedlichen Perspektiven – und für wertvolle Beiträge ist kein Programmcode nötig:

- **Typografen und Buchgestalter:** Teilen Sie nationale Satzregeln, reale Buchtests, Reihen-Presets und Ideen zur Verfeinerung von Seiten- und Tabellenausgleich.
- **Lektoren und Lehrende:** Dokumentieren Sie Anforderungen aus Schulbuch, Comic, Notensatz und SCORM-Kursen oder prüfen Sie Übersetzungen von Oberfläche und Handbuch.
- **Entwickler:** Lösen Sie als `good first issue` markierte Aufgaben, erweitern Sie Word-/InDesign-Brücken, ergänzen Sie visuelle Regressionstests oder bauen Sie Integrationen für Webplattformen.

Jeder reale Satzfall zählt, denn Typografie steckt im Detail: ein besonderes Satzzeichen, eine weitere Sprache oder ein anspruchsvolles Reihenlayout bringen Verbesserungen für Tausende Bücher. Selbst ein kleines Minimalbeispiel für einen Grenzfall in einem *Issue* stärkt die visuelle Testreihe nachhaltig und hilft, knifflige Umbrüche oder Sonderzeichen dauerhaft für künftige Versionen abzusichern – ganz gleich, ob Sie eine einspaltige Taschenbuchreihe oder ein vielsprachiges Fachhandbuch betreuen.

:::callout{type="concept" title="Ein Format für Jahrzehnte"}
Ein Postext-Buch besteht aus menschenlesbarem Klartext, offenem JSON und Standardbildern in einem unverschlüsselten ZIP ohne proprietäre Bindung. Was immer mit Software in zwanzig Jahren geschieht – Ihre Bücher bleiben lesbar, versionierbar in Git und jederzeit neu setzbar.
:::

## Offizielle Quellen zum Weiterlesen

- **Doku und Kochbuch:** Unter **postext.dev/de/docs** finden Sie die vollständige Referenz zu Konfiguration, Vorlagenseiten, CJK/Arabisch, Integration und Dutzenden kopierfertigen Rezepten für eigene Projekte.
- **Code und Downloads:** Auf **github.com/drnachio/postext** stehen der MIT-Quellcode, eigenständige CLI-Binaries für macOS, Linux und Windows, alle Versionshinweise sowie offene Diskussionsforen bereit.
- **Beispiel-Presets:** Im Bedienfeld **Bücher** der Sandbox öffnen Sie klassische Romane, Fachbücher, Magazine, Comics sowie arabische, chinesische und japanische Bände, um deren reale Konfiguration zu studieren und Techniken direkt zu übernehmen.
- **Migrationsleitfäden:** Sowohl `postext import-idml` als auch der Skill `postext-port` liefern kommentierte Schritt-für-Schritt-Beispiele zur verlustfreien Übertragung bestehender Buchreihen ohne Verlust der verlegerischen Handschrift.

Damit halten Sie sämtliche Werkzeuge in der Hand, um Ihr erstes Buch mit typografischer Sorgfalt zu schreiben, zu gestalten, zu prüfen und zu veröffentlichen. Öffnen Sie die Sandbox, importieren Sie einen bestehenden Entwurf oder beginnen Sie ein leeres Kapitel – Ihre erste ausgewogene Doppelseite entsteht in Augenblicken.

Wenn Sie darüber hinaus lebende Buchseiten, Korrekturmarken oder direkte Seitenbearbeitung in Ihre eigene Web-App, Redaktionsplattform oder Server-Pipeline einbauen möchten, begleitet Sie Teil V Schritt für Schritt durch die Integrations-API, `postext-viewer`, UTF-16-Geometrie sowie Leistung, Speicherbudget und Sicherheit im Produktivbetrieb.

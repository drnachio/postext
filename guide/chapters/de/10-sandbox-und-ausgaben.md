:::part{number="IV" title="Vom Bildschirm in den Druck" palette="band=#c0452f"}
10. Die Sandbox und digitale Ausgaben
11. Druckvorstufe, Veredelungen und Folio 3D
12. Professionelle Abläufe, Automation und Gemeinschaft
:::

# Die Sandbox und digitale Ausgaben {#output lead="Die Sandbox vereint Manuskript, Gestaltung und sechs Live-Ansichten in einem Fenster. Aus demselben Geometriebaum entstehen alle digitalen Ausgaben von Postext: interaktiver Canvas, barrierefreies HTML, getaggtes PDF mit Formularen und EPUB 3." summary="Aufbau der Sandbox, sechs Ansichten, Canvas, HTML, PDF/UA und EPUB 3"}

Obwohl Postext als programmierbare Engine in jede Anwendung oder Server-Pipeline passt, ist die **Sandbox**:index{term="Sandbox"} auf **postext.dev** der direkteste Weg, sie kennenzulernen und Bücher zu gestalten. Weder Installation noch Konto sind nötig: Die gesamte Engine läuft lokal im Browser, Projekte bleiben auf Ihrem Gerät gespeichert und jede Eingabe spiegelt sich sofort auf der gesetzten Seite.

In diesem vierten Teil wechseln wir vom reinen Satz zur Auslieferung. Zuerst erkunden wir die Sandbox und die vier digitalen Ausgaben aus demselben virtuellen Dokumentbaum – Canvas, barrierefreies HTML, PDF/UA mit Formularen sowie festes und fließendes EPUB 3 –, bevor es in die professionelle Druckvorstufe geht.

## Ein visueller Rundgang durch die Sandbox

Wie :ref{id="sandbox-ui"} zeigt, gliedert sich die Oberfläche in drei synchronisierte Arbeitsbereiche:

- **Aktivitätsleiste (links):** bündelt sieben spezialisierte Bedienfelder – **Bücher** (Projektverwaltung, Beispielbücher sowie Import von `.postext`, `.docx` und `.idml`), **Kapitel** (Gliederung und Reihenfolge), **Text** (Markdown-Editor mit Werkzeugleiste, Gesamtsuche und kapitelweisem Rückgängig), **Design** (über fünfhundert gruppierte, filterbare Parameter), **Ressourcen** (Bilder, Tabellen, sichere Bereiche und Schriften), **Prüfung** (laufendes Audit mit Direktsprung) und **Export** (Download aller Formate und teilbare Links).
- **Synchronisierter Editor (Mitte links):** hebt Postext-Syntax hervor, zeigt das aktive Kapitel und merkt sich die Cursorposition pro Datei. Ein Klick auf eine Zeile in der Vorschau setzt den Cursor sofort genau an diesen Satz.
- **Vorschau mit sechs Reitern (rechts):** schaltet per Klick zwischen **Canvas**, **PDF**, **Folio 3D**, **HTML**, **EPUB 3** und **SCORM** um, ohne das aktuelle Kapitel zu verlassen.

Zusätzlich bietet die Vorschau zwei komplementäre Arbeitsmodi: **Inhalt** (Wörter, Zahlen und Verweise bearbeiten) sowie **Design** (direkt auf Überschriften, Kolumnentitel, Kästen oder Vorlagenrahmen klicken, um Parameter zu öffnen oder Maße in Millimetern anzupassen). Dank ausklappbarer Bedienfelder funktioniert die Durchsicht auch auf Tablets und Smartphones.

:::callout{type="concept" title="Einbettbar in Ihre eigene Webanwendung" placement="top"}
:index{term="postext-sandbox (React)"}Die Sandbox ist keine geschlossene Website, sondern das React-Paket `postext-sandbox`. Verlagsplattformen, Bildungsportale und Redaktionssysteme binden den vollständigen Editor mit eigenen Stilen, Sprachen und Vorlagen direkt ein – ohne externe Server.
:::

## Vier digitale Ausgaben aus einem einzigen Baum (VDT)

Das größte Ärgernis im Multikanal-Publishing besteht darin, Druckfassung, Webausgabe und E-Book synchron zu halten. In Postext entfällt dieses Problem vollständig, da sämtliche Renderer denselben Virtuellen Dokumentbaum (VDT) lesen, wie :ref{id="output-targets"} zeigt.

### Canvas: unmittelbare Live-Bearbeitung

:index{term="Canvas (Renderer)"}Der **Canvas**-Renderer zeichnet jede Seite direkt aus den echten Koordinaten des VDT auf das Browser-Canvas. Er unterstützt Zoom bis 400 %, Doppelseitenansicht, Einblendung des Grundlinienrasters, Schnittmarken und Sonderfarben-Vorschau. Derselbe Renderer speist die hochauflösenden Texturen in Folio 3D und rendert JPEG- oder PNG-Seiten aus Skripten.

### HTML: reibungsloses Lesen im Web

:index{term="HTML (Renderer)"}Der **HTML**-Renderer überführt den VDT in sauberes semantisches Markup – beim Einbetten im *Shadow DOM* gekapselt – mit zwei Lesemodi: **seitentreue Ansicht** (bewahrt Spalten und Satzbild) und **anpassbarer Fließmodus** (ideal für Smartphones, mit Wahl von Schriftgröße und hellem oder dunklem Thema). Videos laufen direkt auf der Seite, Links öffnen ohne Druck-QR-Code, und Übungen werten Antworten sofort aus.

### Barrierefreies PDF (PDF/UA) und interaktive Formulare

Das Paket `postext-pdf` erzeugt das **PDF** unmittelbar aus den Metriken des VDT – niemals über die Browser-Funktion „Als PDF drucken“. Das garantiert volle Kontrolle über eingebettete Schriften (mit automatischem Subsetting für WOFF2/TrueType/OpenType), native SVG-Vektoren, interne Verzeichnislinks, Lesezeichen und Submillimeter-Präzision.

Zudem entsteht jedes Postext-PDF **serienmäßig barrierefrei (PDF/UA-1)**:index{term="PDF!barrierefrei (PDF/UA)"} mit vollständigem Strukturbaum (`H1`–`H6`, `P`, `L`, `Table`, `Figure`), echter Lesereihenfolge, Dokumentsprache, Alternativtexten für Bilder und Formeln sowie als Artefakte markierten Kolumnentiteln und Führungspunkten, damit Screenreader ohne Störung vorlesen.

Bei Datenblättern, Prüfungen oder Fragebögen werden `:chip`-Marken mit dem Attribut `field` zu **nativen ausfüllbaren PDF-Formularfeldern** (Text, Zahlen, Kontrollkästchen, Auswahllisten und berechneten Feldern für Summen oder Durchschnitte) in exakt derselben Buchtypografie.

### EPUB 3: festes Layout und fließendes E-Book

Das Paket `postext-epub` exportiert valide, geprüfte **EPUB-3**-Dateien:index{term="EPUB 3"} in zwei sich ergänzenden Varianten, gegenübergestellt in :ref{id="epub-renditions"}:

- :index{term="EPUB 3!festes Layout"}**Festes Layout (*Fixed Layout*):** bewahrt jede Seite, Spalte, Grafik, Doppelseite und Comic-Beschriftung exakt wie im Druck. Ideal für illustrierte Handbücher, Lehrbücher mit Vorlagenseiten, Zeitschriften, Bilderbücher und Comics (samt Guided View).
- :index{term="EPUB 3!fließendes E-Book"}**Fließendes E-Book (*Reflowable*):** überträgt die semantische Struktur so, dass Leser auf E-Ink-Geräten Schriftgröße, Schriftart, Ränder und Nachtmodus frei wählen – bei vollem Erhalt von Pop-up-Fußnoten, Tabellen, Mathematik, aktivem Inhaltsverzeichnis und Übungen.

:::callout{type="try"}
Klicken Sie in der oberen Sandbox-Leiste auf **EPUB 3** und vergleichen Sie diesen Leitfaden im Modus *Festes Layout* und *Fließend*. Öffnen Sie danach **Export** und sehen Sie, dass jede Ausgabe – samt der offenen `.postext`-Datei – mit einem Klick bereitsteht.
:::

## Interaktive Formulare und berechnete Felder im PDF

:index{term="PDF-Formulare"}In technischen Handbüchern, Laborheften, Prüfungen oder Formularen soll das PDF oft direkt am Rechner ausfüllbar sein. In Postext entfällt nachträgliches Zeichnen in Acrobat: Jede `:chip`-Marke mit `field` wird automatisch ein natives AcroForm-Feld.

```markdown {title="formular.md"}
Name: :chip[ ]{field="name"}
Menge: :chip[0]{field="menge"}
Preis: :chip[12]{field="preis"}
Summe: :chip[0]{calc="menge*preis"}
```

Unterstützt werden Freitext, Zahlen, Häkchen, Auswahllisten sowie Rechenformeln (`sum`, `avg`, `min`, `max` oder Ausdrücke), die sich in Acrobat, Firefox und modernen PDF-Viewern live neu berechnen – gesetzt in derselben Schriftfamilie und Farbpalette wie das übrige Buch.

## Echte Barrierefreiheit ohne Nacharbeit

:index{term="Barrierefreiheit (BFSG / EAA)"}Den European Accessibility Act (EAA, in Deutschland BFSG) und **PDF/UA-1** zu erfüllen kostet in klassischen Programmen oft Stunden manueller Nachbearbeitung. In Postext entsteht Barrierefreiheit direkt aus dem semantischen Dokumentmodell:

- Jede Überschriftenebene erzeugt ihr Struktur-Tag `H1`–`H6` samt PDF-Lesezeichen.
- Listen, Tabellen mit Kopfzellen, Fußnoten, Zitate und Abbildungen tragen korrekte Struktur-Tags und Alternativtexte (`altText`).
- Formeln und Musikpartituren erhalten lesbare Beschreibungen, während wiederkehrende Kolumnentitel, Folios und Führungspunkte als Artefakte markiert bleiben.

## Sandbox oder Viewer in Ihre Anwendung einbetten

Wenn Sie eine Webplattform bauen – ein Redaktionssystem, ein Dokuportal oder eine Lernumgebung –, binden Sie wahlweise den schlanken Viewer (`postext-viewer`) oder die komplette Sandbox (`postext-sandbox`) als einzelne React-Komponente ein:

```tsx {title="Editor.tsx"}
import { PostextSandbox }
  from 'postext-sandbox';

export function BuchEditor() {
  return (
    <PostextSandbox
      locale="de"
      initialMarkdown={kapitel}
    />
  );
}
```

Die Komponente läuft vollständig im Browser Ihrer Nutzer, übernimmt die gewählte Sprache, akzeptiert eigene Unternehmens-Presets sowie Schriftensammlungen und ruft Ihre Speicher-Callbacks bei jeder Änderung auf, sodass sich bestehende Redaktionsabläufe ohne Systembruch anbinden lassen.

## Entwürfe teilen und Seitenbilder per Skript erzeugen

Ergänzend zur eingebetteten Sandbox erleichtern zwei leichtgewichtige Werkzeuge den Web-Alltag von Redaktionen, Verlagen und Entwicklerteams:

- **Direktlinks auf Entwürfe:** Die Sandbox öffnet ein Preset samt konkreter Sprachfassung gezielt per URL-Parameter (`#preset=mein-buch&lang=de`), sodass Redakteure prüfbare Korrekturfahnen mit einem einzigen Link im Team oder an externe Lektoren weitergeben können, ganz ohne Dateien per E-Mail zu verschicken.
- **Seitenbilder vom Server:** Jede Umgebung mit Node, Bun oder Deno rendert Buchtitel, Katalog-Miniaturen, Social-Media-Vorschauen oder Muster-Doppelseiten in JPEG oder PNG in exakt der gewünschten Auflösung per `postext images` oder `renderPage()` auf einem Server-Canvas – ideal für automatische Shop-Vorschauen.

:::callout{type="concept" title="Identische Geometrie in Browser, Server und Druckerei"}
Web-Viewer, Server-Skript und Druck-Exporter lesen exakt denselben VDT: Ein auf Ihrem Server gerendertes Titelbild deckt sich pixelgenau mit Seite 1 des finalen PDFs.
:::

## Prüfung vor dem Vertrieb in E-Book-Shops

Alle Dateien aus `postext epub` enthalten ein gültiges OPF-3.0-Manifest, XHTML-Navigation, vollständige Barrierefreiheits-Metadaten sowie sauber eingebettete Schriften und bestehen damit **EPUBCheck** direkt im ersten Durchlauf für E-Book-Shops, Verlagsauslieferungen und Bibliotheken. Öffnen Sie das fertige EPUB vor der endgültigen Freigabe dennoch auf mindestens zwei Geräten (etwa einem Tablet für das feste Layout und einem E-Ink-Lesegerät für die fließende Ausgabe), prüfen Sie die Darstellung von Tabellen, Formeln, Querverweisen und Fußnoten im hellen wie im dunklen Lesemodus und vergewissern Sie sich im Bedienfeld **Prüfung**, dass sämtliche Abbildungen klare Alternativtexte und geprüften Kontrast tragen.

Achten Sie bei umfangreichen illustrierten Werken zudem auf die Gesamtdateigröße: Verkleinern Sie hochauflösende Fotos im E-Book-Export gezielt auf Bildschirmauflösung, während das Druck-PDF weiterhin die vollen 300 dpi nutzt.

Nachdem alle digitalen Ausgaben synchron aus derselben Quelle stehen, geht das nächste Kapitel den entscheidenden Schritt aufs Papier: professionelle Druckvorstufe in PDF/X, metallische Sonderfarben, Stanzungen, automatischer Buchrücken und fotorealistische Simulation in Folio 3D.

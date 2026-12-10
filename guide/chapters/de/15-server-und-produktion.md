# Server, Pipelines und Betrieb {#servidor-produccion lead="Dieselbe Engine, die Seiten im Browser setzt, läuft unverändert in Node, Bun, Deno und CI/CD-Pipelines. Vor dem Start mit echten Nutzern lohnt sich ein genauer Blick auf Serverbetrieb sowie fünf zentrale Felder der Produktionsreife." summary="Serverbetrieb in Node mit Skia, markierte Bilder, CI/CD, Leistung, Speicher, CSP und Diagnose"}

:index{term="Integration!Server und CSP"}Eine professionelle Integration endet selten im Browserfenster. Früher oder später soll Ihre Plattform markierte Korrektur-Miniaturen per E-Mail verschicken, nachts druckfertige PDFs eines ganzen Verlagsprogramms erzeugen, Deployments bei Kontrastfehlern anhalten oder dicke Bücher auf Geräten mit knappem Arbeitsspeicher an Tausende Leser ausliefern.

Dieses Schlusskapitel rundet den technischen Bogen ab: Zuerst laufen wir Postext auf dem Server und in der CI/CD-Pipeline mit bitgenau denselben Zeilenumbrüchen wie im Browser-Viewer; danach folgt die Praxis-Checkliste für Geschwindigkeit, Speicherbudget, Content Security Policy (CSP), Barrierefreiheit und schnelle Fehlerdiagnose im laufenden Betrieb.

## Postext außerhalb des Browsers: Node und CLI

Wie :ref{id="dev-server-prod"} zeigt, stehen für die Server-Automatisierung zwei sich ergänzende Wege bereit – beide mit exakt denselben Zeilenumbrüchen und Folios wie im Browser:

- **Bibliotheken für Node, Bun und Deno.** Kernpakete wie `postext`, `postext/annotate`, `postext-pdf`, `postext-epub`, `postext/word` und `postext-idml` laufen direkt auf dem Server, sobald ein passendes `OffscreenCanvas` bereitsteht. Ideal, wenn Skripte Kommentare aus Ihrer Datenbank laden, um markierte Prüfbilder oder maßgeschneiderte Exporte zu erzeugen.
- **Die Kommandozeile (`postext`) und ihre SDKs.** Das eigenständige Programm bündelt Engine, alle Exporter, Skia und Standardschriften. Es liefert strukturiertes `--json` und besitzt offizielle Wrapper für Python (`pip install postext`) sowie Rust (`cargo add postext`).

### Node mit `@napi-rs/canvas` sauber einrichten

Für serverseitige Glyphenmessung registrieren Sie vor dem ersten `buildDocument()` `@napi-rs/canvas` (auf Skia-Basis, demselben Grafikmotor wie in der CLI). Vier Details sichern identische Messwerte zum Browser:

1. **Systemschriften isolieren.** Starten Sie den Prozess mit `DISABLE_SYSTEM_FONTS_LOAD=1`, bevor das Modul importiert wird. So misst Skia nur Schriften, die per `GlobalFonts.register()` angemeldet wurden – ohne Abweichungen zwischen Servern.
2. **WOFF2 nach SFNT entpacken.** Skia liest TrueType und OpenType; liegen Schriften eines `.postext` als `.woff2` vor, entpacken Sie sie zuvor mit `decompressWoff2()` aus `postext-pdf`.
3. **OpenType-Ziffern einfrieren.** Da Skia Features nicht dynamisch umschaltet, erzeugen Sie die Variante mit `freezeFontFeatures()` und registrieren sie unter ihrem virtuellen Namen.
4. **Bilder anmelden und auf eigenem Canvas zeichnen.** Dekodieren Sie Bilder via `loadImage()`, registrieren Sie sie mit `registerResourceImage()` und zeichnen Sie per `renderPageToCanvas()`.

:::callout{type="syntax" title="Reproduzierbarer Start in Node mit Skia"}
```js
import {
  createCanvas, Path2D,
  DOMMatrix, ImageData,
} from '@napi-rs/canvas';

globalThis.OffscreenCanvas = class {
  constructor(w, h) {
    return createCanvas(
      Math.max(1, Math.ceil(w)),
      Math.max(1, Math.ceil(h)),
    );
  }
};
globalThis.Path2D ??= Path2D;
globalThis.DOMMatrix ??= DOMMatrix;
globalThis.ImageData ??= ImageData;
```
:::

### Markierte Seitenbilder, Berichte und CI/CD-Prüfschranken

Ist das Buch in Node geladen, wiederholt die Ausgabe markierter Fahnen denselben Fluss wie im Browser: Anker per `resolveAnchor()` auflösen, Formen via `layoutAnnotations()` berechnen, Seite mit `renderPageToCanvas()` zeichnen und Marken per `paintAnnotations()` vor dem PNG-Export aufbringen. Liegen saubere Seitenbilder bereits im Cache, legen Sie `annotationsSvg()` im HTML-Bericht darüber – oder bündeln markierte PNGs mit `pdf-lib` zu einem Korrektur-PDF.

In der CI prüft `postext check` mit `--strict --json` als Qualitätsgrenze: Der Befehl nennt Seite und Bereich jedes Hinweises und bricht bei Kontrastfehlern, Überläufen oder verdeckten Rahmen ab. Zum Zusammenführen paralleler Kapitel baut `postext join` (bzw. `joinBundleFiles()`) ein geschlossenes Paket.

## Leistungsbudget und flüssige Architektur

Messreihen des Repositorys in Chrome auf Apple M4 liefern belastbare Zielwerte, zusammengefasst in :ref{id="dev-perf-budgets"}. Ein 27-seitiges Kapitel zeichnet eine geänderte Seite in **1,1 ms** neu und verarbeitet `setDocument()` in **0,7 ms**, während der vollständige Worker-Lauf mit der Kapitelgröße skaliert (20 ms bei 5 Seiten; 83–110 ms bei 39 Seiten).

Daraus folgen fünf praxisnahe Regeln für den Produktivbetrieb:

- **Nur das aktive Kapitel setzen.** Übergeben Sie `continuation` und `outline`, um Folios und Verweise ohne Vollbau oder überflüssige Indexläufe stabil zu halten.
- **Umbruch in den Web Worker auslagern.** Nutzen Sie `createLayoutWorker()` mit stabilem `tapesKey` je Kapitel und geben Sie dieselbe `config`-Referenz weiter, damit ihre Auflösung zwischengespeichert bleibt.
- **Keine Daueranimationen beim Tippen.** Eine laufende `requestAnimationFrame`-Schleife oder endlose CSS-Animation verzögert in Chrome Worker-Antworten bis zum nächsten Frame und vervierfacht die Enter-Latenz.
- **Eigenes DOM in `layout`, nicht in `change` aktualisieren.** DOM-Arbeit in `change` kostet 5 bis 10 ms pro Taste; in `layout` fällt sie ohne Zusatzkosten in denselben Zeichen-Frame.
- **WebAssembly in der CSP erlauben.** Ohne `'wasm-unsafe-eval'` fällt Knuth–Plass auf TypeScript zurück – optisch identisch, aber rund 15 % langsamer.

## Speicher auf jedem Gerät sicher im Griff

Der Viewer hält ausschließlich sichtbare Seiten plus `2 * overscan` Nachbarseiten gezeichnet. Jede aktive Seite belegt zwei Canvas in physischer Auflösung (`devicePixelRatio`) mit vier Bytes pro Pixel: Eine Seite von 800 × 1130 px auf einem 2×-Display benötigt rund 29 MB, sechs Seiten (`overscan: 2`) etwa 170 MB – mit dem Quadrat des Zooms wachsend. Ein 600-Seiten-Band verbraucht also nicht mehr RAM als sechs Seiten. Für schwächere Geräte helfen vier Gewohnheiten:

1. **`overscan` und `maxZoom` drosseln:** `overscan` auf `1` oder `0` (auch live über `setOptions()`) und ein begrenztes `maxZoom` (Standard `8`) verhindern Speicherspitzen beim Zoomen.
2. **Bilder freigeben:** Leeren Sie beim Buchwechsel den 256-MB-Cache mit `clearResourceImages()` oder `unregisterResourceImage()` und geben Sie jede URL aus `bundleImageUrl()` wieder frei.
3. **Instanzen sauber abbauen:** Rufen Sie beim Verlassen stets `viewer.destroy()` und `worker.dispose()` auf.
4. **Knappe Server schonen:** Für sehr umfangreiche Bände in Node nutzen Sie die CLI oder verarbeiten Kapitel einzeln.

## Sicherheit, fremdes Markdown und CSP

Laden Dritte Markdown-Kapitel hoch, schützt Postext bereits ab Werk vierfach: Eingebettetes HTML (`<script>`, `<img onerror>`) erscheint harmlos als Klartext; entfernte Markdown-Bild-URLs werden ignoriert, da nur per `fileId` registrierte Ressourcen zeichnen; Links akzeptieren nur relative Pfade und sichere Schemata (`http:`, `https:`, `mailto:`, `tel:`, `ftp:`), niemals `javascript:`; und `openBundle()` blockiert Pfadausbrüche (*Path Traversal*) aus ZIP-Archiven.

Ihrerseits begrenzen Sie die CPU-Last bei Fremdeingaben: prüfen Sie erlaubte Schlüssel in `config`, limitieren Sie die Kapitelgröße, setzen Sie stets im Worker und übergeben Sie ein `AbortSignal` (`signal`), um überlange Läufe abzubrechen.

Für strenge **Content Security Policies (CSP)** injiziert der Viewer nur ein einziges `<style>` und setzt zugängliche Texte über `textContent`. Verbietet Ihre Richtlinie Inline-Stile, übergeben Sie ein `nonce` oder schalten die Injektion mit `injectStyles: false` ab und binden das statische `postext-viewer/styles.css` ein. :ref{id="dev-csp-rules"} fasst alle Direktiven zusammen.

## Barrierefreiheit, Versionierung und Schnelldiagnose

Der Viewer unterstützt Screenreader und Tastatur ab Werk: Jedes Folio und jede Markierung steht als fokussierbarer Button in der Tab-Reihenfolge, Pfeiltasten folgen RTL- und Vertikalsatz, und alle Texte lassen sich über `labels` übersetzen. Ihre App ergänzt dies durch ausreichenden Kontrast eigener Markenfarben sowie klare Hinweise für mehrdeutige oder verwaiste Notizen.

Bei der **Versionierung** schreiten `postext` und `postext-viewer` gemeinsam nach SemVer voran, während `migrateConfig()` ältere Einstellungen anhand von `CONFIG_VERSION` anpasst. Muss ein veröffentlichter Katalog seine historische Paginierung exakt bewahren, pinnen Sie beide Versionen und sichern Sie reale Kapitel mit End-to-End-Tests in Chrome (`e2e/keys.mjs`) in der CI gegen stille Leistungs- oder Umbruch-Regressionen ab.

:::callout{type="concept" title="Schnelldiagnose häufiger Fehler"}
- **Leerer Viewer mit Höhe null:** Dem Container fehlt eine explizite Höhe (oder `min-height: 0` in Flex/Grid).
- **Bilder als graue Flächen:** `registerResourceImage()` fehlte vor dem Zeichnen, oder es liegen zwei `postext`-Kopien im Bundle.
- **Abweichende Umbrüche nach Reload oder in Node:** Schriften waren vor dem Messen nicht bereit (`prepareFonts` / `worker.prepareFonts`), oder `DISABLE_SYSTEM_FONTS_LOAD=1` fehlt.
- **Verrutschte Anker nach dem Speichern:** Das Backend hat Zeilenumbrüche geändert oder Unicode normalisiert.
:::

## Das interaktive Kochbuch für Entwickler

Unter **postext.dev/de/cookbook** finden Sie eine Sammlung kurzer, direkt in CodePen lauffähiger Rezepte, um jeden Baustein isoliert zu testen, bevor er in Ihr Produkt wandert: kompletter Buch-Viewer, eigenes Canvas ohne Viewer, Auswahl in UTF-16-Bereiche, Korrekturmarken auf lateinischen, RTL- und vertikalen Seiten, SVG-Ebenen über statischen Bildern, Ankerauflösung nach Überarbeitungen, Textmarker mit Notizheft sowie Live-Bearbeitung mit einem oder zwei parallelen Cursorn.

Jedes Rezept zeigt vollständigen JavaScript- oder TypeScript-Code ohne versteckte Abhängigkeiten; die genaue Referenz aller Optionen, Methoden und Events steht unter **postext.dev/de/docs/integration**.

### Ihr Fahrplan für den Produktivstart

Prüfen Sie vor dem Freischalten für echte Nutzer vier kurze Meilensteine: eine einzige geteilte `postext`-Instanz zwischen App und Viewer, vorgeladene Schriften im Browser wie im Worker (und in Node mit `DISABLE_SYSTEM_FONTS_LOAD=1`), eine getestete CSP mit `nonce` oder statischem CSS sowie eine reale Speichermessung auf dem schwächsten Zielgerät Ihrer Leser.

Mit diesem fünften Teil schließt sich der gesamte Kreis durch Postext – vom typografischen Handwerk und Vorlagenseiten bis zur Integration in Web-Apps, Server und Publikations-Pipelines. Das komplette Ökosystem – Quellcode, Dokumentation, CodePen-Kochbuch und dieser Leitfaden – lebt offen unter MIT-Lizenz auf **postext.dev** und **github.com/drnachio/postext**.

:::paragraphs{style="signature"}
Projekt Postext · postext.dev · MIT-Lizenz
:::

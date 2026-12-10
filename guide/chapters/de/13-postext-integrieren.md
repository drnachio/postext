:::part{number="V" title="Integration und Entwicklung" palette="band=#4a3b7c"}
13. Postext in Ihre Anwendung integrieren
14. Geometrie, Anker, Marken und Seitenbearbeitung
15. Server, Pipelines und Betrieb
:::

# Postext in Ihre Anwendung integrieren {#integracion lead="Postext ist mehr als eine Web-Sandbox oder ein Terminal-Werkzeug: Es ist ein modularer TypeScript-Kern, mit dem Sie echte Buchseiten in Redaktionssysteme, Lese-Apps, Bildungsplattformen und Publikations-Pipelines einbetten." summary="Markdown- und UTF-16-Modell, Pakete und Einstiegspunkte, Laden von Büchern, Web Worker und postext-viewer"}

:index{term="Integration!Architektur und Viewer"}Bisher haben wir Postext als Autoren, Gestalter oder Druckvorstufen-Spezialisten genutzt. Viele Teams bauen jedoch eigene Produkte rund um die Engine: ein Redaktionssystem, in dem Autoren und Lektoren Fahnen live prüfen; eine digitale Bibliothek, in der Leser Stellen markieren und Notizen über Neuauflagen hinweg behalten; oder eine Lernplattform, die interaktive Lehrbücher aus ihrer Datenbank generiert.

Dieser fünfte Teil richtet sich an Entwickler solcher Systeme. Die nächsten drei Kapitel zeigen, wie die offiziellen Pakete sauber ineinandergreifen, wie Sie Bücher und Schriften laden, ohne die Oberfläche zu blockieren, wie Klicks exakt auf Textpositionen abgebildet werden und wie der Betrieb in Produktion von Anfang an zuverlässig, speicherschonend und sicher skaliert – ohne Überraschungen bei wachsender Nutzung.

## Zwei Produktfamilien und eine klare Grenze

So vielfältig Anwendungen auf Basis von Postext sind, fast alle folgen einem von zwei Mustern:

- **Redaktions- und Korrektursysteme.** Ein CMS oder Lektoratsportal, in dem Teams Bücher verfassen, kommentieren und freigeben. Beteiligte prüfen echte Seiten, wählen Sätze für Randnotizen oder Änderungsvorschläge und finden jede Bemerkung auch nach Kapitelüberarbeitungen wieder.
- **Lese- und Studienanwendungen.** Ein E-Reader, Bildungsportal oder Facharchiv für fertige Ausgaben. Leser schalten zwischen Einzel- und Doppelseiten um, markieren Passagen farbig, pflegen ein seitliches Notizheft und setzen genau dort fort, wo sie aufgehört haben.

Beide Welten nutzen exakt dieselben Pakete, denn die API zieht eine bewusst scharfe Trennlinie, dargestellt in :ref{id="dev-integration-arch"}. **Postext übernimmt Satz, Geometrie und Darstellung; Ihre Anwendung behält die volle Hoheit über Geschäftslogik und Daten.**

In keinem offiziellen Paket stecken Benutzerkonten, Rollenrechte, Freigabestatus oder Kommentar-Threads. Ihr System verwaltet seine Daten in der eigenen Datenbank und übersetzt sie in vier Grundbausteine, die die Engine versteht: einen **Markdown-Bereich**, einen **Anker** mit Kontext, eine visuelle **Markierung** und eine **Textänderung**.

:::callout{type="concept" title="Zwei goldene Regeln des Integrationsmodells"}
**1. Markdown ist Ihre einzige Datenquelle.** Jedes Kapitel liegt samt Konfiguration, Schriften und Ressourcen in Ihrem Speicher. Jede Antwort der Engine verweist stets auf genau diesen Quelltext.

**2. Bereiche sind UTF-16-Indizes pro Kapitel.** Ein Bereich hat die Form `{ start, end }` mit exklusivem `end`, ab null gezählt samt *Frontmatter*. `markdown.slice(start, end)` liefert stets den exakten Text. Speichern Sie immer die Kapitel-ID mit jedem Bereich.
:::

## Pakete, Einstiegspunkte und Installation

Der Kern (`postext`) und der Viewer (`postext-viewer`) erscheinen synchronisiert auf npm und JSR (`@postext/postext` und `@postext/viewer`). Da der Viewer `postext` als Peer-Dependency deklariert, installieren Sie beide gemeinsam, damit Ihre Anwendung garantiert **eine einzige Modulinstanz** im Speicher teilt.

Dieses Detail ist entscheidend: `postext` führt ein Register decodierter Bilder, Schriften und Caches pro Modulinstanz. Dupliziert ein Paketmanager die Engine unter zwei Pfaden, sieht der Viewer die von Ihrem Code registrierten Bilder nicht und zeigt graue Platzhalter. Mit npm oder Bun nutzen Sie die npm-Pakete; Deno und pnpm lösen über JSR auf eine einzige Instanz auf, und bei *esm.sh* hängen Sie `?deps=postext@<version>` an den Viewer-Import.

Jedes Paket bietet schlanke Einstiegspunkte für genau den benötigten Funktionsumfang, zusammengefasst in :ref{id="dev-entrypoints"}, damit Ihre Anwendung niemals ungenutzte Module mitliefert, das JavaScript-Bundle kompakt bleibt und Ladezeiten kurz bleiben.

:::callout{type="syntax" title="Minimaler Start mit Schriften und Viewer"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## Bücher, Schriften und Bilder laden

:index{term="VDT (Virtueller Dokumentbaum)"}Sämtliche Abfragen zu Geometrie, Marken und Rendering stützen sich auf das `VDTDocument` aus `buildDocument()`. Der Aufruf läuft synchron und fehlertolerant: Bei defekten Verweisen oder fehlenden Schriften greift ein sicherer Ersatz, während jeder Hinweis mit Typ, Seite und Markdown-Position in `doc.contentWarnings` landet.

Für `.postext`-Pakete steuert `postext/bundle` den Ablauf: `openBundle()` entpackt das ZIP, aktualisiert ältere Dateien mit `migrateConfig()` und liefert Kapitel, Konfiguration, Ressourcen, Dateien sowie Sprache. Danach bereiten `loadBundleFonts()` und `registerBundleImages()` Schriften und Bilder vor, `buildBundle()` setzt alle Kapitel in Folge und `createBundle()` packt Ihre Daten wieder sauber als `.postext`-Archiv.

### Schriften vor dem Messen laden und Bilder registrieren

Beim Satz misst Postext jedes Wort mit den gerade geladenen Schnitten; fehlt eine Schrift noch, nutzt die Engine vorab eine Systemschrift und erzeugt abweichende Umbrüche. Rufen Sie `prepareFonts()` mit eigener `resolve`-Funktion auf – die nur benötigte Familien, Gewichte und `unicode-range`-Blöcke abruft – oder nutzen Sie `buildDocumentWithFonts()`, um Schriften vorzuladen und bei fehlenden Schnitten neu zu setzen; `onFontsChanged()` meldet Nachzügler.

Für Bilder genügen beim Umbruch allein ihre deklarierten Abmessungen; vor dem Zeichnen melden Sie jede Bilddatei per `registerResourceImage()` oder `registerSvgImage()` an. Trifft ein Bild erst nach dem ersten Zeichnen aus dem Netz ein, aktualisiert `viewer.repaint()` gezielt die betroffenen Seiten, ohne das gesamte Kapitel noch einmal neu zu setzen.

### Kapitel verketten und im Web Worker setzen

:index{term="Web Worker"}In langen Büchern sollten Sie nicht nach jeder Änderung alle Kapitel neu bauen: Setzen Sie allein das aktive Kapitel und übergeben Sie `continuation` (vorherige Seitenzahl, Parität, Abbildungs- und Fußnotenzähler) sowie das aktuelle `outline` (alle Überschriften und Verzeichnisse). So bleiben Folios, Register und Querverweise stets exakt ohne die Kosten des gesamten Werkes.

Damit lange Kapitel die Benutzeroberfläche auch beim raschen Tippen, Blättern oder Zoomen niemals ausbremsen, übernimmt `postext/worker` mit `createLayoutWorker()` den gesamten Umbruch sauber abseits des Hauptthreads und verknüpft zwei zentrale Optimierungen für große Werke:

- **Kapitel-Cache (`cacheKey`):** hält die acht zuletzt gesetzten Kapitel für sofortiges Zurückwechseln bereit.
- **Absatzbänder (`tapesKey`):** sichert Absatzmessungen und liefert für unveränderte Seiten dieselben Objektreferenzen zurück, was Neuzeichnungen massiv beschleunigt.

Beachten Sie, dass ein Web Worker keine Schriften des Hauptdokuments sieht: Übertragen Sie benötigte Schnitte über `prepareFonts()` oder `registerFonts()` direkt im Worker. Bilder werden erst beim Zeichnen gebraucht und gehören nicht in den Worker.

:::callout{type="note" title="Markdown niemals unterwegs normalisieren"}
Alle Indizes zählen UTF-16-Codeeinheiten auf der exakten Zeichenkette, die an die Engine geht – inklusive `\r`-Zeilenumbrüchen und Zeichen außerhalb der BMP (zwei Indizes). Verändert Ihr Backend Zeilenenden oder normalisiert Unicode beim Speichern, verrutschen alle Anker: Normalisieren Sie genau einmal beim Import.
:::

## Der Seiten-Viewer (`postext-viewer`)

Das Paket `postext-viewer` erzeugt eine scrollbare, barrierefreie Ansicht in jedem HTML-Container mit fester Höhe (etwa `height: 80vh` oder `flex: 1; min-height: 0` in Flex/Grid). Damit ein 600-Seiten-Band nicht mehr Speicher braucht als ein Kurzkapitel, hält der Viewer nur sichtbare Seiten plus `overscan` darüber und darunter (Standard: zwei) gezeichnet und gibt alle anderen Canvas-Flächen wieder frei.

Typische Optionen wechseln Sie mit `setOptions()` live im Betrieb: `zoom` (`'fit-width'`, `'fit-page'` oder Faktor), `trim: true` (blendet Anschnitt und Schnittmarken bei stabiler Geometrie aus), `spread` (`'facing'` für Doppelseiten nach Bindung) und `labels` (barrierefreie Texte in Ihrer Sprache).

Beim Eintreffen eines neuen Layouts vergleicht `setDocument()` Seite für Seite: Unveränderte Blätter flimmern nicht und behalten ihre Ebenen; geänderte Seiten zeichnen auf einem Hilfscanvas vor und tauschen nahtlos ohne Sprung der Scrollposition.

### Ereignisse, eigene Ebenen und Frameworks

Mit `viewer.on()` erhalten Sie jede Interaktion übersetzt in Markdown-Bereiche. Es gibt zwei Auswahl-Events: `selectionchange` feuert stetig beim Ziehen (gut für Buttons), `select` beim Loslassen oder Doppelklick (für Menüs oder Kommentare). Über `controlledSelection` oder `preventDefault()` bei `selectionrequest` filtern Sie gezielt. Weitere zentrale Events sind `click`, `hover`, `annotationclick`, `pagechange`, `zoomchange` sowie `documentchange`.

Mit `addLayer()` legen Sie eigene Canvas-Zeichnungen (`paint`) oder DOM-Knoten (`mount`, `update`) auf jede Seite, die automatisch im Takt des Zeichenfensters entstehen und abbauen. Für React stellt `postext-viewer/react` `<PostextViewer>` bereit, der Props und Events ohne Neuaufbau abgleicht; in Vue, Svelte oder Angular montieren Sie auf dem DOM-Knoten und rufen beim Abbau `destroy()` auf.

## Lese- und Studienanwendungen

Wer einen E-Reader oder eine Lernplattform entwickelt, kombiniert dieselben Bausteine in drei klaren Mustern:

1. **Einrasten auf ganze Wörter.** Erweitern Sie den Bereich bei `select` mit `wordRangeAt()` – auch für Chinesisch und Japanisch – und ignorieren Sie Events mit `source === 'api'`, um Rückkopplungen beim Aktualisieren der Auswahl sicher auszuschließen.
2. **Leiste und Notizheft.** Verbinden Sie `rangeRects()` und `pageToClient()` für eine farbige Auswahlleiste direkt über dem markierten Text und richten Sie sie bei `scroll` und `zoomchange` neu aus; `revealAnnotation()` zentriert jede Notiz, und `pageLabel` liefert das echte Folio.
3. **Stabiler Lesestand.** Bei festen Ausgaben reicht `scrollPosition` (`pageIndex`, `fraction`); für spätere Auflagen verbinden Sie `caretNear()` mit einem Anker, den `revealOffset()` exakt wiederfindet.

Das nächste Kapitel zeigt Geometrie, Anker, sieben Korrekturmarken und den Seiteneditor.

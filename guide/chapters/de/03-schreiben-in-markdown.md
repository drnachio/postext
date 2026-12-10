# Schreiben in editorialem Markdown {#markdown lead="Dieses gesamte Buch steht in schlichtem Klartext mit einer Handvoll klarer Erweiterungen. Er lässt sich in jedem Editor bearbeiten, lebt reibungslos in Git und sagt stets, was ein Textteil bedeutet – niemals, auf welchem Millimeter er landet." summary="Grundsyntax, editoriale Erweiterungen, Verweise, Kästen, Code und gute Gewohnheiten"}

Bevor wir tiefer in die typografischen Feinheiten der Engine eintauchen, lohnt es sich, ihre Sprache sicher zu beherrschen: das **erweiterte Markdown von Postext**:index{term="Markdown, erweitertes"}. Wer schon einmal eine `README`-Datei oder Notizen in Markdown verfasst hat, kennt mehr als die Hälfte. Alle Erweiterungen folgen derselben Leitlinie: Sie decken ab, was echte Bücher brauchen – nummerierte Abbildungen, Fußnoten, Kästen, Register, Formeln oder Aufgaben –, und bleiben auch ohne Vorschau glasklar lesbar.

:ref{id="markdown-to-page"} zeigt diese unmittelbare Übersetzung auf einen Blick: Jede knappe Auszeichnung in der `.md`-Datei ruft eine Regel der Konfiguration auf und verwandelt sich automatisch in das gesetzte Seitenelement.

## Die Basis: klares, sauberes Markdown

Für den gewöhnlichen Fließtext eines Buches genügt das vertraute Grundrepertoire:

- **Überschriften in sechs Ebenen** (`#` bis `######`): Ebene `#` bleibt dem Kapiteltitel vorbehalten, `##` und `###` gliedern Abschnitte. Die reale Hierarchie speist automatisch Inhaltsverzeichnis und lebende Kolumnentitel.
- **Auszeichnungen im Satz:** fett mit doppelten Sternchen (`**Text**`), kursiv mit Unterstrich (`_Text_`) oder Sternchen (`*Text*`), kombiniert mit drei Sternchen (`***Text***`), Inline-Code in Backticks, hochgestellt mit `^Text^`, tiefgestellt mit `~Text~` sowie gestrichen mit `~~Text~~`. Soll ein Zeichen wörtlich stehen (etwa `\$25`), setzen Sie einen Backslash (`\*`) davor.
- **Listen und Zitate:** Aufzählungen (`-`) oder nummerierte Listen (`1.`) bis zu fünf Ebenen tief (zwei Leerzeichen pro Ebene) sowie Blockzitate mit `>`. Wichtig: Listen bewahren ihre Startzahl, und jeder Punkt steht auf einer eigenen Zeile.
- **Leerzeilen zwischen Blöcken:** Trennen Sie Absätze, Listen, umzäunte Container, Zitate und Direktiven stets durch eine Leerzeile, damit der Parser jedes Blockende zweifelsfrei erkennt.

:::callout{type="concept" title="Was Postext-Markdown NICHT ist"}
Anders als CommonMark oder GitHub Flavored Markdown verwendet Postext **weder Pipe-Tabellen (`|`) noch eingebettetes HTML, weder Inline-Bilder `![](...)` noch Trennlinien `---`**. Tabellen und Abbildungen sind wiederverwendbare *Ressourcen* mit Legende, Zählung und Platzierungsregeln – per `:ref` zitiert oder per `::resource` eingefügt, sodass mehrere Sprachausgaben sie ohne Duplikate teilen.
:::

## Editoriale Erweiterungen: der komplette Werkzeugkasten

Ein Buch drückt weit mehr aus als Absätze und Listen. :ref{id="document-format"} versammelt alle Erweiterungen in einer kompakten Übersicht aus vier leicht merkbaren Gruppen:

1. :index{term="Querverweise"}**Attribute an Überschriften (`{…}`).** Am Ende einer Überschrift stehen bei Bedarf ein Anker für Querverweise (`{#engine}`), ein eigener Auftaktstil (`{style="cover"}`), ein kurzer Vorspann (`{lead="…"}`), eine Kurzfassung für das Verzeichnis (`{summary="…"}`) oder `{toc="false"}` zum Ausblenden aus dem Inhalt.
2. :index{term="Seitenumbruch (:::pagebreak)"}:index{term="Vertikalabstand (:::space)"}:index{term="Blockdirektiven"}**Blockdirektiven (`:::name`).** Eine alleinstehende Zeile löst eine strukturelle Aktion aus: `:::toc` baut das Inhaltsverzeichnis, `:::index` das Register, `:::pagebreak` erzwingt einen Seitenumbruch mit wählbarer gerader oder ungerader Parität, `:::columnbreak` wechselt sofort die Spalte und `:::space{lines=2}` öffnet präzisen Abstand in Rasterzeilen – stapeln Sie niemals Leerzeilen für Weißraum.
3. :index{term="Container-Blöcke"}**Umzäunte Container (`:::block` … `:::`).** Umschließen beliebig viele Absätze mit einer klaren editorialen Rolle: `:::callout` für Kästen, `:::part` für Teiltitel und Farbwechsel, `:::paragraphs` für abweichende Absatzstile, `:::columns` für mehrspaltige Ausgleiche, `:::verse` für gebundene Zeilen, `:::exercise` für Übungen und `::::page` für zusammengesetzte Vorlagenseiten.
4. :index{term="Kapitälchen (:smallcaps)"}**Inline-Marken (`:marke[…]`).** Gestalten einzelne Wörter im Zeilenfluss: `:chip[Esc]` setzt eine Tastenkappe, `:chip[aktiv]{style="state"}` zeigt einen Zustand, `:mark[Kernaussage]` hebt Text farbig hervor, `:swatch` platziert ein Farbfeld :swatch{color="#2b4acb"} im Satz, `:smallcaps[21. Jahrhundert]` setzt echte Kapitälchen und `:tab` richtet Tabulatoren aus. Alle Marken erben Schrift und Kontrast aus der zentralen Konfiguration, sodass eine einzige Palettenänderung Dutzende Stellen im gesamten Buch sauber und konsistent aktualisiert, ganz ohne manuelle Nachpflege in einzelnen Kapiteln.

## Abbildungen, Tabellen, Kapitel und Literatur zitieren

Eine der tragenden Ideen von Postext lautet: **Platzieren Sie niemals ein Bild von Hand mitten in einem Satz.** Grafiken, SVG-Diagramme, Tabellen und Videos werden als *Ressourcen* mit eindeutiger ID deklariert; im Markdown genügt der Verweis `:ref{id="…"}`.

Beim ersten Auftreten von `:ref{id="markdown-to-page"}` im Kapitel erledigt die Engine zwei Dinge zugleich: Sie druckt das nummerierte Etikett (*Abb. 3.1*) in der Teilfarbe und plant das Gleitobjekt für den ersten freien Platz nach diesem Satz ein. Erwähnen Sie es zwei Absätze später erneut, erscheint nur der Verweis ohne Bildduplikat. Soll eine Ressource exakt an einer Stelle stehen (etwa eine Zierleiste oder unnummerierte Kleintabelle), verwenden Sie `::resource{id="…"}` in einer eigenen Zeile.

:index{term="Literaturverzeichnis (CSL)"}Dieselbe Marke `:ref` setzt auch **Querverweise** auf Kapitel oder Abschnitte mit ID (`{#engine}`): `:ref{id="engine"}` liefert Nummer und Titel, mit `style="page"` die stets aktuelle Seitenzahl (*siehe Seite 10*). Für wissenschaftliche Arbeiten unterstützt Postext zudem Pandoc-Zitate (`[@knuth1984]`), per CSL formatiert und über `:::bibliography` zusammengestellt.

## Fußnoten, Drucklinks, Mathematik und Code

- **Fußnoten:** Schreiben Sie `[^id]` direkt an das erläuterte Wort und definieren Sie den Text weiter unten im Kapitel als `[^id]: Notiztext.` Die Engine zählt automatisch in Lesereihenfolge, verankert jede Fußnote am Fuß derselben Spalte und hält Verweis und Text stets auf derselben Seite zusammen.
- :index{term="QR-Code-Links im Druck"}**Links für Bildschirm und Papier:** Schreiben Sie ganz normale Links `[Text](https://…)`. In HTML und EPUB sind sie direkt klickbar; auf Papier und im PDF verwandelt `links.print` sie automatisch in Fußnoten mit gekürzter URL und scanbarem QR-Code, ohne Ihren Fließtext mit langen Adressen zu überfrachten.
- **Mathematik in LaTeX-Syntax:** Formeln im Satz stehen zwischen einfachen Dollarzeichen (`$a^2 + b^2 = c^2$`), abgesetzte Gleichungen zwischen doppelten (`$$…$$`) – in jeder Ausgabe als scharfe Vektoren gezeichnet.
- :index{term="Codeblöcke mit Hervorhebung"}**Codeblöcke:** Drei Backticks samt Sprache sowie optionalem Titel, Zeilennummern und hervorgehobenen Zeilen. Im Inneren wird nichts als Markdown gedeutet, sodass kein Maskieren nötig ist; die integrierte Syntaxhervorhebung deckt über dreißig Sprachen mit geprüftem WCAG-Kontrast ab:

```js {title="buch.js" lineNumbers highlight="4"}
import { openBundle, buildBundle }
  from 'postext';

const doc = await openBundle('g.postext');
const vdt = await buildBundle(doc, {
  locale: 'de',
});
console.log(vdt.pages.length);
```

Syntaxfarben, Hintergrund und Zeilennummern legen Sie einmal zentral in `codeStyle` fest, sodass alle Listings im gesamten Buch einheitlich und kontrastreich erscheinen.

## Fünf Gewohnheiten für das Schreiben mit der Engine

Wer von klassischen Textverarbeitungen kommt, profitiert von fünf einfachen Grundregeln:

1. **Keine manuellen Zeilenumbrüche oder Mehrfach-Leerzeichen**, um einen Zeilenfall „hinzubiegen“ – überlassen Sie das dem Absatzumbruch und echten Tabulatoren.
2. **Überschriftenebenen lückenlos staffeln** (`#`, dann `##`, dann `###`): Springen Sie nicht von `#` direkt auf `####`, nur weil eine kleinere Schrift gefälliger wirkt.
3. **`:::space` statt leerer Absatzzeilen**, wenn Sie eine bewusste Zäsur zwischen Szenen oder vor einer Signatur setzen möchten.
4. **Alternativtexte (`altText`) zu jedem Bild pflegen:** Das macht Ihr PDF/UA und EPUB ohne Mehraufwand barrierefrei.
5. **Dem Bedienfeld Prüfung vertrauen:** Ein offener Kasten, eine fehlende `:ref`-ID oder eine verwaiste Fußnote fällt sofort samt Zeilennummer auf.

:::callout{type="try" placement="top"}
Fügen Sie im Bedienfeld **Text** am Ende dieses Abschnitts einen Block `:::callout{type="concept"}` mit einem eigenen Satz ein, abgeschlossen durch `:::` auf einer neuen Zeile. Die getönte Karte mit Überschrift in der Teilfarbe erscheint augenblicklich.
:::

## Vollständiges Beispiel: ein Kapitel von Kopf bis Fuß

Das folgende kurze Kapitel zeigt das Zusammenspiel der häufigsten Blöcke. Achten Sie auf die Leerzeilen rund um jeden Block – und darauf, dass kein einziges Maß von Hand notiert ist:

```markdown {title="01-licht.md"}
# Licht und Farbe {
  lead="Wie das Auge das Spektrum liest."
}

Das Experiment in :ref{id="prisma"} zeigte,
dass weißes Licht viele Farben vereint[^1].

:::callout{type="concept"}
Die Wellenlänge heißt $\lambda$.
:::

[^1]: Newton veröffentlichte dies 1704.
```

## Häufige Stolpersteine am Anfang – und ihre Lösung

Beim Umstieg aus gewöhnlichen Markdown-Editoren treten fünf typische Kleinigkeiten auf, die sich leicht vermeiden lassen:

- **Liste oder Block ohne Leerzeile an den Absatz kleben:** Der Parser zieht ihn dann in den vorherigen Absatz hinein. Lassen Sie vor und nach Listen, Kästen und `$$`-Formeln immer eine Leerzeile.
- **Absatz mit Jahreszahl und Punkt beginnen** (etwa `1978. Knuth schuf…`): Markdown deutet dies als nummerierte Liste. Formulieren Sie um oder stellen Sie das unsichtbare Zeichen `U+2060` voran.
- **Bindestrich statt Gedankenstrich am Zeilenanfang:** Ein kurzes `- Hallo` eröffnet eine Aufzählung; nutzen Sie für wörtliche Rede deutsche Anführungszeichen `„…“` oder den echten Halbgeviertstrich `–`.
- **Tabellen mit senkrechten Strichen (`|`) tippen:** In Postext sind Tabellen strukturierte Ressourcen in JSON oder über das Bedienfeld **Ressourcen** – mit Zellverbund, globalen Stilen und automatischem Seitenumbruch.
- **Mehrere Kapitel in eine Riesendatei packen:** Ein Markdown-File pro Kapitel beschleunigt den inkrementellen Satz, erleichtert Git-Reviews und erlaubt eigene Auftakte und Paritäten pro Kapitel.

:::callout{type="concept" title="Ein Text für alle Ausgaben"}
Bleibt Ihr Markdown frei von optischen Notbehelfen – ohne erzwungene Umbrüche oder Leertasten-Abstände –, liefert genau dieselbe Datei ohne Nacharbeit ein makelloses Druckbuch, eine klare Mobilansicht und ein barrierefreies fließendes EPUB.
:::

Mit dieser sicheren Schreibsprache im Gepäck widmet sich Teil II dem klassischen typografischen Handwerk: wie die Engine jede Zeile formt, Spalten ausbalanciert und mehrsprachige Bücher steuert.

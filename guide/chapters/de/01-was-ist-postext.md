:::part{number="I" title="Grundlagen" palette="band=#2b4acb"}
1. Was ist Postext und warum gibt es die Engine?
2. Wie die Engine denkt
3. Schreiben in editorialem Markdown
:::

# Was ist Postext und warum gibt es die Engine? {#por-que lead="Fünf Jahrhunderte Buchdruck haben das Handwerk lesbarer Seiten verfeinert; das Web entstand dagegen für flexible Oberflächen. Postext schlägt die Brücke zwischen beiden Welten und setzt Markdown als Bücher, Zeitschriften und Handbücher nach verlegerischen Maßstäben." summary="Der Unterschied zwischen Webdesign und Buchsatz – und wie Postext ihn löst"}

Postext ist eine **quelloffene Layout-Engine für den Buchsatz**, die das klassische Handwerk der Drucktypografie in den Browser und auf die Kommandozeile bringt. Das Grundprinzip ist klar und befreiend: Sie schreiben den Inhalt in erweitertem Markdown:index{term="Markdown, erweitertes"}, beschreiben das Erscheinungsbild in einer Konfiguration:index{term="Konfiguration"}, und die Engine berechnet die genaue Geometrie jeder Seite in echten typografischen Einheiten – Millimetern und Punkt.

Aus dieser einzigen Berechnung entstehen vier stimmige Ausgaben: eine interaktive Canvas-Vorschau, eine HTML-Fassung fürs Web, ein druckfertiges PDF und ein EPUB-3-E-Book. Was Sie am Bildschirm prüfen, entspricht Zeile für Zeile, Umbruch für Umbruch und Steg für Steg genau dem Bogen in der Druckerei.

Dieses Handbuch liefert selbst den besten Beweis. Niemand hat von Hand eine Abbildung in eine Ecke geschoben oder Seitenzahlen im Inhaltsverzeichnis abgetippt. Die fünf farbigen Teiltitel, die Initialen am Kapitelbeginn, die lebenden Kolumnentitel, alle Vektordiagramme, der Comic-Streifen, die Partitur und die interaktiven Übungen stammen aus einer einzigen offenen `.postext`-Datei.

:::callout{type="try" placement="top"}
Öffnen Sie das Bedienfeld **Text** in der Sandbox, wählen Sie dieses erste Kapitel und ergänzen oder streichen Sie einen Satz in diesem Absatz. Beobachten Sie, wie sich die Seite in Millisekunden neu setzt, beide Spalten am Fuß wieder bündig schließen und sämtliche Seitenzahlen im Verzeichnis nachziehen.
:::

Wenn Sie vor dem Einstieg einen schnellen Überblick wünschen, fasst :ref{id="postext-showreel"} Arbeitsweise und Ergebnisse der Engine in zwei Minuten zusammen. In Folio 3D läuft das Video direkt auf der Buchseite; auf Papier genügt ein Scan des QR-Codes.

Alles, was auf den folgenden Seiten entsteht – vom schlichten Roman über Fachhandbücher und Magazine bis zu Comics, Musikpartituren und interaktiven Lernkursen –, folgt derselben klaren Disziplin: sauberer, lesbarer Text auf der einen Seite, deklarative Satzregeln auf der anderen. So bleibt jedes Manuskript dauerhaft pflegbar und bereit für neue Formate.

## Zwei Handwerke: Oberflächen gestalten und Seiten setzen

:index{term="CSS und Buchsatz"}Modernes CSS leistet Großartiges für Webanwendungen. Flexbox, Grid und Container Queries bauen Formulare, Dashboards und Oberflächen, die sich geschmeidig jedem Bildschirm anpassen. Eine App zu entwerfen und ein Buch zu setzen sind jedoch grundlegend verschiedene Aufgaben, wie :ref{id="web-vs-editorial"} veranschaulicht.

In einer Weboberfläche bestimmt das Fenster: Leser scrollen ohne festen Anfang oder Schluss, und jede Komponente richtet sich lokal nach ihrem Container. Eine Buchseite hingegen hat **physische Grenzen**. Jedes Blatt besitzt ein festes Endformat, gespiegelte Stege für Bund und Beschnitt sowie eine Spaltenfolge, in der Text, Bilder und Fußnoten konfliktfrei zusammenwirken müssen.

:::callout{type="concept" title="Die goldene Regel des Buchsatzes"}
In einem Buch wirkt keine Entscheidung lokal. Verschiebt sich eine Abbildung drei Zeilen nach unten, ändert sie den Spaltenausgleich, drängt eine Fußnote weiter, versetzt den Seitenumbruch und verschiebt einen Registereintrag zwanzig Blätter früher.
:::

Wer Bücher, Handbücher oder lange Berichte allein mit CSS setzen will, stößt auf strukturelle Lücken, die :ref{id="feature-comparison"} Punkt für Punkt gegenüberstellt:

1. **Ausgeglichene Spalten mit Inhaltskenntnis.** CSS-Spalten verteilen Zeilen blind, ohne zu wissen, ob eine Überschrift allein am Spaltenfuß steht, eine Gleitabbildung auf Platz wartet oder ein Zwischenraum den bündigen Abschluss beider Spalten retten könnte.
2. **Zeilenumbruch über den ganzen Absatz.** Browser brechen gierig Zeile für Zeile um und blicken nie zurück. Professionelle Setzer wägen den gesamten Absatz ab, damit Wortabstände gleichmäßig bleiben und keine Gießbäche entstehen.
3. **Echter Schutz vor Schusterjungen, Hurenkindern und Waisenwörtern.** Eine einzelne erste oder letzte Absatzzeile am Spaltenumbruch stört den Lesefluss, und ein einzelnes kurzes Wort auf der Schlusszeile (*Ausgangszeile* oder *Runt*) lässt das Absatzende zerfransen.
4. **Gemeinsames Grundlinienraster.** In jeder gut gesetzten Publikation liegen die Zeilen der linken und rechten Spalte exakt auf gleicher Höhe, sodass Vorder- und Rückseite registerhaltig durchs Papier stehen.
5. **Vollständiger Buchapparat.** Lebende Kolumnentitel mit aktuellem Kapitelnamen, römische und arabische Folios, Kapitelanfänge mit fester Seitenparität, spaltentreue Fußnoten und automatische Verzeichnisse mit exakten Seitenzahlen. Selbst wenn Sie vorn ein ganzes Kapitel einfügen, passt sich der gesamte Apparat sofort widerspruchsfrei an.

:::callout{type="quote" placement="top"}
_Editoriale Typografie ist ein Problem globaler Balance. Der Browser erhielt eine großartige Sprache für Boxen, aber nie eine Engine, die ein ganzes Buch ausbalanciert._
:::

## Was Postext von klassischen Werkzeugen unterscheidet

:index{term="InDesign (.idml)"}Es liegt nahe zu fragen, warum nicht schlicht Textverarbeitung, Adobe InDesign oder LaTeX genügen. Jedes dieser Werkzeuge erfüllt seinen Zweck gut, entstand aber unter anderen Voraussetzungen als das moderne Web, wie :ref{id="tools-comparison"} zeigt.

- **Textverarbeitungen** machen das Schreiben leicht, bieten aber nur grobe typografische Kontrolle; jede Textänderung verschiebt Bilder, Tabellen und Seitenumbrüche oft unvorhersehbar.
- **Adobe InDesign** bleibt der Standard in Satzstudios, verlangt aber Handarbeit Seite für Seite, stützt sich auf proprietäre Desktop-Dateien und lässt sich weder in Web-Apps einbetten noch schlicht aus Code automatisieren.
- **LaTeX** glänzt im mathematischen und akademischen Satz, doch seine Syntax schreckt nichttechnische Autoren ab, die Übersetzung läuft fernab des Browsers und visuelle Vorlagen lassen sich im Team nur mühsam pflegen.

Postext vereint das Beste beider Welten: Es bringt die Satzregeln aus TeX und professionellem Publishing als **schlanke JavaScript- und WebAssembly-Bibliothek** zusammen, die im Browser, in Node, Bun oder als eigenständiges Kommandozeilenprogramm läuft.

## Fünf Jahrhunderte Handwerk in einer modernen Engine

Die Regeln von Postext sind keine technischen Launen, sondern geronnene Leseerfahrung. Das menschliche Auge liest Zeilen von 45 bis 75 Zeichen am entspanntesten – darum nutzt dieser Leitfaden zwei Spalten statt durchgehender 170-Millimeter-Zeilen. Blocksatz verlangt einen ruhigen, gleichmäßigen Grauwert ohne weiße Lücken, und jede Abbildung gehört *nach* den Satz, der sie erwähnt, niemals davor.

Generationen von Schriftsetzern hielten diese Regeln im Bleisatz von Hand ein. 1978 übertrug Donald Knuth mit TeX den optimalen Absatzumbruch in Software. Postext knüpft daran an und weitet diese Automatisierung auf das ganze Buch aus – von Querverweisen und mehrseitigen Tabellen bis zu Comics, Partituren, Übungen und Druckvorstufe in PDF/X.

## Aufbau des Leitfadens und für wen er geschrieben ist

Dieser Leitfaden gliedert sich in **fünf aufeinander aufbauende Teile**:

- **Teil I · Grundlagen** erklärt das Warum von Postext, die interne Pipeline und das erweiterte Markdown. Nach Kapitel 3 schreiben Sie vollständige Dokumente aus dem Stand.
- **Teil II · Typografisches Handwerk** führt vom Kleinen ins Große: Zeile und Absatz, Satzspiegel und Spalten, Abbildungen und Kästen sowie Bucharchitektur für mehrere Sprachen.
- **Teil III · Jenseits des Fließtexts** zeigt an lebenden Beispielen zusammengesetzte Vorlagenseiten, automatisch beschriftete Comics, Musikpartituren und auswertbare Übungen.
- **Teil IV · Vom Bildschirm in den Druck** behandelt die Sandbox, digitale Ausgaben, professionelle Druckvorstufe, Folio 3D sowie Automation mit CLI, Word, InDesign und KI-Agenten.
- **Teil V · Integration und Entwicklung** führt Entwicklerteams durch `postext-viewer`, UTF-16-Geometrie, revisionsfeste Anker, direkte Seitenbearbeitung sowie Node-Betrieb und Sicherheit.

**Verlage** pflegen eine einzige Quelle für Druck, Web und EPUB. **Bildungs- und Dokuteams** kombinieren Formeln, Code, Tabellen und Aufgaben ohne Umbruchkämpfe. **Entwickler** betten echten Buchsatz in wenigen Zeilen ein. **Gestalter** formulieren Regeln einmal und sehen sie über Hunderte Seiten treu erfüllt.

:::callout{type="note" title="Was Postext bewusst nicht sein will"}
Postext ersetzt kein CSS für Benutzeroberflächen und ist kein freies Zeichenbrett zum manuellen Schieben von Textboxen. Seine Stärke liegt in der klaren Trennung von **Inhalt** (im Markdown) und **Form** (in der Konfiguration), damit sich jede Änderung mühelos über das gesamte Buch ausbreitet.
:::

## Was Sie brauchen, um sofort loszulegen

Für Ihr erstes Buch ist weder schwere Desktop-Software noch eine komplexe Einrichtung nötig. Zwei direkte Wege stehen sofort offen:

- **Im Browser:** Öffnen Sie **postext.dev**, starten Sie die Sandbox und bearbeiten Sie direkt diesen Leitfaden oder legen Sie im Bedienfeld **Bücher** ein leeres Projekt an. Alle Änderungen werden lokal im Browser gespeichert, Sie arbeiten sofort offline weiter und exportieren PDF, EPUB oder `.postext` ohne Konto oder Anmeldung.
- **Im Terminal:** Installieren Sie das eigenständige Programm `postext` (oder nutzen Sie `npx postext-cli`), um Ordner voller Markdown-Kapitel in unter einer Sekunde zu setzen, Änderungen mit `--watch` live zu verfolgen oder den automatischen Buchbau direkt in Git-Workflows und CI-Pipelines einzubinden.

Jedes im Browser begonnene Projekt lässt sich als offene `.postext`-Datei sichern, im Lieblingseditor unter Git versionieren, per Pull Request im Team lektorieren und jederzeit für gestalterischen Feinschliff oder eine 3D-Buchprobe wieder in der Sandbox öffnen.

## Was Sie am Ende dieses Buches beherrschen

Mit der letzten Seite dieses Leitfadens verfügen Sie über das komplette Handwerkszeug für anspruchsvolle digitale und gedruckte Publikationen: Sie verfassen saubere Manuskripte in editorialem Markdown, entwerfen einen ausgewogenen Satzspiegel mit gespiegelten Stegen und Grundlinienraster, steuern Gleitobjekte, mehrseitige Tabellen, Vorlagenseiten, Comics, Partituren sowie auswertbare Übungen und liefern fehlerfreie Ausgaben für Web, EPUB 3 und PDF/X-Druckerei.

Wenn Sie Postext außerdem in eigene Webanwendungen, Redaktionssysteme oder Server einbauen, beherrschen Sie den interaktiven Seiten-Viewer, die bidirektionale Umrechnung zwischen UTF-16-Bereichen und Seitenpixeln, revisionsfeste Textanker, direkte Seitenbearbeitung sowie praxiserprobte Budgets für Leistung, Speicher und Content Security Policy.

Im nächsten Kapitel öffnen wir die Motorhaube der Engine und verfolgen Schritt für Schritt, wie aus schlichtem Klartext und deklarativen Regeln ein deterministischer Geometriebaum entsteht, der Bildschirmvorschau, Web-Ansicht, E-Book und Druckbogen mit derselben Submillimeter-Präzision speist.

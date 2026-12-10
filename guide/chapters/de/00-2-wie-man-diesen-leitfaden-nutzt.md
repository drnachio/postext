# Wie Sie diesen Leitfaden nutzen {style="front-double" toc="false"}

Dieses Handbuch zeigt, was Postext ist, wie die Engine im Inneren arbeitet und wie Sie ihre Werkzeuge sicher einsetzen – vom ersten Kapitel in Markdown bis zur Druckvorstufe oder digitalen Ausgabe.

:::callout{type="concept" title="Fünf schnelle Einstiege"}
- **Autoren und Dokumentation:** Kapitel 1 und 3 (Markdown), 6 (Abbildungen, Tabellen, Fußnoten) und 10 (Sandbox und Ausgaben).
- **Buchgestalter:** Teil II komplett (Kapitel 4 bis 7) zu Raster, Spalten, Paletten und mehrsprachigen Ausgaben.
- **Lehrbücher, Comics und Musik:** Kapitel 8 und 9 mit Vorlagen, Lettering, Partituren und aktiven Übungen.
- **Druckvorstufe und Automation:** Kapitel 11 und 12 zu CMYK, Sonderfarben, Folio 3D, CLI, InDesign und KI-Agenten.
- **Entwickler und Plattformen:** Teil V (Kapitel 13 bis 15) zu `postext-viewer`, Geometrie, Ankern, Editor, Node und CSP.
:::

## Ein Buch, das sich selbst setzt

Jede Seite vor Ihnen entsteht unmittelbar aus Klartext und einer einzigen Konfiguration: Teiltitel in fünf Farben, Initialen, Kolumnentitel, Vektordiagramme, Comic-Streifen, Partitur, Übungen und Register berechnen sich ohne Handarbeit neu.

In der Sandbox auf [der offiziellen Postext-Website](https://postext.dev) können Sie jeden Satz bearbeiten, die Palette oder das Seitenformat wechseln und sofort sehen, wie sich alle Spalten neu ausgleichen, Ihre `.postext`-Datei für Folio 3D laden oder das Original wiederherstellen.

:::columnbreak

## Über diese Ausgabe

**Satz und Typografie.** Gesetzt aus *Fraunces* (Titel und Initialen), *Lora* (Fließtext), *Bricolage Grotesque* (Zwischenüberschriften), *Geist* (Oberfläche, Tabellen, Legenden) und *Geist Mono* (Code), sämtlich unter der offenen SIL OFL. Die Diagramme sind Vektor-SVGs in einheitlichem Maßstab (4 E/mm) mit gestochen scharfem, durchsuchbarem Text im PDF.

**Sonderfarbe und Umschlag.** Der Goldton ist als metallische Sonderfarbe `PANTONE 871 C` angelegt; der Druckumschlag enthält Glanzlack-Aussparung und eine Rückenbreite, die Folio 3D direkt aus der Papierstärke berechnet.

:::callout{type="try" title="So folgen Sie den Beispielen"}
Überall finden Sie Kästen *In der Sandbox ausprobieren* für kurze Versuche direkt an diesem Leitfaden sowie Blöcke *Im Markdown* mit der exakten Syntax hinter jedem Ergebnis.
:::

## Open Source und Gemeinschaft

Postext und dieser Leitfaden stehen unter der **offenen MIT-Lizenz** – frei nutzbar für private Werke, Verlage und Bildungsplattformen. Quellcode, CLI-Programme, der Skill `postext-port`, Dokumentation und Foren liegen auf [dem offiziellen GitHub-Repository](https://github.com/drnachio/postext), wo Sie typografische Fragen stellen oder Ihre `.postext`-Datei teilen können.

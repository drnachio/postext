---
title: "Veleta"
---

# Veleta

Veleta ist ein kleines Programm, das die Sensoren einer selbst gebauten Wetterstation ausliest und jede Minute eine Zeile in eine CSV-Datei schreibt. Es läuft auf jedem Einplatinenrechner mit I²C-Bus und braucht etwa 40 MB Arbeitsspeicher. Wir haben es für die Station auf dem Dach unserer Schule geschrieben, die es seit März 2024 aufzeichnet; in dieser Zeit sind elf Stunden Daten verloren gegangen, alle bei einem einzigen Stromausfall.

Die [Aufbauanleitung][anleitung] beschreibt die Verkabelung und das Gehäuse. Releases und der Issue-Tracker liegen unter <https://veleta.example.org>, und Fragen, die keine Fehler sind, gehen an <station@veleta.example.org>.

[anleitung]: https://veleta.example.org/aufbau "Verkabelung und Gehäuse"

## Was es aufzeichnet

Jede Zeile der Datei enthält die Uhrzeit und die Spalten der Tabelle. Ein Messwert, auf den der Sensor nicht geantwortet hat, bleibt leer und wird nie als Null geschrieben; eine Lücke im Diagramm ist also eine Lücke in den Daten.

| Spalte | Größe | Einheit | Gelesen alle |
|---|---|:-:|--:|
| `time` | Zeitpunkt der Messung, UTC | ISO 8601 | 60 s |
| `temp` | Lufttemperatur in der Hütte | °C | 60 s |
| `rh` | Relative Luftfeuchte | % | 60 s |
| `pres` | Luftdruck in Stationshöhe | hPa | 60 s |
| `wind` | Mittlere Windgeschwindigkeit der Minute | m/s | 3 s |
| `rain` | Niederschlag seit Mitternacht Ortszeit | mm | je Kippung |

`veleta plot` zeichnet jede Spalte der Datei eines Tages. @Fig:day zeigt die Spalte `temp` vom 14. März 2025, einem klaren Tag nach einer kalten Nacht: Das Minimum kam kurz nach Sonnenaufgang, das Maximum am Nachmittag.

![Liniendiagramm der Lufttemperatur über 24 Stunden, ein Punkt alle zehn Minuten: der niedrigste Wert ist 6,1 °C um 06:40, der höchste 17,8 °C um 15:20](day-log.svg "Lufttemperatur auf dem Schuldach am 14. März 2025, aus der Spalte temp") {#fig:day}

## Schnellstart

```sh
veleta init --site "Schuldach" --lat 41.65 --lon -0.88
veleta run --every 60 --out data/   # eine CSV-Datei pro Tag
```

`veleta init` schreibt `veleta.toml` mit den Sensoren, die es am Bus findet. In dieser Datei benennen Sie eine Spalte um oder schalten einen Sensor ab; `veleta run` liest sie zur nächsten Minute neu ein.

## Stromversorgung

Die Station läuft an einem 20-Ah-Akku, den ein 30-W-Solarmodul lädt. @Tbl:power zeigt, was jeder Teil des Tages kostet: Ohne Sonne hält der Akku etwas mehr als vier Tage.

| Betriebsart | Strom | Stunden pro Tag | Ladung pro Tag |
|---|--:|--:|--:|
| Aufzeichnen | 180 mA | 23,6 | 4248 mAh |
| Hochladen über 4G | 650 mA | 0,4 | 260 mAh |
| **Summe** | | **24,0** | **4508 mAh** |

Table: Stromaufnahme der Station bei 5 V, gemessen über eine Woche im Februar {#tbl:power}

## Kalibrierung

Jeder Sensor driftet. Veleta führt in `veleta.toml` einen Korrekturwert je Spalte und addiert ihn zu jedem Messwert, bevor er geschrieben wird; die Rohwerte landen zusätzlich in `data/raw/`, sodass sich eine falsche Korrektur später rückgängig machen lässt. Jeden Oktober vergleichen wir das Thermometer mit einem Referenzthermometer: Im letzten Jahr lag die Korrektur bei +0,3 °C, der Feuchtesensor brauchte −2 %.

## Lizenz

Veleta ist freie Software unter der MIT-Lizenz. Pull-Requests sind willkommen; bei allem, was über eine Fehlerbehebung hinausgeht, eröffnen Sie bitte zuerst ein Issue, damit wir uns über den Weg einigen.

---

*Gesetzt in Source Serif 4, Source Sans 3 und Source Code Pro (SIL OFL). Text: Postext-Rezepte, CC BY 4.0.*

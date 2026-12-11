---
title: "Veleta"
---

# Veleta

Veleta is a small program that reads the sensors of a home-built weather station and writes one line per minute to a CSV file. It runs on any single-board computer with an I²C bus and needs about 40 MB of memory. We wrote it for the station on the roof of our school, which it has logged since March 2024; in that time it has lost eleven hours of data, all of them in one power cut.

The [setup guide][guide] covers the wiring and the enclosure. Releases and the issue tracker are at <https://veleta.example.org>, and questions that are not bugs can go to <station@veleta.example.org>.

[guide]: https://veleta.example.org/setup "Wiring and enclosure"

## What it records

Each line of the file holds the time and the columns below. A reading the sensor did not answer is left empty, never written as zero, so a gap in a chart is a gap in the data.

| Column | Quantity | Unit | Read every |
|---|---|:-:|--:|
| `time` | Time of the reading, UTC | ISO 8601 | 60 s |
| `temp` | Air temperature in the screen | °C | 60 s |
| `rh` | Relative humidity | % | 60 s |
| `pres` | Pressure at station level | hPa | 60 s |
| `wind` | Mean wind speed over the minute | m/s | 3 s |
| `rain` | Rain since local midnight | mm | each tip |

`veleta plot` draws any column of a day's file. @Fig:day is the `temp` column of 14 March 2025, a clear day after a cold night: the low came just after sunrise, the high in mid-afternoon.

![Line chart of air temperature over 24 hours, one point every ten minutes: the lowest reading is 6.1 °C at 06:40 and the highest 17.8 °C at 15:20](day-log.svg "Air temperature on the school roof, 14 March 2025, from the temp column") {#fig:day}

## Quick start

```sh
veleta init --site "school roof" --lat 41.65 --lon -0.88
veleta run --every 60 --out data/   # one CSV file a day
```

`veleta init` writes `veleta.toml` with the sensors it finds on the bus. Edit that file to rename a column or to switch a sensor off; `veleta run` reads it again at the next minute.

## Power

The station runs from a 20 Ah battery charged by a 30 W panel. @Tbl:power shows what each part of the day costs: on a day without sun the battery lasts a little over four days.

| Mode | Current | Hours per day | Charge per day |
|---|--:|--:|--:|
| Logging | 180 mA | 23.6 | 4,248 mAh |
| Upload over 4G | 650 mA | 0.4 | 260 mAh |
| **Total** | | **24.0** | **4,508 mAh** |

Table: Power drawn by the station at 5 V, measured over a week in February {#tbl:power}

## Calibration

Every sensor drifts. Veleta keeps one offset per column in `veleta.toml` and adds it to each reading before it is written; the raw readings go to `data/raw/` as well, so a wrong offset can be undone later. We check the thermometer against a reference one each October; last year the offset was +0.3 °C, and the humidity sensor needed −2 %.

## Licence

Veleta is free software under the MIT licence. Pull requests are welcome; for anything larger than a fix, please open an issue first so we can agree on the approach.

---

*Set in Source Serif 4, Source Sans 3 and Source Code Pro (SIL OFL). Text: Postext Cookbook, CC BY 4.0.*

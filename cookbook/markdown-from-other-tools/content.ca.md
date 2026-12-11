---
title: "Veleta"
---

# Veleta

Veleta és un programa petit que llegeix els sensors d'una estació meteorològica casolana i escriu una línia per minut en un fitxer CSV. Funciona en qualsevol ordinador de placa única amb bus I²C i necessita uns 40 MB de memòria. El vam escriure per a l'estació del terrat del nostre institut, que registra dades des del març del 2024; en aquest temps n'ha perdut onze hores, totes en un mateix tall de llum.

La [guia de muntatge][guia] explica el cablejat i la caixa. Les versions i el registre d'incidències són a <https://veleta.example.org>, i els dubtes que no siguin errors es poden enviar a <estacio@veleta.example.org>.

[guia]: https://veleta.example.org/muntatge "Cablejat i caixa"

## Què registra

Cada línia del fitxer porta l'hora i les columnes de la taula. Una lectura que el sensor no va respondre es deixa buida i mai no s'escriu com a zero, de manera que un forat en un gràfic és un forat en les dades.

| Columna | Magnitud | Unitat | Es llegeix cada |
|---|---|:-:|--:|
| `time` | Hora de la lectura, UTC | ISO 8601 | 60 s |
| `temp` | Temperatura de l'aire a la garita | °C | 60 s |
| `rh` | Humitat relativa | % | 60 s |
| `pres` | Pressió a l'estació | hPa | 60 s |
| `wind` | Velocitat mitjana del vent en el minut | m/s | 3 s |
| `rain` | Pluja des de la mitjanit local | mm | cada bolcada |

`veleta plot` dibuixa qualsevol columna del fitxer d'un dia. La @fig:day és la columna `temp` del 14 de març de 2025, un dia serè després d'una nit freda: la mínima va arribar just després de la sortida del sol, i la màxima, a mitja tarda.

![Gràfic de línia de la temperatura de l'aire en 24 hores, un punt cada deu minuts: la lectura més baixa és 6,1 °C a les 06:40 i la més alta 17,8 °C a les 15:20](day-log.svg "Temperatura de l'aire al terrat de l'institut, 14 de març de 2025, de la columna temp") {#fig:day}

## Primers passos

```sh
veleta init --site "terrat de l'institut" --lat 41.65 --lon -0.88
veleta run --every 60 --out data/   # un fitxer CSV per dia
```

`veleta init` escriu `veleta.toml` amb els sensors que troba al bus. Edita aquest fitxer per canviar el nom d'una columna o apagar un sensor; `veleta run` el torna a llegir al minut següent.

## Consum

L'estació funciona amb una bateria de 20 Ah que carrega un panell de 30 W. La @tbl:power recull el que costa cada part del dia: sense sol, la bateria aguanta una mica més de quatre dies.

| Mode | Corrent | Hores al dia | Càrrega al dia |
|---|--:|--:|--:|
| Registre | 180 mA | 23,6 | 4.248 mAh |
| Enviament per 4G | 650 mA | 0,4 | 260 mAh |
| **Total** | | **24,0** | **4.508 mAh** |

Table: Consum de l'estació a 5 V, mesurat durant una setmana de febrer {#tbl:power}

## Calibratge

Tots els sensors deriven amb el temps, i per això Veleta desa una correcció per columna a `veleta.toml` i la suma a cada lectura abans d'escriure-la; les lectures en brut van també a `data/raw/`, de manera que una correcció equivocada es pot desfer més tard. Comprovem el termòmetre amb un de referència cada octubre: l'any passat la correcció va ser de +0,3 °C, i el sensor d'humitat va necessitar −2 %.

## Llicència

Veleta és programari lliure amb llicència MIT. Les *pull requests* són benvingudes; per a qualsevol cosa més gran que una correcció, obre primer una incidència i així acordem l'enfocament.

---

*Compost en Source Serif 4, Source Sans 3 i Source Code Pro (SIL OFL). Text: Receptari de Postext, CC BY 4.0.*

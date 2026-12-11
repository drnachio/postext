---
title: "Veleta"
---

# Veleta

Veleta è un piccolo programma che legge i sensori di una stazione meteo costruita in casa e scrive una riga al minuto in un file CSV. Gira su qualsiasi computer a scheda singola con bus I²C e richiede circa 40 MB di memoria. L’abbiamo scritto per la stazione sul tetto della nostra scuola, che registra da marzo 2024; in questo tempo ha perso undici ore di dati, tutte durante un solo blackout.

La [guida al montaggio][guida] spiega il cablaggio e il contenitore. Le versioni e il tracker delle segnalazioni sono su <https://veleta.example.org>, e le domande che non riguardano errori si possono mandare a <stazione@veleta.example.org>.

[guida]: https://veleta.example.org/montaggio "Cablaggio e contenitore"

## Che cosa registra

Ogni riga del file contiene l’ora e le colonne della tabella. Una lettura a cui il sensore non ha risposto resta vuota e non viene mai scritta come zero: un buco in un grafico è quindi un buco nei dati.

| Colonna | Grandezza | Unità | Letta ogni |
|---|---|:-:|--:|
| `time` | Ora della lettura, UTC | ISO 8601 | 60 s |
| `temp` | Temperatura dell’aria nella capannina | °C | 60 s |
| `rh` | Umidità relativa | % | 60 s |
| `pres` | Pressione alla quota della stazione | hPa | 60 s |
| `wind` | Velocità media del vento nel minuto | m/s | 3 s |
| `rain` | Pioggia dalla mezzanotte locale | mm | a ogni basculata |

`veleta plot` disegna qualsiasi colonna del file di un giorno. La @fig:day è la colonna `temp` del 14 marzo 2025, una giornata serena dopo una notte fredda: la minima è arrivata subito dopo l’alba, la massima a metà pomeriggio.

![Grafico a linea della temperatura dell’aria in 24 ore, un punto ogni dieci minuti: la lettura più bassa è 6,1 °C alle 06:40 e la più alta 17,8 °C alle 15:20](day-log.svg "Temperatura dell’aria sul tetto della scuola, 14 marzo 2025, dalla colonna temp") {#fig:day}

## Per cominciare

```sh
veleta init --site "tetto della scuola" --lat 41.65 --lon -0.88
veleta run --every 60 --out data/   # un file CSV al giorno
```

`veleta init` scrive `veleta.toml` con i sensori che trova sul bus. Modifica quel file per rinominare una colonna o spegnere un sensore; `veleta run` lo rilegge al minuto successivo.

## Alimentazione

La stazione funziona con una batteria da 20 Ah caricata da un pannello da 30 W. La @tbl:power riporta quanto costa ogni parte della giornata: senza sole, la batteria dura poco più di quattro giorni.

| Modalità | Corrente | Ore al giorno | Carica al giorno |
|---|--:|--:|--:|
| Registrazione | 180 mA | 23,6 | 4248 mAh |
| Invio via 4G | 650 mA | 0,4 | 260 mAh |
| **Totale** | | **24,0** | **4508 mAh** |

Table: Consumo della stazione a 5 V, misurato per una settimana di febbraio {#tbl:power}

## Taratura

Ogni sensore deriva. Veleta conserva una correzione per colonna in `veleta.toml` e la somma a ogni lettura prima di scriverla; le letture grezze finiscono anche in `data/raw/`, così una correzione sbagliata si può annullare in seguito. Ogni ottobre confrontiamo il termometro con uno di riferimento: l’anno scorso la correzione era di +0,3 °C, e il sensore di umidità richiedeva −2 %.

## Licenza

Veleta è software libero con licenza MIT. Le *pull request* sono benvenute; per qualunque cosa vada oltre una correzione, apri prima una segnalazione, così ci accordiamo sull’approccio.

---

*Composto in Source Serif 4, Source Sans 3 e Source Code Pro (SIL OFL). Testo: Ricettario di Postext, CC BY 4.0.*

---
title: "Veleta"
---

# Veleta

Veleta es un programa pequeño que lee los sensores de una estación meteorológica casera y escribe una línea por minuto en un archivo CSV. Funciona en cualquier ordenador de placa única con bus I²C y necesita unos 40 MB de memoria. Lo escribimos para la estación de la azotea de nuestro instituto, que registra datos desde marzo de 2024; en este tiempo ha perdido once horas, todas en un mismo corte de luz.

La [guía de montaje][guia] explica el cableado y la caja. Las versiones y el registro de incidencias están en <https://veleta.example.org>, y las dudas que no sean errores pueden escribirse a <estacion@veleta.example.org>.

[guia]: https://veleta.example.org/montaje "Cableado y caja"

## Qué registra

Cada línea del archivo lleva la hora y las columnas de la tabla. Una lectura que el sensor no contestó se deja vacía y nunca se escribe como cero, así que un hueco en una gráfica es un hueco en los datos.

| Columna | Magnitud | Unidad | Se lee cada |
|---|---|:-:|--:|
| `time` | Hora de la lectura, UTC | ISO 8601 | 60 s |
| `temp` | Temperatura del aire en la garita | °C | 60 s |
| `rh` | Humedad relativa | % | 60 s |
| `pres` | Presión en la estación | hPa | 60 s |
| `wind` | Velocidad media del viento en el minuto | m/s | 3 s |
| `rain` | Lluvia desde la medianoche local | mm | cada vuelco |

`veleta plot` dibuja cualquier columna del archivo de un día. La @fig:day es la columna `temp` del 14 de marzo de 2025, un día despejado tras una noche fría: la mínima llegó justo después del amanecer, y la máxima, a media tarde.

![Gráfica de línea de la temperatura del aire en 24 horas, un punto cada diez minutos: la lectura más baja es 6,1 °C a las 06:40 y la más alta 17,8 °C a las 15:20](day-log.svg "Temperatura del aire en la azotea del instituto, 14 de marzo de 2025, de la columna temp") {#fig:day}

## Primeros pasos

```sh
veleta init --site "azotea del instituto" --lat 41.65 --lon -0.88
veleta run --every 60 --out data/   # un archivo CSV por día
```

`veleta init` escribe `veleta.toml` con los sensores que encuentra en el bus. Edita ese archivo para cambiar el nombre de una columna o apagar un sensor; `veleta run` lo vuelve a leer al minuto siguiente.

## Consumo

La estación funciona con una batería de 20 Ah que carga un panel de 30 W. La @tbl:power recoge lo que cuesta cada parte del día: sin sol, la batería aguanta algo más de cuatro días.

| Modo | Corriente | Horas al día | Carga al día |
|---|--:|--:|--:|
| Registro | 180 mA | 23,6 | 4248 mAh |
| Envío por 4G | 650 mA | 0,4 | 260 mAh |
| **Total** | | **24,0** | **4508 mAh** |

Table: Consumo de la estación a 5 V, medido durante una semana de febrero {#tbl:power}

## Calibración

Todos los sensores derivan. Veleta guarda una corrección por columna en `veleta.toml` y la suma a cada lectura antes de escribirla; las lecturas en bruto van también a `data/raw/`, de modo que una corrección equivocada se puede deshacer después. Comprobamos el termómetro con uno de referencia cada octubre: el año pasado la corrección fue de +0,3 °C, y el sensor de humedad necesitó −2 %.

## Licencia

Veleta es software libre con licencia MIT. Las *pull requests* son bienvenidas; para algo más grande que un arreglo, abre antes una incidencia y así acordamos el enfoque.

---

*Compuesto en Source Serif 4, Source Sans 3 y Source Code Pro (SIL OFL). Texto: Recetario de Postext, CC BY 4.0.*

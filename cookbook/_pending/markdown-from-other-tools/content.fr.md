---
title: "Veleta"
---

# Veleta

Veleta est un petit programme qui lit les capteurs d’une station météo faite maison et écrit une ligne par minute dans un fichier CSV. Il tourne sur n’importe quel ordinateur monocarte doté d’un bus I²C et demande environ 40 Mo de mémoire. Nous l’avons écrit pour la station installée sur le toit de notre lycée, qu’il enregistre depuis mars 2024 ; en tout ce temps, il a perdu onze heures de données, toutes lors d’une même coupure de courant.

Le [guide de montage][guide] décrit le câblage et le boîtier. Les versions et le suivi des tickets se trouvent sur <https://veleta.example.org>, et les questions qui ne sont pas des bogues peuvent être envoyées à <station@veleta.example.org>.

[guide]: https://veleta.example.org/montage "Câblage et boîtier"

## Ce qu’il enregistre

Chaque ligne du fichier porte l’heure et les colonnes du tableau. Une mesure à laquelle le capteur n’a pas répondu reste vide et n’est jamais écrite comme un zéro : un trou dans une courbe est donc un trou dans les données.

| Colonne | Grandeur | Unité | Lue toutes les |
|---|---|:-:|--:|
| `time` | Heure de la mesure, UTC | ISO 8601 | 60 s |
| `temp` | Température de l’air sous abri | °C | 60 s |
| `rh` | Humidité relative | % | 60 s |
| `pres` | Pression au niveau de la station | hPa | 60 s |
| `wind` | Vitesse moyenne du vent sur la minute | m/s | 3 s |
| `rain` | Pluie depuis minuit, heure locale | mm | à chaque bascule |

`veleta plot` trace n’importe quelle colonne du fichier d’une journée. La @fig:day montre la colonne `temp` du 14 mars 2025, une journée claire après une nuit froide : le minimum est arrivé juste après le lever du soleil, le maximum en milieu d’après-midi.

![Courbe de la température de l’air sur 24 heures, un point toutes les dix minutes : la mesure la plus basse est 6,1 °C à 06:40 et la plus haute 17,8 °C à 15:20](day-log.svg "Température de l’air sur le toit du lycée, 14 mars 2025, d’après la colonne temp") {#fig:day}

## Démarrage rapide

```sh
veleta init --site "toit du lycée" --lat 41.65 --lon -0.88
veleta run --every 60 --out data/   # un fichier CSV par jour
```

`veleta init` écrit `veleta.toml` avec les capteurs qu’il trouve sur le bus. Modifiez ce fichier pour renommer une colonne ou couper un capteur ; `veleta run` le relit à la minute suivante.

## Alimentation

La station fonctionne sur une batterie de 20 Ah chargée par un panneau de 30 W. Le @tbl:power indique ce que coûte chaque moment de la journée : sans soleil, la batterie tient un peu plus de quatre jours.

| Mode | Courant | Heures par jour | Charge par jour |
|---|--:|--:|--:|
| Enregistrement | 180 mA | 23,6 | 4 248 mAh |
| Envoi en 4G | 650 mA | 0,4 | 260 mAh |
| **Total** | | **24,0** | **4 508 mAh** |

Table: Consommation de la station sous 5 V, mesurée pendant une semaine de février {#tbl:power}

## Étalonnage

Tous les capteurs dérivent. Veleta garde une correction par colonne dans `veleta.toml` et l’ajoute à chaque mesure avant de l’écrire ; les mesures brutes partent aussi dans `data/raw/`, si bien qu’une correction erronée peut être annulée plus tard. Nous comparons le thermomètre à un thermomètre de référence chaque octobre : l’an dernier, la correction était de +0,3 °C, et le capteur d’humidité demandait −2 %.

## Licence

Veleta est un logiciel libre sous licence MIT. Les *pull requests* sont les bienvenues ; pour tout ce qui dépasse une correction, ouvrez d’abord un ticket afin que nous nous mettions d’accord sur l’approche.

---

*Composé en Source Serif 4, Source Sans 3 et Source Code Pro (SIL OFL). Texte : Recettes Postext, CC BY 4.0.*

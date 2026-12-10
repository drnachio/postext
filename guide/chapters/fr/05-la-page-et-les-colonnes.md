# La page, la grille et les colonnes {#columns lead="Si la ligne est le pouls d’un livre, la page est son architecture. Des marges généreuses, une justification confortable, une grille de ligne de base partagée et des colonnes qui finissent à niveau donnent à un ouvrage toute sa tenue." summary="Géométrie de la double page, justification et interlignage, colonnes, grille et équilibrage"}

Avant même de lire le premier mot, le lecteur perçoit les proportions d’une page ouverte. Une marge intérieure trop étroite oblige à forcer sur la reliure pour lire les lignes proches du pli ; une marge extérieure trop mince laisse les pouces masquer le texte ; des colonnes inégales donnent un air de brouillon. Dans Postext, toute cette architecture se déclare une seule fois en mesures physiques exactes, en millimètres ou en points typographiques.

:index{term="gouttière (gutter)"}:index{term="fond perdu (bleed)"}La :ref{id="page-geometry-spread"} réunit sur un seul plan toute la géométrie d’une double page : la ligne de **format fini** (*trim*), le **fond perdu** de 3 millimètres assurant que les bandeaux colorés atteignent le bord massicoté sans filet blanc, les **marges en miroir**, les **titres courants**, la **gouttière** entre colonnes et la **grille de ligne de base** qui solidarise l’ensemble au millimètre près sur toute la double page.

## Géométrie de la page et formats courants

:index{term="marges en miroir"}Un livre Postext peut adopter l’un des formats classiques de l’édition — rassemblés dans le :ref{id="preset-sizes"} — ou des dimensions libres en millimètres, pouces ou points. Avec `margins.mirror: true`, les marges gauche et droite deviennent **intérieure (dos)** et **extérieure (coupe)** et s’inversent automatiquement entre page paire (verso) et impaire (recto).

:index{term="formats de page"}Les folios suivent eux aussi la logique du livre : chiffres arabes, chiffres romains bas-de-casse (`i, ii, iii`) pour les pages liminaires ou remise à 1 à l’ouverture du chapitre 1, tandis que la visionneuse distingue toujours le numéro imprimé de la position physique du feuillet. Cette distinction claire évite toute erreur lors de l’imposition de couverture, des index analytiques ou des cahiers spéciaux de l’ouvrage, et facilite grandement la relecture en équipe.

## Justification, corps et interlignage : le triangle clé

:index{term="justification et interlignage"}En typographie, trois mesures sont indissociables : le **corps** du caractère, l’**interlignage** (distance entre deux lignes de base consécutives) et la **justification** (largeur utile de la colonne). Plus la ligne s’allonge, plus l’œil demande d’interlignage pour retrouver sans hésiter le début de la ligne suivante.

Ce guide utilise un format de 210 × 280 millimètres avec des marges latérales de 20 millimètres, soit un empagement de 170 millimètres. Composée sur une seule colonne, chaque ligne dépasserait 115 caractères et deviendrait pénible à suivre. Divisée en deux colonnes séparées par une gouttière de 7,5 millimètres, chaque colonne mesure 81,25 millimètres et accueille 50 à 62 caractères par ligne en Lora 9,5 points sur 15,6 points d’interlignage : en plein cœur de la zone de confort visuel.

:::callout{type="concept" title="La règle pratique de la justification"}
Visez toujours **45 à 75 caractères par ligne** (espaces compris) et un interlignage entre **1,35 et 1,5 fois le corps**. Sur un grand format (A4, revue ou 21 × 28 cm), passez à deux colonnes ou à une colonne et demie plutôt que d’étirer les lignes d’un bord à l’autre.
:::

## Trois structures de colonnes pour chaque genre

Postext propose trois dispositions de colonnes prêtes à servir tous les genres éditoriaux, illustrées par :ref{id="column-structures"} :

1. **Une colonne (`single`) :** idéale pour les romans, essais, biographies et formats poche ou 15 × 23 cm, où la lecture continue appelle un bloc calme et régulier.
2. **Deux colonnes (`double`) :** la norme des revues, manuels techniques, catalogues et guides illustrés de grand format, alliant lecture vive et figures ou tableaux sur une ou deux colonnes.
3. :index{term="colonne et demie"}**Colonne et demie (`one-and-a-half`) :** une large colonne principale côté dos et une colonne latérale étroite côté coupe réservée aux figures, définitions, notes ou pictogrammes. C’est l’architecture privilégiée des manuels scolaires et scientifiques modernes.

Entre les colonnes, vous fixez la largeur de gouttière (`gutterWidth`) et, si la maquette l’exige, un filet vertical séparateur qui s’efface proprement devant tout bandeau, figure ou titre sur toute la largeur.

## Titres hiérarchisés sans coupures maladroites

Les titres de niveau `#` à `######` rythment la lecture et nourrissent la table des matières. Dans Postext, chaque niveau définit sa police, son corps, sa graisse, sa couleur, son modèle de numérotation (`{1}.{2}` en décimal ou vide pour des titres épurés comme ici) et son éventuel saut de page selon la parité paire ou impaire.

:index{term="lettrines (dropCap)"}Par défaut, `headings.keepWithNext: true` garantit qu’aucun intertitre ne reste abandonné en pied de colonne sans au moins deux lignes du paragraphe qu’il annonce. Un niveau 1 peut en outre porter une **lettrine automatique** (`dropCap`) sur son premier paragraphe — telle l’initiale en Fraunces suivie de trois mots en petites capitales ouvrant chaque chapitre de ce manuel — et un bandeau d’ouverture complet en fond perdu.

## La grille de ligne de base : une harmonie invisible

Tenez un bon livre à contre-jour : les lignes du recto coïncident exactement avec celles du verso, et sur une double page les lignes de gauche et de droite se répondent à la même hauteur. Ce registre naît de la **grille de ligne de base**:index{term="grille de ligne de base"}.

Dans Postext, ce pas vertical découle de l’interlignage du corps (15,6 points dans ce guide). Dès qu’un élément d’une autre hauteur — un intertitre en Bricolage Grotesque, un encadré, une liste ou une équation — interrompt le rythme, le moteur cale l’espace qui suit à la fraction exacte nécessaire pour ramener la ligne suivante pile sur la grille partagée, comme le montre :ref{id="baseline-and-balance"}.

## Des colonnes qui finissent à niveau

Rien ne trahit plus vite une mise en page automatisée sommaire qu’une page où la colonne de gauche descend jusqu’en bas tandis que celle de droite s’arrête trois lignes plus haut. Pour l’éviter, Postext exécute un **équilibrage des colonnes sur trois niveaux de priorité**:index{term="équilibrage des colonnes"} :

1. **Blanc au-dessus des intertitres :** ajoute ou reprend jusqu’à une ligne de grille avant les titres internes avant de toucher au texte courant.
2. **Espacement entre blocs :** répartit discrètement de fines variations autour des listes, encadrés et citations.
3. **Ajustement de densité d’un paragraphe :** en dernier recours sur une page dépourvue d’intertitres ou d’encadrés, demande au coupeur Knuth–Plass de composer un paragraphe une ligne plus long ou plus court sans nuire à la lisibilité.

En fin de chapitre opère l’ajustement complémentaire : au lieu de remplir la colonne de gauche jusqu’au pied et de laisser la droite presque vide, le moteur partage équitablement les dernières lignes entre les deux colonnes pour clore le chapitre avec symétrie.

## Bandeaux pleine page et maîtrise de l’équilibrage

:index{term="bandeaux pleine page"}Un titre de niveau 1, un schéma panoramique, un large tableau ou un encadré sombre de chiffres clés peut couvrir toute la largeur d’empagement (`span: "page"`). Lorsqu’un tel bandeau traverse la page à mi-hauteur, Postext équilibre les colonnes situées *au-dessus* avant de poursuivre dessous, afin que l’œil lise toujours de gauche à droite sans ambiguïté.

Si un projet impose des règles de maquette strictes — interdire qu’une liste se coupe entre deux colonnes ou qu’une figure s’éloigne de deux pages —, chaque règle se règle en mode `allow`, `warn` (avertissement dans Vérifications) ou `avoid` (le moteur recherche automatiquement une variante conforme).

:::callout{type="try"}
Ouvrez **Maquette › Page et colonnes** et basculez provisoirement de *Deux colonnes* à *Une colonne*, ou affichez la grille de ligne de base dans la barre du Canvas. Vous verrez chaque ligne de texte courant, même après un intertitre ou un encadré, retomber pile sur ses repères.
:::

## Quatre recettes éprouvées de géométrie éditoriale

Si vous démarrez un ouvrage et hésitez sur le format, les marges et les colonnes, ces quatre architectures classiques offrent un point de départ éprouvé en imprimerie :

- **Roman ou essai littéraire (150 × 230 mm) :** une colonne sereine, marges en miroir de 22 mm intérieur et 18 mm extérieur, corps serif 10,5 pt sur 15 pt et alinéa de 4,5 mm.
- **Manuel technique ou guide illustré (210 × 280 mm) :** deux colonnes à gouttière de 7,5 mm, marges latérales de 20 mm et corps 9,5 pt sur 15,6 pt d’interlignage, comme ce guide.
- **Manuel scolaire ou scientifique (190 × 260 mm) :** *colonne et demie*, avec empagement principal de 110 mm côté dos et colonne latérale de 42 mm côté coupe pour définitions, icônes et figures.
- **Rapport ou mémoire (A4, 210 × 297 mm) :** une colonne à marges de 28 mm, ou deux colonnes à gouttière de 9 mm lorsque dominent tableaux comparatifs, indicateurs visuels, annexes statistiques et séries de données techniques détaillées exigeant un repérage rapide sur toute la largeur.

## Parité des pages et ouvertures soignées

:index{term="parité des pages"}En édition imprimée, les pages vont par paires : **verso** (paire, à gauche) et **recto** (impaire, à droite). Chaque titre choisit sa règle `breakBefore.parity` :

- **`any` :** ouvre sur la page suivante sans feuillet blanc (rapports numériques).
- **`odd` ou `even` :** impose le côté sans page blanche si la parité coïncide déjà.
- **`always-odd` :** ouvre chaque partie et chapitre en belle page impaire avec verso blanc à gauche — la règle de ce guide.

:::callout{type="concept" title="Concevoir par doubles pages"}
Un lecteur ne regarde presque jamais une page isolée : il embrasse deux pages en regard. Activez la vue en doubles pages dans le Canvas pour vérifier l’équilibre visuel de chaque paire.
:::

## Exprimer la géométrie dans la configuration

Déclarer cette architecture dans `config.page` tient en quelques lignes exprimées en millimètres réels :

```json {title="geometrie.json"}
"page": {
  "width":  { "value": 210, "unit": "mm" },
  "height": { "value": 280, "unit": "mm" },
  "margins": { "mirror": true }
}
```

Associez ce socle à `layout` dans **Folio 3D**.

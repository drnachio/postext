:::part{number="II" title="Le métier typographique" palette="band=#8f6408"}
4. L’art de la ligne et du paragraphe
5. La page, la grille et les colonnes
6. Figures, tableaux, encadrés et notes
7. Architecture du livre et éditions multilingues
:::

# L’art de la ligne et du paragraphe {#tipografia lead="Un paragraphe de qualité éditoriale ne se coupe jamais ligne par ligne. Postext évalue tout le bloc d’un seul tenant, pèse le rythme des espaces, des césures et des mots isolés, et retient la combinaison offrant le gris le plus apaisant pour l’œil." summary="Algorithme Knuth–Plass, césure, écritures du monde, veuves, listes et mathématiques"}

:index{term="gris typographique"}La différence entre une page qui donne envie de lire pendant des heures et une autre qui lasse au troisième paragraphe tient souvent à une qualité que peu de lecteurs savent nommer : le **gris typographique**. En plissant légèrement les yeux devant un bon livre imprimé, chaque colonne présente une trame grise homogène, sans lézardes blanches serpentant vers le bas ni lignes comprimées voisinant avec des lignes distendues.

Les navigateurs et la plupart des éditeurs peinent à obtenir cette régularité parce qu’ils appliquent un algorithme **glouton** : ils remplissent la première ligne autant que possible, ajustent les espaces de cette seule ligne et passent à la suivante sans jamais revenir en arrière. Qu’un mot long se présente au début de la deuxième ligne, et la première s’étire brusquement en creusant un trou disgracieux qui brise immédiatement le rythme de lecture.

## Comment Postext décide où couper : Knuth–Plass

Pour éviter ces à-coups, Postext met en œuvre l’algorithme de **Donald Knuth et Michael Plass**:index{term="Knuth–Plass (algorithme de)"} (celui qui a fait la renommée typographique de TeX). Plutôt que de trancher ligne par ligne, le moteur modélise le paragraphe entier comme une suite de trois primitives illustrées dans :ref{id="knuth-plass-comparison"} :

- :index{term="boîtes, colle et pénalités"}**Boîtes :** mots, syllabes ou formules de largeur fixe et incompressible.
- **Colle :** espaces entre mots douées d’une largeur naturelle et d’une élasticité mesurée leur permettant de s’étirer ou de se resserrer doucement selon la densité de chaque phrase, sans créer de lézardes ni d’étouffement.
- **Pénalités :** points de coupure possibles — comme une coupure syllabique avec trait d’union — assortis d’un coût numérique reflétant leur degré de tolérance.

Sur cette carte, le moteur mesure la tension de chaque ligne candidate, la range en quatre classes (*serrée*, *normale*, *lâche*, *très lâche*) et ajoute une pénalité supplémentaire si deux traits d’union se succèdent ou si une ligne très lâche jouxte une ligne très serrée. Le coût global est calculé par programmation dynamique en quelques microsecondes pour retenir le chemin au démérite total minimal :

$$d = (1 + b + p)^2$$

Sacrifier un millimètre sur la première ligne suffit souvent à laisser les quatre suivantes respirer naturellement et à effacer une lézarde au cœur de la colonne. Cette vision globale est impossible ligne à ligne et explique pourquoi un paragraphe composé par Postext évoque immédiatement un livre imprimé avec soin.

:::callout{type="concept" title="Justifié ou en drapeau : les deux sont optimisés"}
Même si l’on associe volontiers Knuth–Plass au texte justifié, Postext l’applique également au texte ferré à gauche (*en drapeau*). Au lieu d’alterner des lignes très longues et d’autres très brèves, le moteur régularise le bord droit du paragraphe pour offrir une silhouette harmonieuse et reposante.
:::

## Césure et dictionnaires linguistiques

Dans des colonnes étroites de 75 à 85 millimètres, justifier sans couper les mots ouvre inévitablement des trous. Postext embarque les motifs de **césure**:index{term="césure"} de Liang dans neuf langues prêtes à l’emploi — français, anglais, espagnol, catalan, allemand, italien, portugais, néerlandais et grec — ainsi que la prise en charge du russe.

Chaque langue applique ses usages orthotypographiques : nombre minimal de lettres avant et après le trait d’union (`leftMin` et `rightMin` — en français, deux avant et trois après), autorisation de couper les mots courts ou en capitales et coût relatif d’une césure face à l’espacement. Vous pouvez aussi déclarer un dictionnaire d’exceptions propre au livre — pratique pour les noms propres, marques ou termes médicaux — ou marquer un court passage étranger avec `:lang[…]{lang="en"}` pour qu’il se coupe selon sa propre langue sans toucher au reste du chapitre.

## Orphelines, veuves, lignes creuses et règles maison

Au-delà de l’espacement interne, certains défauts de fin de paragraphe ou de saut de colonne trahissent une mise en page négligée et fatiguent la lecture. La :ref{id="widow-orphan-runt"} rassemble les trois classiques que Postext corrige automatiquement à chaque saut de colonne :

- :index{term="orphelines et veuves"}**Ligne orpheline :** première ligne d’un paragraphe abandonnée seule en pied de colonne tandis que la suite passe à la colonne suivante.
- **Ligne veuve :** dernière ligne d’un paragraphe isolée en tête d’une nouvelle colonne.
- :index{term="ligne creuse (runt)"}**Ligne creuse (*runt*) :** mot isolé ou court fragment de moins de vingt caractères pendant à la fin d’un paragraphe. Quand le cas se présente, le moteur réévalue tout le paragraphe pour voir si un léger resserrement absorbe ce mot ou s’il vaut mieux faire descendre un voisin de la ligne précédente sans altérer le gris.

À ces garde-fous s’ajoutent les *règles maison* de la tradition éditoriale : **échelles de césures** (limiter le nombre de lignes consécutives finissant par un trait d’union, trois au plus en usage français), **répétitions** (mots identiques empilés en début ou fin de lignes voisines) et **longueur minimale de dernière ligne**. Chaque règle se règle en mode *autoriser*, *signaler dans Vérifications* ou *éviter activement*.

## Écritures du monde : chinois, japonais et arabe

La typographie professionnelle ne s’arrête pas à l’alphabet latin. Postext traite le **chinois**, le **japonais** et l’**arabe** en citoyens de plein droit, en appliquant les normes propres à chaque tradition dès que vous modifiez `config.locale` :

- :index{term="furigana (ruby)"}:index{term="chinois et japonais (CJK)"}**Chinois et japonais (CJK) :** chaque sinogramme occupe un carré uniforme (*cadratin*), il n’y a ni espaces entre mots ni césure par trait d’union, et la ponctuation obéit à des règles strictes d’ouverture et de clôture de ligne (*kinsoku*), comme le montre :ref{id="cjk-composition"}. La région (`zh-Hans-CN`, `zh-Hant-TW`, `ja-JP`) règle automatiquement la compression des signes contigus (style *Kaiming*), la ponctuation débordante (*burasagari*), les annotations *furigana* (`{kanji|lecture}`) et les points d’emphase (*boten*). Avec `writingMode: "vertical-rl"`, tout le livre bascule en composition verticale de droite à gauche, relié sur le bord droit.
- :index{term="kashida (arabe)"}:index{term="arabe (droite à gauche)"}**Arabe et écritures de droite à gauche :** avec `locale: "ar"`, le moteur inverse automatiquement le sens de lecture, l’ordre des colonnes, les marges intérieures et la reliure. Comme les lettres arabes se lient entre elles, on ne les coupe ni ne les interlettre jamais ; le moteur justifie par allongement calligraphique (*kashida*), préserve les voyelles (*harakat*), remplace l’italique par le gras et ordonne les segments latins selon l’algorithme bidirectionnel d’Unicode.

## Emphase, chiffres, listes et mathématiques vectorielles

Les détails microtypographiques achèvent la tenue d’une ligne :

- **Vraies fontes et styles de chiffres :** gras et italique utilisent toujours d’authentiques fontes dessinées, jamais d’inclinaison artificielle. Vous choisissez entre chiffres *elzéviriens* (à hampes et jambages, idéaux en prose) ou *tabulaires* (alignés en colonne pour les tableaux chiffrés et bilans).
- **Listes ordonnées et à puces :** elles gèrent jusqu’à cinq niveaux avec puces, numérotation arabe, romaine ou alphabétique, retrait négatif calé sur la grille et couleur liée à la palette du livre.
- :index{term="mathématiques (MathJax)"}**Mathématiques de qualité académique :** les formules saisies en syntaxe LaTeX — telle $e^{i\pi} + 1 = 0$ dans la ligne — sont composées par **MathJax en tracés vectoriels purs** dans Canvas, HTML, PDF et EPUB. Les équations hors texte se posent sur la grille de ligne de base, gèrent matrices, fractions, intégrales et définitions par cas, et conservent un texte accessible dans le PDF balisé :

$$\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \qquad f(x) = \begin{cases} x^2 & \text{si } x \ge 0 \\ -x & \text{si } x < 0 \end{cases}$$

:::callout{type="try"}
Ouvrez **Maquette › Typographie** dans le Sandbox et désactivez provisoirement *Coupure optimale des lignes* et *Éviter les lignes creuses*. Voyez aussitôt changer le rythme des espaces et les fins de paragraphe sur cette page même, puis réactivez-les pour apprécier le retour d’un gris régulier sur les deux colonnes en regard et la disparition immédiate des couloirs blancs.
:::

## Poésie, tabulations et retraits maîtrisés

Tous les textes ne se composent pas en prose continue. Postext offre des outils typographiques dédiés aux genres littéraires, juridiques et techniques exigeant un alignement précis et régulier sans jamais recourir à des suites d’espaces de calage manuelles qui cassent la grille au moindre changement de corps :

- :index{term="poésie et vers"}**Vers et poésie (`:::verse`) :** préserve exactement chaque retour à la ligne, les retraits initiaux du manuscrit et les blancs entre strophes. Avec `keepStanzas: true`, une strophe courte (haïku ou quatrain) ne se coupe jamais entre deux pages, et en poésie arabe classique les deux hémistiches séparés par `||` s’alignent automatiquement.
- :index{term="tabulations (:tab)"}**Vraies tabulations (`:tab`) :** menus, distributions de théâtre, tarifs, barèmes ou formulaires se règlent par taquets dans le style de paragraphe (`tabStops`) avec alignement gauche, droit, centré ou décimal et points de conduite ou filets fins. Dans le PDF balisé, ces points de conduite sont marqués comme artefacts afin qu’un lecteur d’écran lise directement « Chapitre 4, page 20 ».
- :index{term="numéros de ligne"}**Numéros de ligne en marge (`lineNumbers`) :** pour les éditions critiques, textes classiques, ouvrages juridiques ou anthologies poétiques, le moteur numérote automatiquement toutes les cinq lignes dans la marge extérieure sans rien ajouter au texte.

## Microtypographie : réglages conseillés pour démarrer

Lorsque vous créez une publication en français à partir de zéro, ces cinq réglages de `bodyText` assurent une base éditoriale solide dès le premier jet :

1. **Activez la coupure optimale et la césure française :** associer la coupure sur tout le paragraphe (`optimalLineBreaking`) et la césure (`hyphenation` en `fr`) supprime presque toutes les lignes lâches et les lézardes.
2. **Choisissez l’alinéa ou l’espacement, jamais les deux :** dans un livre ou un manuel, un alinéa de première ligne de 4 mm (`firstLineIndent`) sans blanc supplémentaire entre paragraphes préserve la continuité du rythme vertical.
3. **Activez les protections de chute de paragraphe :** `avoidWidows`, `avoidOrphans` et `avoidRunts` coopèrent dans la boucle de convergence sans vous obliger à intervenir à la main.
4. **Liez les couleurs d’emphase à la palette :** gardez `boldColor` et `italicColor` en encre principale (`ink`) et réservez la couleur de partie (`band`) aux intertitres, renvois `:ref` et repères de navigation pour éviter toute surcharge visuelle.
5. **Inspectez la texture en vue double page :** dézoomez le Canvas à 50 % pour juger le *gris typographique* d’ensemble sans vous laisser distraire par des mots isolés. Un paragraphe réussi se reconnaît d’emblée à la netteté de ses bords et à l’absence de couloirs blancs.

:::callout{type="concept" title="Une bonne typographie ne crie jamais"}
Le plus beau compliment fait à une mise en page typographique est qu’on ne la remarque pas : le lecteur tourne les pages sans heurt visuel, pendant que le moteur veille discrètement sur chaque espace, césure et fin de paragraphe.
:::

Une fois maîtrisée la mécanique interne de la ligne et du paragraphe — du modèle de boîtes, colle et pénalités aux césures linguistiques, en passant par le CJK, l’arabe et les équations vectorielles —, l’étape naturelle consiste à bâtir le cadre qui les accueille. Au chapitre suivant, nous abordons la géométrie complète de la page : marges en miroir, justification idéale, grille de ligne de base partagée, bandeaux pleine page et équilibrage automatique des colonnes en regard.

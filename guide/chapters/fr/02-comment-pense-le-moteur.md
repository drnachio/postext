# Comment pense le moteur {#engine lead="Un texte en Markdown et une configuration entrent ; il en sort un arbre virtuel où chaque lettre, figure et filet possède des coordonnées exactes en millimètres. Entre les deux, une chaîne rapide mesure sans toucher au DOM et converge en quelques millisecondes." summary="Des entrées aux quatre sorties : analyse, mesure sans DOM, WASM et convergence"}

Pour bien maîtriser un outil, il vaut la peine de comprendre comment il raisonne de l’intérieur. Bien que Postext arbitre des décisions typographiques délicates, son architecture demeure d’une grande clarté : elle fonctionne comme une **chaîne déterministe** sans effets de bord, illustrée par :ref{id="pipeline-architecture"}. À Markdown, configuration et polices identiques, le moteur produira exactement les mêmes pages aujourd’hui, demain, sur votre ordinateur portable ou sur un serveur de production.

Ce caractère déterministe transforme radicalement la méthode de travail. Il n’y a ni fichier binaire opaque sujet à la corruption, ni écart mystérieux entre l’aperçu à l’écran et le fichier envoyé chez l’imprimeur. Tout découle d’une seule source de vérité et traverse toujours les mêmes quatre étapes vérifiables : analyse sémantique, mesure exacte, composition et rendu.

## Séparer le fond de la forme : contenu et configuration

La chaîne reçoit trois ingrédients indépendants qui ne se mélangent jamais :

1. **Le contenu en Markdown enrichi.** Il déclare la structure et le sens : chapitres, intertitres, paragraphes, listes, formules, appels de figures, notes de bas de page, entrées d’index, exercices ou blocs de pages composées. Il porte aussi des métadonnées YAML facultatives dans le premier chapitre (titre, sous-titre et auteur).
2. **La configuration de maquette (`config`).** Elle rassemble les règles formelles du livre : format de page, marges en miroir, familles de caractères, interlignage, styles de titres et d’encadrés, palette de couleurs, titres courants, gabarits de pages composées et paramètres d’imprimerie ou 3D.
3. **Les ressources et les polices.** Images vectorielles ou photographiques, modèles de tableaux, vidéos et fichiers de polices (`.woff2`, `.ttf` ou `.otf`) garantissant que le livre soit mesuré avec les mêmes métriques exactes sur toute machine.

Séparer ces trois plans signifie qu’un même manuscrit devient un livre de poche sur une colonne, un manuel universitaire en colonne et demie ou une revue sur deux colonnes par simple changement de configuration, sans retoucher un seul mot du texte.

:::callout{type="concept" title="Une règle intangible de la maquette"}
Tout texte destiné au lecteur vit dans les chapitres ou dans les ressources (légendes de figures et libellés SVG) ; la configuration ne renferme que de la forme et des règles. Corriger une coquille ou traduire le livre n’oblige donc jamais à toucher au design.
:::

## Étape 1 : analyse sémantique du manuscrit

:index{term="analyseur (AST)"}Lorsqu’il reçoit un chapitre, l’**analyseur** parcourt le Markdown enrichi et bâtit une liste structurée de blocs : titres assortis de leurs attributs, paragraphes contenant des segments en gras, italique ou code, conteneurs délimités (`:::callout`, `:::exercise`, `::::page`), directives (`:::toc`, `:::index`), formules mathématiques et notes de bas de page.

Il vérifie simultanément la cohérence initiale : il contrôle que chaque `:ref{id="…"}` désigne bien une ressource déclarée, relève les ancres de renvois croisés (`{#engine}`) et apparie chaque définition de note à son appel. Les anomalies repérées n’interrompent pas la composition : elles sont consignées afin que le panneau **Vérifications** vous indique la ligne exacte où les corriger.

## Étape 2 : mesurer le texte sans toucher au DOM

:index{term="mesure sans DOM"}Avant de décider où couper une ligne ou combien tiennent dans une colonne, le moteur doit connaître la largeur réelle de chaque mot. Dans un navigateur, l’approche naïve consiste à insérer le texte dans un nœud caché du DOM puis à lire ses dimensions. Cette méthode force le navigateur à recalculer styles et géométrie (*reflow*) sans cesse, bloquant l’interface pendant des centaines de millisecondes.

Postext évite totalement le DOM, comme le montre :ref{id="measurement-speed"}. À la place, il lit les métriques des glyphes directement sur un contexte canvas léger — dans le navigateur ou via une bibliothèque canvas sous Node et en CLI — et met en cache la largeur de chaque mot, syllabe et espace pour chaque combinaison de police, graisse et corps.

Mesurer par arithmétique pure sur métriques en cache est **300 à 600 fois plus rapide** qu’interroger le DOM. De plus, le moteur veille à ce que les polices soient prêtes avant de commencer : si une famille Google Fonts ou un fichier `.woff2` est encore en cours de chargement, il attend ou relance la mesure dès son arrivée afin d’éviter tout saut tardif trompeur.

## Étape 3 : coupure de lignes en WebAssembly

:index{term="WebAssembly (WASM)"}L’opération la plus gourmande en calcul est la **coupure optimale des lignes** (l’algorithme de Knuth–Plass détaillé au chapitre 4). Même si une implémentation identique en TypeScript sert de repli immédiat, le noyau tourne grâce à un module **WebAssembly compilé depuis Rust** d’à peine trente kilo-octets.

Ce module WebAssembly se compile en arrière-plan sans retarder le premier affichage et accélère la coupure des paragraphes de deux à trois fois, tout en produisant exactement les mêmes fins de ligne caractère par caractère. Chaque ligne calculée est mémorisée dans un cache indexé par son texte, sa police, sa justification et ses réglages typographiques : modifier un paragraphe ne recalcule que ce paragraphe et jamais le chapitre entier.

:::callout{type="figures" title="Le moteur en chiffres" placement="top"}
:::columns{count=3 breaks="2,4"}
**300–600× plus rapide**
Mesurer par métriques canvas et arithmétique supprime les *reflows* du DOM et permet de recomposer un chapitre entier entre deux frappes.

**7 passes en boucle**
Structure, mesure, coupure, colonnes, flottants, équilibrage et rythme vertical convergent en 5 itérations au plus.

**30 Ko en WebAssembly**
Le coupeur Knuth–Plass écrit en Rust s’exécute à vitesse native et renvoie un résultat identique bit à bit sur toute plateforme.

**4 sorties depuis 1 arbre**
Canvas, HTML, PDF/X et EPUB 3 lisent exactement les mêmes coordonnées dans l’Arbre de Document Virtuel (VDT).

**Édition incrémentale**
Retoucher un paragraphe ne recompose que son chapitre et actualise les folios suivants sans reconstruire tout le livre.

**100 % déterministe**
Aucun état caché ni dépendance à la fenêtre : les mêmes entrées produisent toujours des pages identiques.
:::
:::

## Étape 4 : sept passes et une boucle de convergence

:index{term="boucle de convergence"}Une fois les mots mesurés, la mise en page proprement dite se déroule en **sept passes enchaînées** :

1. **Structuration du contenu :** regroupe titres, paragraphes, conteneurs et renvois dans l’ordre logique du chapitre.
2. **Mesure et découpage :** coupe chaque paragraphe en lignes optimales à la justification exacte de la colonne ou du cadre.
3. **Placement en colonnes et pages :** répartit les blocs en pages et colonnes selon les marges, ouvertures et règles de parité.
4. **Placement des flottants :** dispose chaque figure, tableau, vidéo ou encadré flottant au premier emplacement libre après son appel.
5. **Résolution des contraintes :** empêche les titres isolés en pied, élimine orphelines et veuves et ancre les notes en pied de colonne.
6. **Équilibrage des colonnes :** met à niveau les colonnes voisines par de légères souplesses autour des titres et des blocs.
7. **Rythme vertical :** replace le bloc suivant exactement sur la grille de ligne de base partagée.

Ces passes interagissent en cercle : sauver un titre isolé peut pousser une figure vers la page suivante, ce qui modifie l’équilibre des colonnes. C’est pourquoi Postext encapsule ces passes dans la **boucle de convergence** illustrée par :ref{id="convergence-loop"} : il place, vérifie les conflits, applique l’ajustement le moins coûteux et recommence jusqu’à ce que rien ne bouge — ou jusqu’à cinq passes au maximum, en retenant toujours la solution au score de pénalité le plus bas.

## Ce qui se passe à chaque frappe au clavier

:index{term="Web Worker"}Lorsque vous saisissez du texte dans le Sandbox, le moteur ne jette pas tout le livre pour repartir de zéro. Il réanalyse et remesure uniquement le paragraphe modifié, recompose le chapitre actif dans un *Web Worker* afin de garder l’interface fluide à 60 images par seconde et n’actualise les folios, titres courants et index des chapitres suivants que si le nombre de pages du chapitre change.

:index{term="édition incrémentale"}Si une nouvelle touche arrive avant la fin du calcul en cours, le worker interrompt de façon coopérative la passe périmée et traite aussitôt l’état le plus récent. En outre, dans les longs chapitres, il conserve des bandes de mesure par paragraphe (`tapesKey`) et réutilise telles quelles les références d’objets des pages intactes. Même un manuel illustré de plusieurs dizaines de pages répond ainsi avec la vivacité d’un éditeur de texte brut et sans aucun scintillement.

## L’Arbre de Document Virtuel (VDT)

:index{term="carte des sources"}L’aboutissement de la chaîne est l’**Arbre de Document Virtuel** (:index{term="VDT (arbre de document virtuel)"}VDT) : une structure immuable de pages, colonnes, blocs, lignes, glyphes mesurés, figures, tableaux, ornements et coordonnées réelles exprimées en millimètres et en points. Chaque ligne conserve en outre une carte des sources pointant vers l’indice exact du Markdown d’où elle provient ; c’est grâce à elle qu’un clic sur n’importe quel mot de l’aperçu place le curseur de l’éditeur au bon endroit.

Le VDT ne sait rien du HTML, du Canvas ni du PDF. Cette neutralité garantit que tous les moteurs de rendu — de l’aperçu dans le navigateur au générateur PDF/X d’imprimerie et au livre 3D Folio — dessinent exactement le même ouvrage, sans décalage ni mauvaise surprise à l’export. Objet plat et sérialisable, il peut aussi être inspecté par des tests unitaires, mis en cache ou comparé page par page entre commits Git afin de détecter toute régression visuelle.

:::callout{type="syntax" title="Appeler le moteur depuis le code" placement="top"}
Dans toute application JavaScript ou TypeScript, quatre lignes suffisent pour composer un livre et produire un PDF identique à celui du Sandbox :

```js {title="composer.js"}
import { buildDocument } from 'postext';
import { renderPdf } from 'postext-pdf';

const vdt = await buildDocument(
  markdown,
  config,
);
const pdf = await renderPdf(vdt, config);
```
:::

## Inspecter et déboguer la composition

:index{term="débogage (check --json)"}L’un des atouts majeurs d’un arbre virtuel explicite est de pouvoir **auditer chaque décision prise par le moteur**. En lançant `postext check --json` ou en ouvrant le panneau **Vérifications** du Sandbox, Postext vous indique à la page et à la ligne près si une figure a migré, si un bloc de code déborde, si un glyphe manque ou si deux cadres se chevauchent.

Le VDT enregistre en outre les indicateurs de convergence (`converged: true`), les coûts typographiques et les plages sources dans le Markdown : vous pouvez ainsi intégrer des contrôles automatisés de mise en page dans votre dépôt et bloquer toute publication comportant un débordement ou un lien cassé.

:::callout{type="try"}
Ouvrez le panneau **Vérifications** dans le Sandbox et essayez de casser un renvoi `:ref{id="…"}` dans ce chapitre : le moteur repère aussitôt l’erreur et vous ramène à la ligne exacte en un clic.
:::

Cette transparence distingue Postext d’une boîte noire : chaque avertissement porte son numéro de page, sa catégorie et son décalage exact dans le Markdown, ce qui permet d’automatiser l’audit typographique en intégration continue comme on exécute les tests unitaires d’un programme. Si une retouche ou une traduction décale un tableau, relâche une ligne ou rompt une marge, le moteur le signale avant le départ chez l’imprimeur.

Maintenant que la chaîne est claire — Markdown, configuration, mesure sans DOM, coupure optimale et arbre virtuel —, le chapitre suivant vous donne tout le vocabulaire nécessaire pour rédiger des chapitres propres, expressifs et réutilisables sur papier, sur le web et en livre numérique, sans jamais écrire un seul millimètre à la main.

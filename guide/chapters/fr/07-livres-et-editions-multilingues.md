# Architecture du livre et éditions multilingues {#languages lead="Un livre est bien plus qu’une pile de chapitres : il exige une couverture, un sommaire automatique, des parties à l’identité chromatique propre, des titres courants et la capacité de voyager dans d’autres langues sans jamais dupliquer le design." summary="Anatomie du livre, styles de chapitre, emplacements de design, parties et couches par langue"}

Jusqu’ici, nous avons soigné le grain fin de la composition : lignes, paragraphes, colonnes, figures et notes. Mais un lecteur n’ouvre pas des fichiers épars : il tient en main un **livre** doué de rythme, de hiérarchie et de mémoire. Dans Postext, chaque chapitre réside dans son propre fichier Markdown au sein du projet, et le moteur les assemble en une séquence continue où folios, titres courants, compteurs de figures et index analytique coulent d’un bout à l’autre.

La moitié supérieure de :ref{id="book-anatomy-editions"} présente les six pièces architecturales d’un ouvrage complet : couverture, table des matières, pages de partie, ouvertures de chapitre, doubles pages courantes et index analytique. Toutes naissent de règles réutilisables dans la configuration, jamais de pages bricolées une à une dans un logiciel bureautique.

## Styles de titre, styles de chapitre et emplacements de design

:index{term="styles de titre"}Toutes les sections d’un livre ne portent pas le même habit. Une couverture n’a ni titre courant ni numéro de chapitre ; une table des matières se compose souvent sur une colonne avec un colophon en pied ; une annexe technique peut appeler un corps légèrement moindre ou trois colonnes ; l’index analytique revient à deux colonnes sans numérotation. Chaque section affirme sa voix sans briser l’unité de l’ouvrage.

Postext organise cette diversité par deux mécanismes nets :

1. **Les styles de titre (`headingStyles`).** Ajouter l’attribut `{style="contents"}` ou `{style="index"}` à un titre `#` applique un jeu complet de règles à cette section : numérotation ou non, présence au sommaire, ouverture en page paire ou impaire, lettrine (`dropCap: false`) et dessin d’ouverture ou de titre courant.
2. :index{term="styles de chapitre"}**Les styles de chapitre (`chapterStyles`).** Ils permettent de modifier le gabarit général d’un chapitre entier — passer à une colonne pour une préface ou changer de papier pour un cahier de planches — tout en héritant du reste de la maquette.

Couvertures, pages de partie, ouvertures et titres courants reposent sur des **emplacements de design** : des compositions vectorielles déclaratives de boîtes, filets, images et textes à jetons dynamiques (`{title}`, `{chapterTitle}`, `{chapterNumber}`, `{partTitle}`, `{pageNumber}` ou `{attr.lead}`). Chaque élément s’ancre à la page, au fond perdu ou à une boîte voisine — tel le bandeau supérieur de ce chapitre, qui grandit seul si un titre court sur deux lignes. Aucun mot du livre n’est gravé dans la configuration : les jetons lisent toujours le Markdown.

:index{term="maquettes réutilisables"}:::callout{type="concept" title="Une maquette réutilisable pour toute une collection" placement="top"}
Vous pouvez enregistrer la configuration visuelle d’un livre — palette, polices, styles de titres, encadrés et titres courants — comme une **maquette** autonome, l’essayer en un clic sur n’importe quel autre manuscrit ou l’appliquer en ligne de commande via `--design` pour unifier toute une collection.
:::

## Parties, palettes vivantes et sommaire autogénéré

:index{term="parties et palettes"}Les ouvrages étendus se structurent en grands ensembles grâce au conteneur `:::part` muni d’un numéro, d’un titre et d’une palette propre (par exemple `palette="band=#8f6408"`). Ce court bloc en tête du premier chapitre d’une partie déclenche deux effets puissants :

- **Il ouvre une page de partie en belle page :** avec la parité `always-odd`, le verso précédent reste d’un blanc pur pour laisser respirer l’œil et la page de partie s’ouvre à droite avec son chiffre romain, son titre et la liste des chapitres de la partie.
- **Il recolore dynamiquement tout le livre à partir de ce point :** tous les éléments liés au jeton `band` — bandeaux d’ouverture, lettrines, intertitres, folios, puces et appels de figures — adoptent aussitôt la teinte de la partie (bleu en Partie I, or en II, sarcelle en III, vermillon en IV et indigo en V) sans dupliquer un seul style.

:index{term="table des matières (:::toc)"}La **table des matières** est générée là où vous placez `:::toc`. Elle affiche chaque partie dans sa couleur, chaque chapitre avec son numéro, son titre en Fraunces, son résumé tiré de `{summary="…"}`, des points de conduite et le folio exact. En outre, `toc.groups.keepTogether: true` empêche le titre d’une partie de rester isolé en bas de page sans ses chapitres.

## Un seul livre, plusieurs langues et écritures

:index{term="éditions multilingues"}Traduire un livre mis en page de manière traditionnelle tourne souvent au casse-tête : on clone le fichier de maquette pour chaque langue et, dès qu’une marge ou un tableau change, il faut reporter la correction douze fois à la main.

:index{term="configuration par couches"}Postext supprime ce fardeau grâce à une **unique archive `.postext` multilingue** à configuration par couches, illustrée dans la moitié inférieure de :ref{id="book-anatomy-editions"} et détaillée dans le :ref{id="edition-layers"} :

- **`config` (socle commun) :** renferme la géométrie de page, la palette, les encadrés, les gabarits et toutes les règles partagées. Ajuster une marge ou une couleur de partie met immédiatement à jour toutes les langues.
- **`localized.<langue>.config` (couche légère par édition) :** ne contient que les champs propres à cette langue : code de langue (`locale`), dictionnaire de césure, familles adaptées si l’alphabet change (grec, cyrillique, arabe ou CJK), sens d’écriture et légendes ou libellés SVG traduits.
- **`chapters.<langue>` :** chaque édition dispose de son dossier de chapitres Markdown traduits. Les images sans texte, ancres de BD et zones sûres sont partagées une seule fois.

## Traduire en voyant la vraie page en direct

Passer de l’anglais au français ou à l’allemand allonge souvent un texte de 15 à 30 %. Comme chaque édition Postext recompose colonnes et flottants sur-le-champ, le traducteur voit aussitôt si un titre passe sur trois lignes, si une figure migre ou si une carte d’une page composée déborde.

Le Sandbox facilite ce travail en proposant en tête du panneau **Maquette** un sélecteur entre *Toutes les langues* (modifier le socle commun) et une langue donnée (surcharger uniquement cette édition), et permet d’ajouter une nouvelle langue depuis le menu du livre sans quitter le navigateur.

:::callout{type="try"}
Dans **Maquette › Couleurs**, cliquez sur *Couleur de partie* ou ouvrez le menu **Maquettes** et essayez en aperçu temporaire le style *Roman* ou *Revue* sur ce livre. Toute l’identité visuelle se transforme en une seconde sans altérer un mot ; abandonner l’essai restitue aussitôt la maquette d’origine.
:::

## Organiser un livre en dossiers et chapitres

Sur disque, un projet Postext suit une arborescence claire qui favorise le travail collaboratif sous Git :

- **Chapitres classés par langue :** chaque chapitre vit dans son fichier Markdown sous le dossier de la langue (`chapters/fr/`), listé dans l’ordre au sein de `preset.json`. Seul le premier fichier porte l’en-tête YAML (`title`, `subtitle`, `author`) alimentant la couverture et la planche d’imprimerie.
- :index{term="fusionner des livres (postext join)"}**Assembler un livre par parties (`postext join`) :** lorsque plusieurs auteurs ou traducteurs avancent en parallèle sur des chapitres distincts, chacun peut livrer un paquet partiel muni de `{startAt=N}` ; `postext join` insère chaque chapitre à sa place, renomme les ressources en conflit et préserve la maquette commune.
- :index{term="numérotation romaine (:::numbering)"}**Numérotation souple (`:::numbering`) :** ouvrez les pages liminaires en chiffres romains (`i, ii, iii`) et relancez la suite arabe à `1` au premier chapitre, sans perturber l’indexation réelle des pages du PDF.

## Concevoir titres courants, folios et pieds d’ouverture

:index{term="titres courants et folios"}En-têtes et pieds de page ne sont pas des textes figés répétés à la main, mais des **emplacements de design**:index{term="emplacements de design"} filtrés par parité (`parity: "even"` / `"odd"`) et par rôle de page (`pages: "body"`, `"opener"` ou `"blank"`) :

- **Sur les pages courantes :** la page paire (verso) affiche le titre du livre à gauche et la page impaire (recto) aligne le chapitre actif (`{chapterTitle}`) à droite au-dessus d’un filet fin, tandis que le folio se centre au pied dans la couleur de partie.
- **Sur les ouvertures de chapitre :** l’en-tête supérieur s’efface pour laisser respirer le bandeau d’ouverture et le folio demeure centré au pied à la même position (`pages: "opener"`).
- **Sur les pages blanches de parité :** en-tête et folio se taisent (`pages: "blank"`), laissant la page de gauche entièrement blanche et silencieuse avant chaque partie et chaque chapitre.

## Polices par écriture et solutions de repli libres

:index{term="polices de repli"}Chaque famille typographique couvre un jeu de glyphes défini. Tandis que les éditions latines de ce guide utilisent Fraunces, Lora, Bricolage Grotesque et Geist, les éditions grecque et russe basculent dans leur couche `localized` vers des familles couvrant pleinement ces alphabets, et les éditions arabe, chinoise et japonaise choisissent des caractères conçus pour leur écriture. Pour une police commerciale à licence restreinte, déclarez `redistributable: false` avec une police libre de repli (`fallback`) de chasse équivalente afin de partager vos archives sans enfreindre la licence.

## Ajouter une nouvelle langue à un livre existant

Une fois votre première édition achevée, lancer une traduction suit quatre étapes limpides :

1. **Créez l’édition dans la même archive :** dans le Sandbox choisissez *Livres › Ajouter une langue…* (ou créez `chapters/<langue>/` sur disque). Ne clonez jamais le projet et ne dupliquez jamais `config`.
2. **Traduisez chapitres et légendes :** traduisez les fichiers Markdown en gardant intacts les identifiants (`{#engine}`, `:ref{id="…"}` et `slot="…"`), et ne placez dans `localized.<langue>.resources` que les légendes, tableaux et textes alternatifs traduits.
3. **N’ajustez que ce qui diffère dans cette écriture :** si vous changez d’alphabet ou de sens (arabe, japonais), ajoutez les polices et règles de ponctuation dans `localized.<langue>.config`.
4. **Validez toutes les éditions ensemble :** lancez `postext check --locale <langue>` pour chaque édition afin de vérifier l’absence de glyphes manquants, de débordements, de renvois cassés ou de sauts indésirables. En intégrant ce contrôle automatisé dans votre dépôt Git, chaque nouvelle traduction ou révision passe exactement les mêmes exigences de qualité typographique, de contraste et d’accessibilité que l’édition d’origine avant toute exportation PDF ou EPUB finale vers vos lecteurs, vos librairies numériques ou votre imprimeur habituel.

:::callout{type="concept" title="Une retouche de maquette atteint douze langues à la fois" placement="top"}
Grâce à la configuration par couches, corriger une marge ou la taille des intertitres dans `config` actualise aussitôt toutes les éditions linguistiques sans jamais casser les spécificités d’aucun alphabet.
:::

## Comment se déclare une couche de langue

Voyez combien l’héritage par couches reste concis pour faire cohabiter anglais et arabe aux côtés du français dans un même `.postext` :

```json {title="couches.json"}
"localized": {
  "en": { "config": { "locale": "en-us" } },
  "ar": { "config": { "locale": "ar" } }
}
```

## Essayer d’autres maquettes sans risque

Depuis **Maquette › Maquettes** dans le Sandbox, prévisualisez tout style enregistré (*Roman*, *Manuel*, *Revue*) ou appliquez-le depuis le terminal avec `--design` ; s’il ne convient pas, vous annulez l’essai sans toucher au texte ni aux traductions. C’est la façon la plus sûre d’évaluer plusieurs directions artistiques pour une collection avant de valider le gabarit définitif.

Ce même principe de séparation entre fond et forme ouvre maintenant la Partie III : pages composées sur gabarits, bandes dessinées lettrées, partitions musicales et cahiers d’exercices interactifs.

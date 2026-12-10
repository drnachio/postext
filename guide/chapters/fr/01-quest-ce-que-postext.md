:::part{number="I" title="Fondements" palette="band=#2b4acb"}
1. Qu’est-ce que Postext et pourquoi existe-t-il
2. Comment pense le moteur
3. Écrire en Markdown éditorial
:::

# Qu’est-ce que Postext et pourquoi existe-t-il {#por-que lead="Pendant cinq siècles, l’imprimerie a perfectionné l’art de composer des pages lisibles ; le web, lui, est né pour afficher des interfaces fluides. Postext jette un pont entre ces deux mondes : il transforme le texte en Markdown en livres, revues et manuels avec toute la rigueur éditoriale." summary="La différence entre concevoir un site web et composer un livre, et la réponse de Postext"}

Postext est un **moteur de mise en page éditoriale open source** qui apporte au navigateur et à la ligne de commande le savoir-faire classique de la typographie. Sa promesse est simple et libératrice : vous écrivez le contenu en Markdown enrichi:index{term="Markdown enrichi"}, vous définissez l’apparence dans un objet de configuration:index{term="configuration"} et le moteur calcule la géométrie exacte de chaque page en unités réelles — millimètres et points typographiques.

À partir de ce calcul unique, Postext produit quatre sorties parfaitement cohérentes : un aperçu interactif sur canvas, une édition HTML pour la lecture web, un PDF prêt pour l’imprimerie et un livre numérique EPUB 3. Ce que vous voyez à l’écran en éditant coïncide ligne pour ligne, saut pour saut et marge pour marge avec ce que recevra l’imprimeur.

Ce manuel même en est la meilleure preuve. Personne n’a déplacé une figure à la souris ni saisi à la main les numéros de page du sommaire. Les pages de partie en cinq couleurs, les lettrines qui ouvrent chaque chapitre, les titres courants, les schémas vectoriels, la bande dessinée, la partition et les exercices interactifs sortent tous d’une seule archive ouverte `.postext`.

:::callout{type="try" placement="top"}
Ouvrez le panneau **Texte** du Sandbox, choisissez ce premier chapitre et ajoutez ou supprimez une phrase dans ce paragraphe. Observez comment la page se recompose en quelques millisecondes, comment les colonnes se rééquilibrent en pied et comment les folios du sommaire se mettent à jour sans intervention.
:::

Si vous préférez un aperçu rapide avant d’entrer dans le détail, :ref{id="postext-showreel"} résume en deux minutes le fonctionnement du moteur et ses sorties. Dans Folio 3D la vidéo se lance directement sur le papier ; en version imprimée, il suffit de scanner le QR code.

Tout ce que vous découvrirez au fil de ces pages — du roman sobre aux manuels techniques, revues, bandes dessinées ou cours interactifs — obéit toujours à la même discipline : un texte propre d’un côté, des règles typographiques déclaratives de l’autre.

## Deux métiers distincts : concevoir une interface et composer une page

:index{term="CSS et mise en page éditoriale"}Le CSS moderne est remarquable pour bâtir des applications web. Flexbox, Grid et les requêtes de conteneur permettent de créer des tableaux de bord, des formulaires et des écrans qui s’adaptent à toutes les fenêtres. Pourtant, concevoir une interface et composer un livre sont deux problèmes de nature différente, comme le résume :ref{id="web-vs-editorial"}.

Dans une interface web, la fenêtre décide : le lecteur fait défiler le contenu sans début ni fin fixes et chaque composant réagit localement à son conteneur. Dans une publication éditoriale, au contraire, **la page a des limites physiques**. Chaque feuillet possède un format fini, des marges respectant le dos et la coupe, et une suite de colonnes où texte, images et notes cohabitent en ordre.

:::callout{type="concept" title="La règle d’or de la mise en page éditoriale"}
Dans un livre, aucune décision n’est locale. Descendre une figure de trois lignes modifie l’équilibre de la colonne, déplace une note de bas de page, change le saut de page et actualise l’index analytique vingt feuillets plus loin.
:::

Dès que l’on tente de maquetter des livres, des manuels ou de longs rapports uniquement en CSS, on se heurte à des manques structurels résumés dans :ref{id="feature-comparison"} :

1. **Des colonnes équilibrées qui connaissent leur contenu.** Les colonnes CSS répartissent des lignes sans savoir qu’un titre reste seul en pied, qu’une figure flottante attend un emplacement libre ou qu’une marge de titre peut s’ajuster pour niveler les deux colonnes.
2. **La coupure de lignes sur tout le paragraphe.** Le navigateur coupe chaque ligne de façon gloutonne : il remplit la première et passe à la suivante sans regarder en arrière. Un typographe évalue tout le paragraphe pour répartir l’espace de façon homogène et éviter les lézardes.
3. **La maîtrise réelle des orphelines, veuves et lignes creuses.** Abandonner la première ou la dernière ligne d’un paragraphe lors d’un saut de colonne rompt la lecture, et laisser un mot bref isolé en fin de paragraphe (une *ligne creuse* ou *runt*) dépare la chute.
4. **Une grille de ligne de base partagée.** Dans tout ouvrage soigné, les lignes de la colonne gauche et celles de la colonne droite reposent exactement à la même hauteur, de part et d’autre de la gouttière et au recto-verso du papier.
5. **Un appareil éditorial complet.** Titres courants changeant à chaque chapitre, folios romains ou arabes, ouvertures à parité fixe, notes ancrées à leur colonne et sommaires automatiques aux folios exacts. Même si vous ajoutez un chapitre au début du livre, folios, titres courants et index se recalibrent aussitôt sans reprise manuelle.

:::callout{type="quote" placement="top"}
_La mise en page éditoriale est un problème d’équilibre global. On a doté le navigateur d’un langage brillant pour décrire des boîtes, mais jamais du moteur pour équilibrer un livre entier._
:::

## Ce qu’il résout face aux outils classiques

:index{term="InDesign (.idml)"}Il est légitime de se demander pourquoi ne pas se contenter d’un traitement de texte, d’Adobe InDesign ou de LaTeX. Chacun excelle dans son domaine, mais tous sont nés à une autre époque, hors du web moderne, comme le compare :ref{id="tools-comparison"}.

- **Les traitements de texte** facilitent la rédaction, mais leur contrôle typographique reste sommaire et la moindre variation de longueur déplace figures, tableaux et sauts de page de façon imprévisible.
- **Adobe InDesign** demeure la référence des studios de PAO, mais il demande un travail manuel page par page, repose sur des fichiers bureautiques propriétaires et ne s’intègre ni dans une application web ni facilement dans un flux de code automatisé.
- **LaTeX** offre une composition mathématique et académique admirable, mais sa syntaxe rebute les auteurs non techniciens, sa compilation vit hors du navigateur et ses modèles visuels restent ardus à personnaliser en équipe.

Postext réunit le meilleur des deux mondes : il reprend les règles éditoriales qui ont fait la grandeur de TeX et de la PAO professionnelle, mais sous la forme d’une **bibliothèque légère en JavaScript et WebAssembly** qui tourne dans le navigateur, sous Node, Bun ou depuis un unique exécutable en ligne de commande.

## Cinq siècles de métier dans un moteur moderne

Les règles qu’applique Postext ne sont pas des caprices techniques : elles codifient des siècles d’expérience de lecture. L’œil humain lit plus confortablement des lignes de 45 à 75 caractères — c’est pourquoi ce guide adopte deux colonnes plutôt que des lignes traversant les 170 millimètres de l’empagement. Un texte justifié exige aussi un gris régulier, sans fissures verticales, et une illustration doit apparaître *après* la phrase qui l’appelle, jamais avant.

Pendant des générations, les typographes appliquaient ces principes à la main à l’atelier. En 1978, Donald Knuth a transposé dans TeX la coupure optimale des paragraphes. Postext reprend ce flambeau et étend cette automatisation au livre entier : des renvois et tableaux coupés entre pages jusqu’aux bandes dessinées, partitions musicales, exercices pédagogiques et prépresse professionnelle en PDF/X.

## Comment tirer parti de ce guide et à qui il s’adresse

Ce guide suit **cinq parties progressives** pour vous permettre d’avancer à votre rythme :

- **Partie I · Fondements** explique pourquoi Postext existe, comment fonctionne sa chaîne interne et comment rédiger en Markdown enrichi. Dès la fin du chapitre 3, vous saurez écrire un ouvrage complet.
- **Partie II · Le métier typographique** remonte du petit au grand : ligne et paragraphe, grille et colonnes, figures et encadrés, puis architecture des livres multilingues.
- **Partie III · Au-delà du texte courant** présente par des exemples réels les pages composées par gabarits, la bande dessinée lettrée par le moteur, les partitions musicales et les exercices corrigibles.
- **Partie IV · De l’écran à l’imprimerie** couvre le Sandbox interactif, les sorties numériques, le prépresse professionnel, la vue 3D Folio et l’automatisation avec la CLI, Word, InDesign et les agents IA.
- **Partie V · Intégration et développement** accompagne les équipes d’ingénierie pour embarquer `postext-viewer`, interroger la géométrie UTF-16, préserver ancres et marques après révision, éditer sur page et déployer sous Node en production.

Si vous travaillez en **maison d’édition**, vous maintenez un seul original pour l’impression, le web et l’EPUB. Si vous concevez des **cours ou une documentation technique**, vous disposez de formules, code, tableaux et exercices sans lutter contre la pagination. Si vous êtes **développeur**, vous intégrez une composition éditoriale en quelques lignes de code. Et si vous êtes **maquettiste**, vous décrivez le style une seule fois pour le voir appliqué fidèlement sur des centaines de pages.

:::callout{type="note" title="Ce que Postext ne cherche pas à être"}
Postext ne remplace pas CSS pour construire des interfaces et ne se veut pas un logiciel de dessin libre où l’on déplace chaque bloc à la main. Sa force vient de la séparation nette entre le **contenu** (qui vit dans le Markdown) et la **forme** (qui vit dans la configuration), afin que chaque modification se propage sans effort dans tout l’ouvrage.
:::

## Ce dont vous avez besoin pour commencer aujourd’hui

Aucun logiciel lourd ni chaîne de compilation complexe n’est nécessaire pour composer votre premier livre. Deux portes d’entrée s’offrent à vous selon vos habitudes :

- **Dans le navigateur :** ouvrez **postext.dev**, lancez le Sandbox et éditez ce guide même ou créez un livre vierge depuis le panneau **Livres**. Tout est sauvegardé localement sur votre machine et vous exportez PDF, EPUB ou `.postext` sans créer de compte.
- **Depuis le terminal :** installez le binaire autonome `postext` (ou utilisez `npx postext-cli`) pour compiler des dossiers de chapitres Markdown en moins d’une seconde, surveiller vos modifications en direct avec `--watch` ou automatiser la génération de livres depuis Git.

De plus, tout projet commencé dans le navigateur se télécharge en archive ouverte `.postext`, se versionne sous Git dans votre éditeur favori et revient dans le Sandbox dès que vous souhaitez affiner la maquette.

## Ce que vous maîtriserez au terme de ce livre

En refermant la dernière page, vous saurez rédiger des manuscrits propres en Markdown enrichi, bâtir une géométrie de page équilibrée, piloter flottants, tableaux, pages composées, BD et exercices, et livrer des fichiers prêts pour l’écran (HTML, EPUB 3) comme pour l’imprimerie en PDF/X.

Si vous intégrez Postext dans une application ou un serveur, vous maîtriserez aussi la visionneuse, les plages UTF-16, les ancres et l’édition directe. Au chapitre suivant, nous ouvrons le capot du moteur pour suivre comment il transforme texte brut et règles déclaratives en un arbre géométrique déterministe.

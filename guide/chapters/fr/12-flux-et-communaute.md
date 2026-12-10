# Flux professionnels, automatisation et communauté {#tools lead="Le Sandbox n’est qu’une porte d’entrée. Autour du moteur gravitent un format d’archive ouvert, une ligne de commande rapide, des passerelles bidirectionnelles avec Word et InDesign, des agents d’intelligence artificielle et une communauté ouverte sous licence MIT." summary="Archive .postext, CLI, Word et InDesign, WebMCP, skill postext-port et feuille de route"}

:index{term="WebMCP"}Lorsqu’une équipe éditoriale ou un studio technique adopte Postext en production, il doit s’insérer dans le quotidien réel : gestion de versions sous Git, auteurs livrant des manuscrits sous Word, maquettistes peaufinant des finitions dans InDesign, serveurs d’intégration continue compilant un PDF à chaque *commit* et assistants IA capables de migrer des catalogues entiers sans enfreindre les règles typographiques.

## Tout un livre dans un seul fichier : `.postext`

Le cœur de tout l’écosystème est l’archive **`.postext`**:index{term="format de fichier (.postext)"}, dont :ref{id="bundle-ecosystem"} résume la structure et les passerelles. Il s’agit d’une archive ZIP ouverte, transparente et facile à inspecter, organisée en quatre pièces ordonnées :

- **`preset.json` :** le manifeste contenant métadonnées, configuration partagée, couches par langue, tableaux et liste ordonnée des chapitres, ressources et polices.
- **`chapters/<langue>/*.md` :** les chapitres en Markdown brut, idéaux pour la relecture via `git diff` et l’édition en parallèle.
- **`resources/` :** schémas SVG, photographies, images d’aperçu vidéo et masters PDF d’impression.
- **`fonts/` et `cover.md` :** polices incorporées (`.woff2`, `.ttf` ou `.otf`) et textes de quatrième de couverture et de dos qui alimentent la couverture d’imprimerie et Folio 3D.

La même archive `.postext` s’ouvre directement dans le Sandbox web, se compile en terminal, se charge par code avec `openBundle()` et se partage par courriel ou dépôt sans lien cassé ni police manquante.

## La ligne de commande (`postext`) et le mode surveillance

:index{term="ligne de commande (postext)"}Pour automatiser la fabrication ou travailler dans votre éditeur favori (VS Code, Neovim, Cursor ou Antigravity), Postext fournit un **binaire autonome multiplateforme** (`postext`, également disponible via `npx postext-cli`). Sans dépendre d’aucun navigateur installé, il exécute tout le moteur et génère images, PDF/X, EPUB 3, HTML, DOCX ou IDML en quelques secondes.

:index{term="mode surveillance (--watch)"}Le :ref{id="cli-commands"} réunit les commandes clés. Le mode **`--watch`** brille tout particulièrement : il garde moteur et polices chargés en mémoire et, dès que vous enregistrez un chapitre ou régénérez `preset.json`, il recompose le livre en moins d’une seconde et écrit les JPEG des pages suivies avec les avis de `check`, prêt pour itérer sans changer de fenêtre.

:::callout{type="syntax" title="Flux rapide depuis le terminal"}
```bash
# 1. Audite tout le livre
postext check mon-livre/ --locale fr

# 2. Compose en direct (pages 6 à 9)
postext build mon-livre/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Exporte PDF/X et EPUB 3 fluide
postext pdf mon-livre/ --pdfx -o imp.pdf
postext epub mon-livre/ --reflow -o lb.epub
```
:::

## Cohabiter avec Word (`.docx`) et InDesign (`.idml`)

Aucune maison d’édition ne bascule du jour au lendemain. Postext dialogue donc dans les deux sens avec les formats dominants du secteur :

- :index{term="Word (.docx)"}**Microsoft Word (`.docx`) :** importe les manuscrits en préservant titres, emphases, notes de bas de page, listes, images et tableaux sans perdre la structure sémantique. En sens inverse, `postext docx` produit un fichier Word muni de vrais styles propres afin qu’un correcteur travaille en suivi des modifications avant réintégration au projet.
- :index{term="InDesign (.idml)"}**Adobe InDesign (`.idml`) :** `postext idml` exporte le livre complet avec maquettes, grilles, styles de paragraphe et caractère, blocs chaînés, images et polices — en gardant exactement les fins de ligne de Postext (`--lines keep`) ou en laissant recomposer InDesign (`--lines reflow`). En sens inverse, `postext import-idml` analyse un paquet InDesign et dresse un inventaire fidèle des styles, articles, tons directs et ressources pour préparer une migration propre sans blocs manuels.

Ce pont bidirectionnel évite un choix binaire : votre équipe rédige et relit en Markdown ou Word, compose automatiquement avec Postext et n’ouvre l’`.idml` en studio que si un client demande une retouche ponctuelle.

## Agents IA : WebMCP et le skill `postext-port`

:index{term="skill postext-port"}Postext a été pensé dès l’origine pour collaborer avec des agents d’intelligence artificielle selon deux approches complémentaires :

1. **WebMCP dans le Sandbox :** ouvert dans un navigateur compatible, l’éditeur expose des outils structurés permettant à un assistant d’inspecter les chapitres, corriger les avis de Vérifications, ajuster la maquette ou contrôler les pages composées en direct, avec historique d’annulation et confirmation avant toute action destructive.
2. **Le skill `postext-port` :** un ensemble ouvert de guides, scripts de mesure et vérificateurs automatiques (`lint_project.py`, `composed_check.py`, `port_audit.py`) apprenant à tout agent à convertir un PDF, un fichier Word ou un paquet InDesign en projet Postext propre, en contrôlant chaque page rendue face à l’original et en vérifiant qu’aucun texte ne s’égare dans la configuration. La :ref{id="skill-tutorial"} illustre ce flux sur un vrai livre.

## Feuille de route, valeurs et licence libre

Postext progresse en quatre grandes phases résumées dans le :ref{id="development-phases"}. Le noyau de composition, le format enrichi, le multilingue sur cinq écritures, les pages composées, la BD, les partitions, les exercices, le prépresse PDF/X et Folio 3D tournent déjà en production. La suite — notes marginales synchronisées, habillage de part et d’autre d’une figure centrale et édition collaborative — se conçoit et se discute librement sur **github.com/drnachio/postext**.

Le projet obéit à trois principes simples : **fidélité au métier typographique** avant les raccourcis faciles, **lisibilité du format et du code** pour que tout ouvrage reste ouvrable dans vingt ans, et **ouverture totale sous licence MIT** autorisant librement usage, adaptation et intégration dans des projets personnels, maisons d’édition commerciales ou plateformes éducatives. Pour contribuer, ouvrez une *issue* avec un cas typographique exigeant, partagez une maquette ou enrichissez ce guide.

## Votre feuille de route pour créer votre premier livre aujourd’hui

Pour passer de la lecture à la pratique en moins de dix minutes, suivez ce parcours éprouvé :

1. **Ouvrez le Sandbox sur postext.dev** et créez un projet vierge ou partez de ce guide pour expérimenter sans risque (vous pouvez toujours restaurer l’original).
2. **Choisissez une maquette de base** (*Roman*, *Manuel* ou *Revue*) et réglez trois constantes clés : format de page, nombre de colonnes et palette de deux ou trois couleurs.
3. **Écrivez ou importez un premier chapitre** en Markdown enrichi (ou glissez un `.docx` existant) avec titres hiérarchisés, figure appelée par `:ref` et encadré `:::callout`.
4. **Inspectez tout l’ouvrage dans Canvas et Folio 3D :** vérifiez chaque double page en regard, apurez **Vérifications** jusqu’à zéro avis et contrôlez contraste et résolution.
5. **Exportez et archivez votre `.postext` :** téléchargez votre PDF d’imprimerie, votre EPUB 3 et l’archive ouverte `.postext` pour la versionner sous Git ou la partager avec votre équipe.

## Où la communauté apporte le plus de valeur

Postext grandit grâce à des profils variés, et nul besoin de coder pour participer :

- **Typographes et maquettistes :** en partageant les conventions d’autres langues, des tests sur livres réels, des modèles de collection et des pistes pour affiner l’équilibrage des pages et tableaux.
- **Éditeurs et enseignants :** en documentant les besoins concrets des manuels scolaires, BD, partitions et cours SCORM, ou en relisant les traductions de l’interface et de la documentation.
- **Développeurs :** en traitant des *issues* marquées `good first issue`, en perfectionnant les passerelles Word/InDesign, en ajoutant des tests de régression visuelle ou en bâtissant des intégrations web.

Chaque contribution compte, car la typographie vit dans les cas réels : un signe de ponctuation, une nouvelle langue ou une collection exigeante révèle toujours des progrès utiles à toute la communauté. Même un court extrait reproduisant un cas limite dans une *issue* renforce la suite de tests visuels pour des milliers de livres. Vous pouvez aussi partager une palette, signaler une règle orthotypographique régionale, documenter un gabarit ou proposer un exemple concret pour enrichir ce manuel au fil des versions.

:::callout{type="concept" title="Un format pensé pour durer des décennies"}
Un livre Postext se compose de texte brut lisible par l’humain, de JSON ouvert et d’images standards dans un ZIP sans chiffrement ni verrou propriétaire. Quoi qu’il advienne des logiciels dans vingt ans, vos livres vous appartiendront toujours : vous pourrez les ouvrir, les lire, les suivre dans Git et les recomposer librement sans dépendre d’aucun éditeur tiers.
:::

## Ressources officielles pour aller plus loin

- **Documentation et livre de recettes :** **postext.dev/fr/docs** rassemble la référence complète de configuration, les pages composées, le CJK/arabe, les guides d’intégration et des dizaines de recettes prêtes à copier.
- **Dépôt et téléchargements :** sur **github.com/drnachio/postext**, vous trouverez le code source MIT, les binaires CLI, les notes de version et les discussions communautaires.
- **Modèles de démonstration :** dans le panneau **Livres** du Sandbox, ouvrez romans classiques, manuels scientifiques, revues, BD et ouvrages en arabe, chinois et japonais pour étudier leur configuration réelle et reprendre toute technique dans vos projets.
- :index{term="guides de migration"}**Guides de migration :** `postext import-idml` et le skill `postext-port` fournissent des exemples commentés pas à pas pour porter des collections existantes sans trahir leur identité éditoriale.

Vous tenez maintenant toutes les cartes pour écrire, maquetter, vérifier et publier votre premier livre avec exigence éditoriale. Ouvrez le Sandbox, importez un manuscrit existant ou lancez un chapitre vierge et laissez le moteur composer aussitôt votre première double page.

Et si vous souhaitez aller plus loin pour intégrer des pages vivantes, des annotations résistantes aux révisions ou l’édition directe dans votre propre application web ou serveur, la Partie V détaille toute l’API d’intégration, la visionneuse `postext-viewer`, la géométrie UTF-16, l’exécution sous Node avec Skia et le déploiement en production avec de vraies garanties de performance, de mémoire et de sécurité.

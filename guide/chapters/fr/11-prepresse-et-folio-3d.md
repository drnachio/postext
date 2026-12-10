# Prépresse, finitions et livre en 3D {#press lead="Un imprimeur pose de tout autres questions qu’un écran : la résolution des images suffit-elle, le noir du texte passe-t-il sur une seule plaque, y a-t-il des encres métalliques ou des découpes et quelle est l’épaisseur réelle du dos ? Postext répond à tout et vous fait tenir le livre en 3D avant d’imprimer une feuille." summary="Vérifications, contraste, CMYK/ICC, tons directs, découpes, couverture, PDF/X et Folio 3D"}

:index{term="tons directs (PANTONE)"}Entre un fichier séduisant sur moniteur et une feuille prête à rouler sous presse s’interposent des détails techniques décisifs. Un texte noir séparé sur quatre encres (CMYK) bave au moindre décalage de repérage ; une photo à 90 points par pouce flatte l’écran mais empâte le papier couché ; un bandeau sans fond perdu laisse un filet blanc disgracieux au massicot. Postext intègre tous les contrôles et outils de **prépresse professionnel** directement dans le moteur et dans le Sandbox.

Ce chapitre parcourt cette dernière étape vers l’atelier : des audits automatiques d’intégrité et de contraste à la conversion colorimétrique par profils ICC, aux tons directs métalliques, aux découpes, au calcul automatique du dos et à l’examen physique de l’exemplaire dans Folio 3D.

## Vérifications continues, contraste et preflight

:index{term="Vérifications et preflight"}Pendant que vous éditez, le panneau **Vérifications** (et la commande `postext check` au terminal) ausculte tout le livre en arrière-plan selon trois familles de contrôles :

- **Intégrité et mise en page :** repère les renvois `:ref` cassés, les polices dépourvues d’un caractère du texte, les débordements de cadres sur pages composées, les sauts de niveau dans les titres, les lignes trop lâches et tout texte éditorial égaré dans la configuration.
- :index{term="contraste WCAG"}**Accessibilité et contraste WCAG :** calcule le rapport de contraste de chaque paire texte/fond — corps, intertitres, encadrés, tableaux et code —, distingue les seuils AA et AAA pour les petits corps et alerte si un filet mince sur fond teinté compromet la lisibilité.
- **Preflight d’imprimerie :** avant l’export PDF final, vérifie que toutes les photographies atteignent la résolution minimale à taille imprimée (300 ppp par défaut ; alerte sous 150 ppp), qu’aucune image ne reste en RGB pour une cible CMYK, que les fonds perdus dépassent d’au moins 3 millimètres le format fini et qu’aucun filet capillaire n’est trop fin pour la plaque.

## Couleur CMYK, tons directs et finitions spéciales

:index{term="noir pur (K100)"}:index{term="PDF!PDF/X-1a et PDF/X-4"}:index{term="couleur CMYK et profils ICC"}Les couleurs créées à l’écran s’expriment en RGB, mais une presse offset ou numérique dépose des encres physiques. Postext convertit l’ouvrage à l’aide de véritables **profils ICC** (*FOGRA39* en Europe ou *SWOP* en Amérique du Nord), préserve le **noir pur (`K = 100 %`)** en surimpression contrôlée pour le texte courant afin d’éviter tout halo, et génère des fichiers conformes aux normes **PDF/X-1a** et **PDF/X-4** prêts pour l’atelier.

Au-delà de la quadrichromie, la palette gère les **tons directs** (*spot inks*, comme les nuanciers Pantone) et les **finitions spéciales** :

- **Encres métalliques et dorure (*foil*) :** dans ce guide, l’or (`#d8a21b`) est déclaré en `PANTONE 871 C` à finition métallique. À l’écran, il paraît jaune ocre net ; dans le PDF/X, il voyage sur sa propre plaque `Separation`, et dans Folio 3D il capte la lumière comme une vraie dorure lorsqu’on incline le livre.
- :index{term="vernis sélectif"}**Vernis sélectif (brillant, satiné ou mat), encre blanche sur papiers sombres et encres fluo :** déclarés dans la palette ou sur la couverture, ils s’inspectent plaque par plaque dans la vue des séparations du Sandbox, y compris pour l’impression économique en **bichromie** (noir plus une seule encre d’accompagnement).

## Découpes et planche complète de couverture

Certains ouvrages — albums jeunesse, catalogues d’architecture, éditions de design — ajourent physiquement le papier par une **découpe**:index{term="découpes"}. Dans Postext, les formes de découpe vivent dans `dieCuts.shapes` et le chapitre se contente de les nommer avec `:::diecut{die="fenetre"}`. Comme l’illustre :ref{id="die-cut"}, le moteur fait contourner la fenêtre par le texte, inverse l’ouverture en miroir au verso du feuillet, ajoute la plaque technique `CutContour` au PDF d’imprimerie et montre dans Folio 3D le vide traversant autant de feuilles que prévu.

:index{term="couverture et dos automatique"}Pour le façonnage, le module de **couverture d’imprimerie** (`production` + `cover` + `cover.md`) compose la planche à plat complète illustrée par :ref{id="print-cover-imposition"} : quatrième de couverture, rabats, traits de pliage, fond perdu, vernis et **dos calculé automatiquement** d’après le nombre exact de pages et l’épaisseur réelle du papier choisi. Changer de papier ou ajouter vingt pages recalcule seul la largeur du dos et le centrage de son titre, et vous pouvez maintenir plusieurs façonnages (par exemple *Broché* et *Relié*) portant chacun son ISBN, son code-barres et sa fiche technique dans le même projet.

## Le livre comme objet physique : la vue Folio 3D

Une mise en page est une suite de plans en deux dimensions, mais un livre achevé est un objet tridimensionnel doté de poids, de grain et de lumière. La vue **Folio 3D**:index{term="Folio 3D"} (`postext-folio`) — bâtie sur WebGL2 — reprend les pages exactes que vous venez de composer et les façonne sur une table virtuelle en temps réel.

:index{term="Folio 3D!loupe"}:index{term="papiers physiques (Folio)"}Dans Folio, vous tournez les pages une à une par le coin, observez la courbure réelle des feuillets près du dos, activez la loupe compte-fils pour inspecter un caractère ou un microtexte, lancez une vidéo sur le papier même et vérifiez qu’un visuel franchit proprement le pli central. Le :ref{id="paper-stocks"} résume les **sept papiers physiques** simulés par Folio — du papier Bible 40 g/m² au carton rigide 1250 g/m² — : chacun modifie opacité, brillance de surface et épaisseur réelle du bloc-livre.

:index{term="cahiers (:::paper)"}Vous choisissez aussi parmi cinq reliures — broché dos carré collé (*perfect*), relié cartonné à dos plat ou rond, spirale, piqûre à cheval ou tout-carton —, intercalez des cahiers dans un autre papier grâce à `:::paper{…}` (un cahier photo sur couché brillant au cœur d’un roman sur bouffant ivoire) et réglez la table et l’éclairage de studio pour voir réagir vernis et encres métalliques sous la lumière.

:::callout{type="try"}
Cliquez sur l’onglet **Folio 3D** en haut du Sandbox. Saisissez un coin pour tourner les pages, inclinez l’ouvrage au bouton droit et observez le reflet métallique de l’or `PANTONE 871 C` sur la couverture et les filets de ce guide. Ouvrez ensuite **Maquette › Folio** et passez le papier sur *Bouffant ivoire* pour voir aussitôt changer l’épaisseur du dos, l’opacité et le grain visuel du volume.
:::

## Liste de contrôle avant d’envoyer un PDF/X à l’imprimeur

Au moment de livrer le fichier définitif à l’atelier, vérifiez ces cinq points dans **Exporter › Préparation impression** ou avec `postext pdf --pdfx` :

1. **Profil colorimétrique et mode de conversion :** sélectionnez le profil ICC demandé par votre imprimeur (*FOGRA39* pour couché européen, *PSO Uncoated* pour non couché ou *GRACoL* en Amérique) et vérifiez que le taux d’encrage maximal (*TAC*) reste dans la limite admise.
2. **Fond perdu et traits de coupe :** activez `page.cutLines` et contrôlez que pages de partie, couvertures, bandeaux d’ouverture et planches plein bord débordent de 3 mm au-delà du format fini.
3. **Noir pur sur le texte courant :** vérifiez dans le tableau des encres que le texte principal ne sort que sur la plaque `K` en surimpression, sans noir quadrichromique.
4. **Séparations des tons directs et vernis :** ouvrez l’inspecteur de plaques du Sandbox et activez ou masquez chaque plaque (C, M, Y, K et `PANTONE 871 C`) pour confirmer que seuls les éléments voulus passent sur l’encre spéciale.
5. **Planche de couverture et épaisseur réelle :** exportez la couverture par `postext cover` après avoir fixé le vrai papier dans `folio.paper` afin que la largeur du dos corresponde au dixième de millimètre près au façonnage final.

## Déclarer encres métalliques et vernis dans la configuration

Dans Postext, un ton direct à finition spéciale se déclare directement dans la palette du livre ; tout élément relié à ce jeton hérite aussitôt de la plaque dans le PDF/X et de l’éclat physique dans Folio 3D :

:::callout{type="syntax" title="Ton direct métallique dans la palette"}
```json
{
  "id": "gilt",
  "value": {
    "hex": "#d8a21b",
    "model": "spot",
    "spot": {
      "name": "PANTONE 871 C",
      "cmyk": { "c": 15, "m": 38,
                "y": 100, "k": 3 },
      "finish": { "kind": "metallic" }
    }
  }
}
```
:::

## Intercaler des papiers et intégrer Folio 3D par code

Pour insérer un cahier photographique ou des pages de garde sur un autre papier dans le même livre, entourez ce passage de `:::paper` avec le type et le grammage voulus (par exemple `coatedGloss` 170 g/m²) : dans Folio 3D, brillance et épaisseur basculent exactement sur ces feuillets. Et pour offrir un aperçu 3D interactif dans votre librairie ou catalogue en ligne, le paquet autonome `postext-folio` monte n’importe quelle archive `.postext` en quelques lignes de JavaScript sur WebGL2.

:::callout{type="concept" title="PDF/X-1a ou PDF/X-4 pour votre imprimeur ?" placement="top"}
Choisissez **PDF/X-4** dès que l’imprimeur travaille sur un flux moderne : il préserve transparences natives, calques et couleurs à profil ICC incorporé. Ne recourez à **PDF/X-1a** que si un atelier exige des transparences aplaties et une quadrichromie CMYK stricte ; Postext produit les deux normes sans toucher au livre.
:::

## Épreuvage écran (*soft-proofing*) et reliures 3D

:index{term="épreuvage écran (soft-proofing)"}Le Sandbox propose un **épreuvage écran** partagé entre Canvas et Folio 3D qui simule le blanc du papier, le noir réel sur support non couché et le gamut du profil ICC choisi, tout en permettant d’isoler chaque plaque (C, M, Y, K et tons directs) avant l’impression.

:index{term="Folio 3D!reliures"}Folio 3D reproduit cinq façonnages réels selon `production` et `folio` : **broché dos carré collé**, **relié cartonné** (dos plat ou rond), **piqûre à cheval**, **spirale** et **tout-carton**, révélant immédiatement comment réagissent vernis brillant et or métallique lorsque la lumière tourne.

Avant de valider le bon à tirer définitif, vérifiez aussi l’ouverture près du dos, contrôlez à la loupe intégrée la lisibilité à l’échelle 1:1 des légendes et microtextes et téléchargez le PDF de couverture muni des traits de pliage calculés pour le relieur.

### Clôture et archivage du fichier d’impression

Avant de confirmer le tirage à l’atelier, exécutez **Vérifications** avec le profil de preflight actif jusqu’à obtenir zéro alerte, puis contrôlez un ultime aperçu de séparation des plaques pour confirmer la présence du noir pur et de chaque ton direct. Archivez enfin aux côtés du PDF/X définitif et de la planche de couverture le paquet `.postext` complet avec ses polices et ressources : toute réimpression, réédition corrigée ou traduction future reproduira exactement le même exemplaire au millimètre près.

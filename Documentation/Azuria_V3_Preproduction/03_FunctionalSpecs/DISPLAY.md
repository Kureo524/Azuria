# Commande Display

## Composition validée
Après exécution, deux panneaux flottants centrés ensemble, indépendants du cadre, beaucoup de wallpaper autour. Pas de titre Display extérieur, pas de pavé d'instructions en bas. Le viewport à gauche est environ 70 % de la largeur de l'ensemble, inspecteur droit ~28 %, gap constant. Le dernier layout neutre faisait ~60 % de largeur et 53 % de hauteur, Kureo524 souhaite +5 à +10 % en termes de taille. Point de départ proposé : ~65 % de largeur et ~57 % de hauteur, adaptation à DPI et nombre de réglages. Conserver une hauteur commune et un environnement dégagé.
- Gauche : espace spatial façon éditeur Blueprint. Grille très discrète, écrans proportionnels en coordonnées de disposition logiques de Windows (la mise à l'échelle doit être correctement traitée). Numéro, résolution et indication écran principal ; petit gap visuel même si contact logique.
- Droite : inspecteur vertical compact, labels et dropdowns bien espacés. Titre écran sélectionné, résolution, fréquence, mise à l'échelle, orientation, écran principal. Ne pas inventer des modes non supportés. Si un paramètre n'est pas modifiable via une API fiable, ouvrir la page Windows pertinente et l'expliquer.
- Panneaux mates/effet de bord extrêmement léger. Les effets à l'intérieur des écrans ou une texture RGB sont proscrits.

## Interaction
- Sélection directe en cliquant la représentation. Glisser les écrans pour réorganiser. Magnétisme bords/alignement. Si l'écran est tiré loin de la topologie, une position valide par contact est recherchée et visualisée au relâchement. Permettre l'exploration temporaire, retour dernière position valide si aucun raccord possible. Aucun chevauchement logique invalide. Les écarts visuels restent symboliques.
- Molette : zoom centré curseur. Bouton milieu maintenu : pan. Double-clic : centrer écran. Bouton dédié recadrer tous les écrans (obligatoire), raccourci F proposé. Zoom +/− facultatifs. Identifier les écrans physiques par numéros.
- L'espace navigable n'est pas limité par la taille du panneau. Adapter le framing à un grand nombre d'écrans, p. ex. 6 ou plus.
- Manipulations constituent un brouillon ; appliquer au moment explicite approprié, sans appliquer des changements matériels en continu au drag. Pour modes susceptibles de perdre l'image, test de rollback automatique (proposition : confirmation 15 s, sinon retour config précédente). Snapshot stable même après crash, watchdog indépendant si utile.
- Chercher compatibilité SetDisplayConfig/QueryDisplayConfig, modes supportés et ID écran stable. Éviter les APIs DPI non documentées comme fondation, utiliser settings natifs si nécessaire.
- Hotplug pendant édition : réactualiser, annuler mode en attente si topologie obsolète, ne pas restaurer une config incompatible.

## Tests
1/2/3/6 écrans simulés + physiques disponibles, 16:9 / 16:10 / portrait, DPI différents, positions négatives, recadrage après pan lointain, magnétisme précis, modes invalides, rollback après refus/délai/crash. Le panneau ne s'ouvre que sur l'écran d'interaction.

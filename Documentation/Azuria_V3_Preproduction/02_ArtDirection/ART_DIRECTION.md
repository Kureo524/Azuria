# Bible graphique — direction Azuria

## Identité validée

Le nom Azuria et le logo A « Noyau » sont validés. Voir [le crop exact de la planche validée](../06_References/Branding/01_Noyau_reference.png). L'élaboration du SVG (proportions et tracés fidèles), de l'icône simplifiée et de la version terminal reste à faire. Ne pas redessiner le logo officiel pour l'adapter à l'ASCII. Ne pas employer les variantes B–F. Le fichier du premier emblème est un contexte visuel secondaire.

## Inspirations

- Omniscient Reader's Viewpoint / Le Lecteur omniscient, The World After the Fall : références principales de tonalité, atmosphère froide, sensations de précision, mystère et petites touches de lumière.
- Evangelion, BLAME!, Akira : nuances de langage graphique industriel et d'architecture austère, impression de Tokyo désaffecté. Berserk est une référence secondaire exploratoire.
- Caelestia : référence d'ergonomie, densité, morphing de surfaces et agencement des informations, notamment du côté gauche. Pas de reproduction exacte de l'identité.
- Les exemples de mangas et de logiciels sont des inspirations, sans transfert d'illustrations, de marques ou d'assets. Créer des références originales et documenter les droits si un asset tiers est retenu.

## Règles de composition

1. Préserver le bureau. Une fenêtre d'outil peut flotter avec beaucoup de wallpaper autour. Pas d'extension systématique jusqu'aux limites de l'écran.
2. Cadre périphérique fin, indépendant. Les applications et les panneaux ne créent pas un réseau de séparateurs. Entre fenêtres, c'est le fond d'écran. Entre fenêtres et cadre également.
3. Une surface est justifiée par sa fonction. Favoriser les listes continues et les surfaces mates. Les slots apparaissent au survol ou à la sélection. La galerie Wallpaper n'a aucun conteneur.
4. La liberté dans la composition cohabite avec une grille locale stricte. Marges, padding, alignements optiques, interlignes, zones cliquables et équilibre des blancs sont contrôlés.
5. Les formes sont simples, reconnaissables, nettes et adoucies. Employer une géométrie inhabituelle seulement lorsqu'elle a un rôle (galerie oblique, panneaux concaves).
6. Les raccords périphériques continus évoquent un même matériau qui s'étire. Les panneaux indépendants comme Display et les actions contextuelles restent séparés.
7. Afficher l'information dont l'utilisateur a besoin. Révéler les détails avec tooltips, survol et actions contextuelles.

## Couleurs et matières

Palette sombre par défaut, gris bleutés désaturés et surfaces mat minéral. Accent acier bleuté, iris et brume en touches. Clair et autres presets à terme. Couleurs exactes du DS-01 à comparer et mesurer. Les rendus violets précédents peuvent illustrer un mouvement ou un matériau, mais ne fixent pas les teintes.

- Mat : contrôles et inspecteurs.
- Translucide : panneaux de navigation si bénéfique.
- Verre dépoli : terminal et fenêtres système propres à Azuria. Flou de fond visible, texte net et contraste stable. Les applications externes ne doivent pas toutes être rendues translucides.
- Lumière : reflet local extrêmement discret sur une portion de contour, sans éclairage artificiel du contenu.
- Pas de synthwave/RGB, gros glow, halos, gradients agressifs, reflets irréalistes, UI surchargée, décorations sans fonction, titres flottants géants, grille de cartes superflues.
- Effets de sonorisation : petits sons facultatifs et subtils, réglables et désactivables. Pas de bruit à chaque déplacement de souris.

## Processus de création

Composition neutre à l'échelle du viewport, test des états et alignements, puis matière et couleur. Vérification à 100 % et plusieurs DPI, sous fonds lumineux et sombres. Une génération peut être utile pour l'intention, mais ses défauts ne sont jamais des instructions. Les mocks de composition du ZIP ont été reconstruits à partir des états validés pour les rendre lisibles et exploitables. Ils ne constituent pas une nouvelle validation artistique au pixel près.

Génération d'assets pour éléments originaux si nécessaire. Contrôles UI et icônes de base vectoriels et paramétrables autant que possible. Veille UI/UX puis comparaison visuelle et critique par Codex. Utiliser des polices et packs d'icônes avec licence et attribution documentées. Maintenir une banque partagée de composants, états, variantes et tokens.

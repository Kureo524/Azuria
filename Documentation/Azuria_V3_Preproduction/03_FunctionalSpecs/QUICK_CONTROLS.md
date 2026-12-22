# Réglages rapides — droite

Référence validée : [Itération 06](../06_References/QuickControls/01_Iteration06.png). La couleur violette et le wallpaper du rendu sont illustratifs. Le contrôle final est étroit, centré en hauteur, et ne doit pas devenir un vaste panneau de réglages.

- Deux sliders verticaux empilés, volume en haut et luminosité en bas.
- Symétrie axiale : icône audio en haut, luminosité en bas, augmentation vers le centre dans les deux cas. En haut, tirer vers le bas augmente le volume. En bas, tirer vers le haut augmente la luminosité.
- Un petit + central est facultatif, avec petite animation de rotation lors d'une interaction si elle est réellement agréable. Il ne doit pas être un bouton ambigu. Le sens de diminution est opposé au centre.
- Remplissage continu simple, segments audio en ligne si variante utile mais pas de gros cadran circulaire. Le spectre/level meter envisagé reste optionnel et léger, distinct de la valeur volume.
- Valeurs claires au survol/drag, clavier et accessibilité ; mute et états indisponibles explicites. Synchroniser les réglages natifs et les changements externes sans boucle d'animation.
- Le panneau pousse organiquement depuis le cadre droit, sans réserver d'espace ni redimensionner les autres fenêtres.
- Le volume change l'endpoint approprié, le contrôle de luminosité vise l'écran actif et peut être indisponible sur un moniteur externe ; ne pas simuler un réglage par voile sombre. Examiner WMI/monitor controls/DDC-CI selon appui réel, pilote et écran.
- Réseau, notifications, autres réglages ne doivent pas encombrer ce petit panneau. D'autres panneaux y donnent accès.

Le mock de composition joint précise les directions des jauges. Les valeurs et dimensions sont des exemples.

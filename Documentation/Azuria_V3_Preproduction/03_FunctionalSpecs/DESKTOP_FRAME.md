# Bureau, cadre et panneaux

## États de repos et de travail (validés)
- Un cadre périphérique indépendant par moniteur, angles ronds, fin et discret. Aucun nom, clock, pseudo, barre supérieure ou latérale permanente. Aucune taskbar Windows visible en session Azuria normale.
- Le cadre conserve la résolution logique du moniteur ; pas de bande système épaisse réservant une zone permanente. La marge de tiling est interne. Une fenêtre tilée ne touche ni le cadre ni sa voisine. Le wallpaper est continu dans les interstices. Aucun rail entre fenêtres.
- Affichage compact déclenché par zones de survol des bords, par clic ou raccourci accessible. Les zones ne couvrent pas nécessairement tout le bord ; par exemple gauche médiane et bas gauche distincts. Zones et délai anti-ouverture accidentelle à calibrer. Le contenu se déploie au-dessus des applications sans les redimensionner. Raccord continu et concave avec le cadre.
- Plusieurs panneaux compatibles peuvent être visibles à la fois sur un moniteur ; ouvrir un panneau sur un moniteur ne doit pas l'ouvrir sur les autres. Le launcher se ferme à l'exécution d'une commande et le module spécialisé prend son relais.
- Mode fenêtre maximisée respectant l'intention « prend tout l'écran » : absence de gap, arrondis supprimés et cadre masqué tant que le mode est actif. Distinguer une fenêtre unique tilée (gap maintenu) d'une maximisation ou d'un fullscreen explicite.
- Gaming/fullscreen : voir GAMING_AND_SYSTEM.md.

## Placement des informations
Gauche : zone principale d'état et navigation, horloge/date, Wi-Fi/réseau, fenêtres actives et gestion des espaces quand disponible, accès utiles de session. L'ergonomie et la densité de Caelestia sont la référence. Le détail du layout gauche, date/calendrier/profil et centre des notifications doit encore être conçu, car aucune maquette finale n'en a été approuvée. Droite : mini panneau strictement volume et luminosité (voir QUICK_CONTROLS.md). Haut droite : notifications ponctuelles et historique, sans barre permanente. Bas : launcher et commandes. Les détails de l'implantation des zones actives restent proposés.

## Critères d'acceptation
Écran unique puis plusieurs écrans avec DPI et orientations hétérogènes, déplacement d'une fenêtre entre écrans, ajout/retrait, bords internes, coins et plein écran. À repos, capture du bureau sans panneau, sans topbar et sans taskbar. Les panneaux ne capturent pas les clics dans les zones transparentes. Le focus est conservé ou restauré selon contexte. Échap ferme le panneau pertinent sans détruire le layout. Le shell reste récupérable via un raccourci de secours distinct et une sortie native.

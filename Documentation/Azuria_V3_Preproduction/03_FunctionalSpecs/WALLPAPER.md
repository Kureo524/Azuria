# Commande Wallpaper

## Composition validée
Galerie autonome sans conteneur visible, centrée horizontalement dans la zone basse du bureau. Pas de recherche résiduelle, barre Windows, boutons mastodontes ou titre décoratif. Miniatures en parallélogrammes 2D arrondis légèrement, même inclinaison, même hauteur, même gap. La miniature active prend la largeur principale, voisines réduites, angles et interstices constants. Pas de perspective 3D ni éclat lumineux. Nom du fichier sélectionné en dessous ; indications de navigation, index et Entrée/Échap discrets. Assurer contraste avec le wallpaper (texte adaptatif + ombre légère éventuelle), aucune bande opaque systématique.

## Interaction
- `>wallpaper` + Entrée ouvre la galerie, ferme le launcher.
- Bibliothèque locale dans Images/Wallpapers proposée par défaut, respecter Known Folders et configuration utilisateur. Nombre de wallpapers sans limite arbitraire ; ~7 visibles à une taille donnée. Parcours par molette horizontale/logique, flèches et navigation souris. Buffer/virtualisation des miniatures.
- Hover stable 180 ms proposé : l'élément prévisualisé se recentre, sa largeur augmente tandis que l'ancien se réduit, les autres se redistribuent (rotation de l'ordre visuel sans collision). Le vrai bureau de l'écran concerné montre le wallpaper en fondu (~300 ms). Pas de mise en file des transitions, tout nouveau choix annule/retargete l'ancien.
- Un clic applique définitivement le fond et ferme. Entrée confirme le wallpaper prévisualisé. La prévisualisation est temporaire, jamais une écriture répétée des paramètres Windows pour chaque hover.
- Échap / clic extérieur restaure le wallpaper initial et ferme. Win restaure le wallpaper initial, ferme puis ouvre le launcher. Crash, suspension ou déconnexion d'écran : état durable précédent intact.
- Tester l'ouverture de la galerie avec des apps en plein viewport pour que le fond soit réellement visible ; proposition de mode preview qui masque temporairement les fenêtres concernées et les rétablit à fermeture, à valider avec Kureo524 après prototype. Pas de perte de focus/drag.
- Par écran : cibler explicitement le moniteur où on a ouvert le module ; option tous écrans plus tard. DPI, orientation, orientation du crop/fit et grands fichiers.
- Charger les images à la taille utile, ne pas charger en mémoire toute la bibliothèque pleine résolution. Cache borné, annulation I/O, formats supportés et erreurs gérées.

## Critères d'acceptation
Plus de 7/50/500 fichiers, scroll rapide, hover traversant sans spam, sélection clavier/souris, fond initial restauré à chaque sortie non confirmée, redémarrage après crash, et absence de géométrie hors viewport. Vérifier l'ordre, les gaps et les contours pendant les transitions. Les reflets et losanges décoratifs du rendu validé sont à retirer.

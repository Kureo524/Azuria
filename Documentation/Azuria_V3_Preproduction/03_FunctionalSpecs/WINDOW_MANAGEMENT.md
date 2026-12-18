# Gestionnaire de fenêtres et Overview

## Tiling dynamique (validé)
- Par défaut, les fenêtres principales normales sont gérées par subdivision dynamique, pas par modèles de layout statiques. Quand une fenêtre arrive, elle subdivise une région existante ; choix par focus/direction et équilibrage cohérents. Proposition : arbre de splits binaires, avec axe et ratio persistés en mémoire pour la session.
- 1 fenêtre : occupe le viewport utile avec marges. 2 fenêtres : partage égal initial (axe choisi selon forme ou règle configurable). 3+ : split dans la région cible. Exemple validé : prendre la fenêtre bas droite et la déposer sur la partie haute de la grande fenêtre gauche ; les deux fenêtres de gauche deviennent haut/bas, la fenêtre restante droite prend toute la hauteur. Prévisualiser le drop avant de changer.
- Drag sur centre : swap de deux fenêtres. Drop sur bord de cible : reparent dans subdivision de la région cible, fusion automatique des nœuds vides. Les fenêtres sont redimensionnées en conséquence.
- Chaque fenêtre est fermable, minimisable/plaçable en arrière-plan, focalisable, maximisable explicitement. Retrait de la vue ne signifie pas arrêt du processus. À la réapparition, retrouver une disposition logique.
- Règles souris et clavier, redimensionnement de ratio, déplacement entre moniteurs. Le gap et l'arrondi suivent la charte ; jamais deux bords contigus.
- Les fenêtres tierces à angles carrés doivent être arrondies autant que le système le permet. Exiger une politique homogène ; DWM peut refuser certains cas (snapped, maximisé ou frame exotique). Tests de faisabilité et liste des exceptions. Ne pas imposer un masque qui casse hit-testing, contenu ou accessibilité.
- Taille minimale : intention de subdivision forte, y compris si certaines applications demandent un minimum. Essayer de satisfaire la cible ; détecter les refus, éviter les boucles de placement, privilégier un ratio ajusté, un overflow ou une exception visible plutôt que rendre une app inutilisable. Un utilisateur peut forcer une app compatible dans le layout. Documenter les incompatibilités.
- Exceptions flottantes : installateurs, dialogues modaux, boîtes système, tool windows, fenêtres enfants d'Unreal/Unity et fenêtres explicitement exclues. Une fenêtre de jeu fenêtrée peut être tilée. Ne jamais forcer le focus d'un dialogue ou du shell de façon répétée. Règles par application et overrides.
- Pas de restauration automatique d'un ancien layout complet au démarrage. Les applications de démarrage autorisées sont placées selon l'ordre d'arrivée et les règles usuelles.

## Moniteurs / workspaces
Première version, une zone de travail dynamique indépendante par écran. Identité stable autant que possible, coordonnées physiques négatives, DPI, débranchement et repli raisonnable des fenêtres. Pas de workspaces multiples tant qu'une implémentation fluide n'est pas démontrée. Idée future : onglets d'espace de travail et raccourcis Win+1/2/3 (conflits Windows à traiter), groupe d'onglets pour des fenêtres éventuel. Tester l'API réelle avant choix; éviter animation de bascule native saccadée.

## Overview (validé fonctionnellement, DA à concevoir)
Raccourci configurable : vue globale animée type zoom-out, toutes fenêtres ouvertes, incluant minimisées et autres workspaces quand disponibles. Aperçus lisibles et titres/icônes. Les surfaces externes ne sont pas redimensionnées pour l'animation elle-même.
- Clic : afficher uniquement la fenêtre choisie dans le workspace courant, les précédentes deviennent masquées/en arrière-plan mais restent accessibles dans Overview. Clic suivant restaurable.
- Drag d'un aperçu dans la zone de travail : rajoute au layout dynamique. Menu contextuel : ajouter/déplacer vers le workspace approprié.
- Action fermer avec UI claire ; ne pas tuer le processus.
- Échap : revient à la disposition précédente.
- Cas essentiel, drag en cours d'un fichier (Explorer ou autre), ouvrir Overview avec raccourci sans relâcher le bouton souris, survoler une miniature pour activer la fenêtre cible, poursuivre le drag et déposer dans l'application. Prototype dédié avec OLE drag/drop réel, test de focus et de capture souris. Ne pas synthétiser un relâchement ni intercepter le contenu du drag. Si Windows ou un logiciel bloque le mécanisme, indiquer ce qui est supporté et tester une alternative de navigation par activation au survol ou raccourci. Ne pas prétendre avoir reproduit une transition Hyprland tant que le test n'a pas réussi.
- Les contenus protégés ou non capturables ont un fallback icône/titre. Libération des captures dès fermeture. Aucune capture persistante par défaut.

## Tests
Tiling 1/2/3/8 fenêtres ; Explorer/Rider/Firefox/Unity/Unreal ; tailles mini, modal et tooltips ; fenêtres admin, Win32/UWP, app plein écran et multi-écran, crash/restart app, drag de fichier tenu sans relâcher, hotplug et changements de DPI. Vérifier la réversibilité et le focus à chaque transition.

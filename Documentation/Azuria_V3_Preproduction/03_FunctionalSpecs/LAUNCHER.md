# Launcher et commandes

## Parcours validé
Win seul ouvre le panneau inférieur sur l'écran d'interaction (à préciser avec souris/clavier). Le panneau émerge du cadre via une courbure continue. Focus direct dans la recherche. Win à nouveau ou Échap ferme. Préserver les raccourcis Windows utiles et éviter la capture d'autres combinaisons par défaut.
- À vide : favoris affichés et accès discret `> Commandes` dans la même zone que la recherche. Pas de bouton encadré séparé. Les favoris peuvent être définis/retirés par l'utilisateur.
- À la première frappe : les favoris et le raccourci Commandes disparaissent. Le champ garde son ancrage et reprend l'espace libéré. Le panneau s'étend si nécessaire et montre les résultats.
- Recherche effacée : état à vide restauré.
- Si le premier caractère est `>`, le filtre est limité au catalogue des commandes. Le bouton Commandes remplit ce préfixe et donne la liste.
- Entrée ou clic sur une commande l'exécute. Si elle ouvre un module (Wallpaper, Display), le launcher disparaît complètement, champ compris. Le module s'ouvre indépendamment. Aucun panneau de recherche résiduel.
- Flèches, Entrée, Échap, tabulation/focus et défilement. Sélection clavier visible, pas de changement de focus imprévisible.
- La proposition de favoris sur une ligne était initiale. La suite validée utilise des entrées en liste à deux lignes. Un layout à favoris compact alternatif demeure envisageable, sans changer la recherche.

## Indexation exhaustive
Le catalogue doit atteindre la couverture attendue du menu Démarrer Windows, défaut majeur des itérations précédentes. Sources à réconcilier : raccourcis Start Menu utilisateur et communs, apps enregistrées/packagées via Shell AppsFolder ou équivalent, installations Win32 pertinentes, fichiers/dossiers selon périmètre configurable et index Windows, paramètres système, jeux via launchers. Ne pas dépendre exclusivement d'une liste d'apps exécutables ou de Program Files. Conserver des ID stables, dédupliquer sans éliminer des éditions légitimes, récupérer icône officielle installée et metadata de lancement. Aucun scan récursif continu de tout le disque. Indexation asynchrone, cache, mises à jour incrémentales.
- Jeux : provider par plateforme (Steam en premier, Epic/GOG/Xbox et autres selon faisabilité et besoins). Lire les données locales pertinentes et utiliser le protocole officiel/launcher pris en charge. Exemple illustratif : « Neverness to Everness » / « Lancer via Steam » uniquement si réellement découvert sur cette plateforme. L'app spécifique est un exemple UX, pas une affirmation de disponibilité. Ne pas afficher un jeu absent ni fabriquer un chemin.
- Résultat : icône à gauche, nom visible, description en plus petit juste dessous (« Navigateur web », « IDE », « Dossier de projet », « Lancer via Steam »), trois points à droite. Pas de colonne de type sur le côté. Slot compact avec fond absent au repos et subtil au hover. Alignements cohérents, 52 DIP proposé ; éviter les slots trop hauts ou textes minuscules.
- Propositions de ranking : exact/préfixe, fuzzy, favoris/fréquence locale, catégories si besoin. Rechercher sans bloquer la frappe. Tests noms FR/EN, accents, résultats multiples, non installées.

## Menu contextuel satellite (validé)
Les trois petits points du slot se déplacent rapidement vers l'espace libre du bureau, vers l'extérieur du launcher (côté centre quand possible), et s'étendent organiquement pour générer un mini panneau rectangulaire aux angles doux. Panneau indépendant avec wallpaper visible entre les surfaces. Aucun agrandissement du launcher ni ajout d'une ligne sous le slot. Le slot d'origine reste subtilement surligné. Animation très rapide (~180–250 ms initial), pas mécanique. Fermeture inverse si faisable, interruption fluide. Anchor adaptable aux bords ; pas de chevauchement de contenu.
- En-tête : icône et nom de l'élément. Actions verticales sans cartes permanentes.
- App : ouvrir, exécuter en tant qu'administrateur si possible, emplacement, épingler/retirer, gérer, désinstaller seulement si disponible et confirmation.
- Fichier/dossier : ouvrir, ouvrir avec si pertinent, emplacement, copier le chemin, gérer selon les droits.
- Jeu : lancer par son provider, ouvrir plateforme, gérer installation si supporté.
- Commande : exécuter, aide/paramètres seulement si pertinents. Les actions indisponibles n'apparaissent pas ou sont désactivées avec indication.
- Clic extérieur/Échap : ferme d'abord le satellite et conserve la recherche quand approprié. Aucune action destructive sans confirmation native/explicite.

## Catalogue initial
`>wallpaper`, `>display`, puis `>clipboard`, `>audio`, `>settings` et autres raccourcis pratiques à sélectionner. Les commandes sont déclarées dans un registre extensible avec ID, aliases, description, disponibilité, schéma d'arguments, handler et droits. La simple saisie ne lance aucune action système. Pas d'interprétation de shell arbitraire via >.

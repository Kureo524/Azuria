# Gaming, optimisation et confidentialité

## Mode jeu
Deux modes par jeu : fenêtré (layout normal Azuria) et plein écran/borderless couvrant l'écran (suppression du cadre, hotspots désactivés, aucun overlay qui s'ouvre au passage du curseur). Alt+Entrée est une interaction courante du jeu ; ne pas l'accaparer. Détection via état fenêtre au premier plan, bounds/monitor, inventaire de jeux lancé et règles utilisateur. Le réglage permet d'ajouter, retirer et forcer un profil par jeu. États indépendants par écran. Retour normal à la sortie du fullscreen.
- Réduire les ressources d'Azuria en mode jeu : pas de rendu statique, animations et previews arrêtées, pauses des tâches de fond non nécessaires, cache et wallpaper statique/fréquence réduite. Ne pas suspendre les jeux ou des apps tierces par défaut. Mesurer frametimes, 1 % low, CPU/GPU, mémoire/VRAM, énergie. Tolérer les effets coûteux utiles hors jeu si mesure acceptable.
- Pas d'injection DLL, hook GPU/driver non supporté ou contournement anti-cheat. Overlay jeu futur séparé, volontaire, déclenché par raccourci configurable, testé avec règles de jeux/anti-cheat et fallback hors jeu.
- Priorité : aucune perte de focus ou d'input pendant gameplay, lancement, alt-tab, notifications ou fullscreen.

## Optimisation Windows
Kureo524 souhaite réduire les apps inutiles et processus en arrière-plan ; chaque action doit être volontaire, justifiée, mesurée et réversible quand possible. Première étape : inventorier programmes, démarrage, tâches planifiées et consommation. Présenter impact, dépendances et possibilité de restauration. Désactiver démarrage auto proprement et désinstaller via mécanismes supportés/confirmation. Ne pas supprimer Defender, UAC, Windows Update, services critiques, runtimes, pilotes, composants d'accessibilité ou de compatibilité. Ne pas promettre un gain FPS automatique.
Un programme en arrière-plan n'est pas nécessairement inutile. Explorer, DWM, services de session et compatibilité restent en place. Ne pas automatiser des « debloat scripts » de provenance inconnue.

## Télémétrie
Mesures envoyées à un service distant sur l'usage, erreurs, performances ou diagnostics. Azuria n'en a pas besoin pour l'usage personnel. Proposition : logs et traces uniquement locaux par défaut, données minimales, durée configurable, export explicite et anonymisation (chemins, utilisateur, presse-papiers, jetons). Si crash reporting ou télémétrie distante devient utile pour publication, opt-in éclairé, liste des données, destination et désactivation. Ne jamais collecter contenu terminal, fichiers, presse-papiers ou mots de passe dans ces logs.

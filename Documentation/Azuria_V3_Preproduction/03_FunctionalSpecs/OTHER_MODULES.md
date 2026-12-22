# Extensions fonctionnelles à concevoir

Ces domaines font partie de la vision mais leur composition et leur implémentation ne sont pas encore validées en détail. Prioriser après le noyau.

- Notifications : toasts discrets haut droite, historique, app/source et actions, accès rapide à l'historique, respect des réglages ne pas déranger et du mode jeu. Explorer la faisabilité des notifications tierces via APIs Windows documentées, permissions et partage avec le centre natif.
- Presse-papiers : commande >clipboard, historique 5 à 10 entrées initiales, copie/sélection, raccourci configurable. Stockage local, possibilité d'effacer et pause/exclusions, ne jamais persister de contenu sensible connu par défaut. Tester l'interaction avec clipboard Windows. Historique non synchronisé sans accord.
- Panneau gauche : connexion Wi-Fi, horloge/date, calendrier et accès profil, fenêtres ouvertes/déplacement vers workspace dans versions ultérieures. État compact, détails au hover, commandes rapides clavier. Ne pas copier le design Caelestia.
- Outils à thème : explorateur, capture d'écran, calculatrice, gestionnaire de tâches (présentation utile et lisible des processus), moniteur de performance, gestionnaire de téléchargements si workflow défini, apps installées, paramètres. Définir scope et éviter dupliquer un outil robuste sans raison. Les développeurs Unity/Unreal et utilisateurs Windows classiques doivent rester servis.
- Gestion de mots de passe : différée. Sujet de sécurité, utiliser une intégration avec produit éprouvé plutôt que concevoir un coffre ad hoc.
- Overlay gaming futur : un raccourci apporte mini-apps/pages selon jeu actif (exemple builds LoL). Contrat d'extension, gestion du focus et des droits, compatibilité anti-cheat, pas de lien obligatoire au cœur du tiler.
- Identité sonore facultative, sons courts et peu nombreux, niveau réglable.
- Paramètres d'Azuria : profils de thème, taille/rayon/gaps, affects animation, marges et activation des panneaux, par moniteur, exclusions, raccourcis, lancement au démarrage, restauration/arrêt. Thème clair possible à terme.

# Périmètre et priorités

L'ordre de réalisation est une proposition structurée. Les intentions fonctionnelles viennent de la préproduction. La roadmap peut évoluer après mesure.

| Priorité | Domaine | Contenu |
|---|---|---|
| P0 socle | Session, cadre et secours | Une instance, démarrage optionnel, retour Explorer, récupération après crash, DPI, multi-écran, hit-testing, thème |
| P0 socle | Fenêtres | Tiling dynamique, swaps, drag/drop, exceptions flottantes, fullscreen et minimisation, focus |
| P0 socle | Launcher | Win, favoris, recherches, catalogue complet, commandes, panneau contextuel |
| P1 usage personnel | Overview | Toutes les fenêtres, choix de mise en avant, retrait de la vue sans fermer, ajout au layout, drag de fichier à étudier dès P0 |
| P1 usage personnel | Panneaux | Gauche : infos et fenêtres ; droite : volume/luminosité ; notifications en haut à droite |
| P1 usage personnel | Wallpaper, Display | Commandes spécialisées validées et réversibles |
| P1 usage personnel | Terminal | Thème, verre dépoli, prompt et accueil compact, Claude Code |
| P1 usage personnel | Gaming | Plein écran sans bords actifs, détection et règles par jeu, mesures CPU/GPU |
| P2 qualité de vie | Intégrations | Historique presse-papiers, notifications, paramètres réseau, audio, calendrier, applications au démarrage |
| P2 extensibilité | Commandes et presets | Gestion de thèmes, réglages d'animation, par écran, personnalisation des raccourcis |
| P3 exploratoire | Outils intégrés | Explorateur, calculatrice, capture, gestionnaire de tâches et performances, gestion des téléchargements et applications installées |
| P3 exploratoire | Workspaces/onglets | Workspaces et raccourcis Win+1/2/3 si une transition réellement fluide et stable est faisable |
| P3 exploratoire | Overlay jeux | Raccourcis et mini-apps liées au jeu actif (builds LoL etc.), pas dans le noyau |
| P3 exploratoire | Mots de passe | Feature séparée à évaluer avec exigences de sécurité propres, privilégier les gestionnaires existants |
| P3 exploratoire | Optimisation système | Outils réversibles pour apps inutiles et démarrage, audit au cas par cas |

P0 ne signifie pas que chaque détail d'un module est livré d'un coup. Un premier parcours vertical doit stabiliser le socle avant d'étendre chaque module. Les outils intégrés n'ont pas besoin de remplacer simultanément leurs équivalents Windows. Les commandes peuvent ouvrir l'outil natif par défaut pendant la transition.

## Hors périmètre du socle

- Réécrire Windows, DWM, un noyau, un pilote ou un compositor Wayland.
- Modifier arbitrairement les applications tierces, injecter du code dans les jeux, désactiver les protections Windows.
- Déployer une distribution publique avant validation personnelle.
- Synchronisation cloud, compte obligatoire, télémétrie distante par défaut.
- Copier une interface Caelestia, des images de mangas ou un logo tiers. Les références d'inspiration guident le langage, la densité et les interactions. Les assets du produit doivent avoir des droits compatibles.

## Personnalisation

Valeurs par défaut issues du DS-01. Prévoir des profils versionnés, overrides propres par écran et paramètres validés. L'utilisateur pourra désactiver les animations ou sélectionner des presets de timing, courbes et effets. Ne pas introduire au départ un langage de scripts arbitraires pour les animations.

# Performances — objectifs mesurables

**PROPOSÉ** : budgets de départ, à étalonner après baseline sur machine réelle. Les valeurs sont des cibles, pas des performances mesurées. Les arbitrages doivent préserver l'expérience. Une économie de 15 Mo n'est pas une raison suffisante pour supprimer un effet premium utile.

| Mesure | Cible initiale | Méthode |
|---|---|---|
| Session inactive CPU | < 0,5 % CPU total en moyenne sur 60 s au repos, pics expliqués | WPR/WPA, PerfMon, Task Manager en contrôle |
| Rendu inactif | aucun redraw inutile, pas de render loop permanente | ETW / PresentMon, compte events |
| Mémoire privée résidente/commit | viser < 180 Mo repos session + renderer, < 350 Mo usage courant hors terminal/apps/OS | somme processus Azuria, private bytes + working set distincts |
| GPU repos | ~0 activité attribuable à Azuria, aucun overlay actif inutile | GPU engine + DWM traces, VRAM mesurée |
| Animation | fréquence écran si possible ; budget 16,7 ms à 60 Hz, 8,3 à 120 Hz, 6,9 à 144 Hz | frame time p50/p95/p99, dropped frames |
| Launcher | premier retour visible < 100 ms warm ; résultat local courant < 100 ms p95 | timestamps monotones key→present/result |
| Tiling | première réponse visible < 100 ms ; déplacement stable et sans oscillation | trace OS/motion, vidéo |
| Démarrage | proposition < 1,5 s warm pour cadre interactif ; services non essentiels continuent en fond | temps start→first input |
| Gaming | delta moyen et 1 % low de préférence dans la variance normale ; alerte si dégradation répétée > 3 % | A/B baseline Windows vs Azuria, 3+ runs mêmes conditions |
| Stabilité | pas de croissance non bornée de caches/handles après 100 cycles de panneaux ; soak 4–8 h | traces mémoire, handles, répétition |

Les budgets mémoire incluent les processus propres mais distinguent terminal, buffers Overview et cache images en charge. Mesurer l'impact global sur le système, même si Explorer/DWM sont exclus des budgets processus. Sur 16 Go de RAM, éviter un renderer lourd pour chaque panneau. La VRAM 12 Go déclarée ne justifie pas une consommation permanente.

## Protocole
Mesurer Windows seul, ancienne version si exécutable accessible, V3 sans effets, V3 avec effets, puis mode gaming. Noter build Windows/pilotes, modèle, résolution, fréquence, DPI, alimentation, GPU intégré/dédié, profil jeu, processus actifs. Répéter 3+ fois, p50/p95/p99 et variations. WPR/WPA et ETW pour comprendre les causes, PresentMon pour frametimes si compatible. Captures/trace et rapport avant-après avant attribution d'un gain. Ne pas retirer des protections pour faire paraître les tests meilleurs.

## Politique de ressources
Scheduling événementiel, coalescing, annulation des jobs obsolètes, frames uniquement nécessaires, cache LRU et miniatures à résolution utile, actions réseau non nécessaires reportées. Modules inactifs au repos. Mode jeu coupe les effets et tasks de fond d'Azuria non nécessaires sur l'écran concerné. N'essaie pas de mettre en veille des programmes tiers sans une option spécifique et une preuve de compatibilité. Tester battery/hybrid GPU, mise en veille, multi-écran 60+144 Hz. Déclencher des optimisations selon mesures de bottlenecks, pas selon impression ou RAM seule.

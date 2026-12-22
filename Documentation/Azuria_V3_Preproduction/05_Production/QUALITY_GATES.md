# Critères qualité et recette

## GO / NO GO
- Bloquant : perte de contrôle Windows ou impossibilité de sortir du shell, corruption param système sans restauration, crash répété, input/focus volés, perte de données, contournement de permissions, incompatibilité jeu majeure, défaut majeur de tiling sur flux courant.
- Important : comportement validé absent, animation qui se cumule, régression perf répétée, clipping, texte illisible, absence de focus/clavier, absence d'index d'une catégorie d'apps.
- Mineur : polish visuel limité ou edge case bien circonscrit. Documenter et prioriser ; Kureo524 décide d'accepter les réserves de release. Aucune acceptation automatique d'un bloqueur.

## Matrice de tests minimale à adapter au jalon
| Domaine | Scénario |
|---|---|
| Session | installer, lancer, sortir, crash/kill, retour taskbar et Start, verrouillage/veille/UAC, désinstaller |
| Moniteurs | 1 et 2+ ; orientation différente, DPI 100/125/150 %, 16:9 et 16:10 ; hotplug, reposition |
| Cadre | idle, gap wallpaper, angles, hover zones, hit-testing, panneaux simultanés, fullscreen |
| Tiling | 1/2/3/8, splits, swaps, edge drag, fermeture, minimize, max, redim, taille mini, popup Unreal |
| Launcher | recherche rapide, jeux/dossiers/fichiers, apps UWP/Win32, nom long, désinstallations détectées, commandes |
| Satellite | 3 points et déplacement organique, extérieur, clic, focus, menu pertinent, permissions/danger |
| Overview | toutes fenêtres, sélectionner seule/ajouter/fermer, drag file maintenu, fallback protégé |
| Wallpaper | 1/7/500+, hover delay, rapid scroll, crop/gaps, preview/cancel/commit/crash |
| Display | sélection, aimantation, recentrage, 6 écrans simulés, rollback, hotplug |
| QuickControls | sens inversés convergeant, drag et valeur OS, mute, luminosité indisponible, multi-écran |
| Terminal | prompt, rendu flou, ASCII/Unicode, infos réelles, git, Claude/Codex TUI, resize, sélection |
| Gaming | windowed, exclusive/borderless, anti-cheat compatible, alt-tab, notifications, fps/frametime |
| UI | échelle, tous états, hover/focus/désactivé, longues chaînes FR/EN, visible sur fonds clairs/sombres |
| Accessibilité | clavier/souris, libellés, focus, lecture/high contrast et reduced motion si supportés |
| Perf | baseline, budgets, 100 cycles, soak et traces |

## Recette visuelle
Lire charte et index. Comparer sur une capture du bureau entier à l'échelle 1:1, puis zoom des composants. Vérifier contraste, grille, paddings, alignements, coins et gaps, hiérarchie. Les panneaux ne remplissent pas le bureau pour rien. Pas de barres permanentes, pas de glow à l'intérieur, aucune copie des artefacts IA. Les refs générées sont intentions et les mocks matérialisent les layouts. Vérifier avec images réelles du produit et vidéos. Un GO artistique nécessite une revue sur les rendus réels.

## Release personnelle
Aucun blocage majeur, vérification réversibilité install/uninstall, parcours de dev/jeu et mesure sur machine cible. README, changelog, version et limites. En cas d'échec, retour à release stable ou session Windows standard.

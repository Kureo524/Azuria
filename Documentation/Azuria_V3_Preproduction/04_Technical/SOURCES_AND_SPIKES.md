# Veille et prototypes de faisabilité

Références consultées pendant la préproduction le 18/12/2026. Vérifier à nouveau versions, licences et support exact sur le build Windows cible. L'URL du dépôt historique Azuria a été essayée mais n'a pas été accessible depuis l'outil de recherche. Audit réel à effectuer depuis la copie locale de Kureo524.

## Sources de départ

- Dépôt Azuria historique : https://github.com/Kureo524/Azuria
- Caelestia shell, ergonomie et morphing : https://github.com/caelestia-dots/shell
- Rust for Windows : https://github.com/microsoft/windows-rs
- UI native déclarative candidate : https://github.com/slint-ui/slint
- Tiling Windows, références à analyser/licences à vérifier : https://github.com/glzr-io/glazewm et https://github.com/LGUG2Z/komorebi
- Windows Terminal : https://github.com/microsoft/terminal
- WezTerm et fastfetch, pistes de veille à vérifier : https://github.com/wezterm/wezterm et https://github.com/fastfetch-cli/fastfetch
- Arrondis Win11 et limites : https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/apply-rounded-corners
- Préférence DWM : https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_window_corner_preference
- WinEvent hooks : https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook
- Placement Win32 : https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos
- DWM thumbnails : https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw
- Display topology : https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setdisplayconfig
- Wallpaper : https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-idesktopwallpaper
- ConPTY : https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session

## Spikes de décision — livrables et critères

| Spike | Preuve attendue | Décision |
|---|---|---|
| S0 état historique | Inventaire branches/tags, architecture, logs, traces, captures des deux versions ; diagnostic précis de Qt/C# vs choix de rendu/structure | archive et réutilisation éventuelle |
| S1 cadre/UI | Deux surfaces testées sur Win11 : path organique, holes/hit-test, transparency/blur fallback, fenêtre/panel flottant, qualité texte, DPI, multi-écrans, 120/144 Hz. Comparer candidates pertinentes | framework renderer (ADR) |
| S2 gestion fenêtre | Enum/hook/placement, arrondis, règles flottantes, refus taille min et fenêtres admin, récupération après crash | politique de gestion et compatibilité |
| S3 shell/session | Hotkey Win sans perturber combinaisons, taskbar hidden/recovery, multi-monitor, lock/UAC/veille, install portable/sortie | stratégie session et fallback |
| S4 overview/drag | Miniatures apps normales/minimisées, protégées, drag fichier tenu → raccourci → cible → drop, pas de relâchement simulé | backend capture et limites |
| S5 découverte | Diff catalogue avec menu Windows, packaged + Win32 + dossiers + fichiers + jeux Steam, lancements vérifiés et doublons | providers, index |
| S6 terminal | Profil Terminal/alternative + transparence, prompt, Unicode et Claude Code réel, mesure coût et latence | réutilisation ou backend dédié |
| S7 display/wallpaper | Preview indépendante, cancel/crash, topologie, modes et restauration, hotplug | adaptateurs et transactions |
| S8 gaming | fullscreen exclusive/borderless, profil jeu, no hotspots, alt-tab, baseline 3 runs | heuristiques et budget |
| S9 qualité | composants de référence, polices candidates, contrastes, rayons et overlays | charte finale/tokens |

Commencer par S0–S4, en petites expériences isolées. Les spikes peuvent avancer en parallèle s'ils sont indépendants, pas d'implémentation massive avant le choix des fondations. Relever données, sources, risques, licences, résultats négatifs et limitations du système. Codex revoit les preuves. Une décision de stack doit consigner les raisons de rejet des options, critères communs, test reproductible, coûts, risque et alternative. Ne pas changer de stack sans nouvelle preuve.

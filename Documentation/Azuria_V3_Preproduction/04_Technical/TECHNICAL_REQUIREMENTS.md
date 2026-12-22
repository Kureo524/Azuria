# Exigences Windows et sécurité

## Mode de session recommandé
Commencer avec Explorer en place en mode surcouche utilisateur réversible. Lancer Azuria, cacher la taskbar et contrôler l'entrée/sortie selon APIs fiables et contraintes réelles, conserver Explorer (fichiers/Desktop/interop) et DWM. Évaluer toute forme de remplacement officiel du shell uniquement après preuve de compatibilité édition Windows, récupération et besoin. Windows 11 Pro déclaré, vérifier build réel via winver, système et pilotes. Ne pas modifier le shell Winlogon ni installer un service système tant que non justifié. Ne pas exécuter Claude en administrateur par défaut pour le développement.

## Cycle de vie
- Installateur signé si distribution publique, option lancement auto après consentement, processus utilisateur. V1 portable possible pour tests.
- Réversibilité : sauvegarder état de la taskbar et modifications propres, rollback idempotent, crash recovery immédiate quand possible, raccourci de secours testé. Pas de remplacement irréversible, pas de verrouillage de la session native.
- Quitter shell restaure les éléments affectés, la taskbar et l'entrée Démarrer. Les fenêtres app restent ouvertes, positionnement raisonnable. Sauvegarder param avant modif durable. Ne pas tuer Explorer pour récupérer un simple état si une API fiable suffit.
- Désinstallateur supprime fichiers installés, démarrage, hooks/raccourcis, services auxiliaires effectivement installés ; préserver données utilisateur sauf choix explicite. Reboot si nécessaire. Installer/upgrade/rollback testés sur VM et matériel Windows.
- Tester Win+L, bureau sécurisé/UAC, Ctrl+Alt+Del, verrouillage, mise en veille, reprise, session déconnectée et multiples utilisateurs. Ne pas interférer avec protections Windows. Gestion des exceptions elevées : aucun contournement UIPI, respecter permissions.

## APIs candidates et limites
| Domaine | Points de départ | Risques / validation |
|---|---|---|
| Fenêtres | EnumWindows, SetWinEventHook, GetWindowPlacement, DwmGetWindowAttribute, SetWindowPos / DeferWindowPos | filtre dialogs/toolwindows/cloaked, UIPI, resize/focus, feedback |
| Arrondis | DwmSetWindowAttribute et DWMWA_WINDOW_CORNER_PREFERENCE | Windows peut ignorer; certains cas non arrondissables, pas de force universelle |
| Moniteurs | EnumDisplayMonitors, GetMonitorInfo, WM_DISPLAYCHANGE, DPI Per-Monitor V2 | coordonnées négatives, orientation, identifiants/hotplug |
| Overview | DWM thumbnails, Windows Graphics Capture selon permissions/support | limitations fenêtres cachées/minimisées ou protégées ; drag en cours et activation |
| Launcher | Shell namespace, raccourcis, AppUserModelID, ShellExecuteEx, Windows Search | Win32/packaged, liens cassés, catégories jeux/vrais protocoles, chemins/cmdline |
| Wallpaper | IDesktopWallpaper et couche preview spécifique | snapshot, commit par écran, pas de changement système sur chaque hover |
| Display | QueryDisplayConfig, SetDisplayConfig, capacités natives | validation puis apply/rollback ; DPI distinct à traiter |
| Audio | MMDevice API, endpoint volume et événements | changement endpoint, mute |
| Luminosité | APIs WMI/monitor configuration selon hardware | pas universel, disponibilité claire |
| Terminal | Windows Terminal / ConPTY | TUI, UTF-8/VT, flux, buffers, latence, resize |
| Mode jeu | foreground/window bounds + catalogue/règles | borderless/exclusive, multi-écran, anti-cheat |
| Notifications | APIs WinRT documentées et fallback natif | permissions, accès notifications, comportements OS |

Ces points de départ n'établissent pas que chaque comportement est possible. Le système de fenêtres de Windows reste arbitre, contrairement à un compositor Wayland. Les API non documentées, manipulations de styles étrangers, virtual desktops internes et contournements sont des risques version/compatibilité. N'utiliser qu'après justification claire, tests, alternative et désactivation possible, jamais pour contourner les permissions.

## Données et droits
Pas de connexion à un compte Azuria nécessaire. Local-first. Ne pas exporter données d'accès rapide ou d'historique, images, tokens et logs sans action. Élévation via UAC uniquement pour tâches nécessaires, broker isolé si besoin démontré. Ne pas désactiver intégrité, antivirus, secure boot, mises à jour ou UAC. Ne pas lancer des commandes d'optimisation en admin de manière automatique.

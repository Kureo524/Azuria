# Plan de refonte : Azuria, le feeling de Caelestia sur Windows 11

> Plan d'exécution pour Claude (Opus 5.5), validé par le propriétaire le 1er décembre 2026.
> On le lit **en entier** avant la première phase, puis la section de la phase en cours avant chaque PR.
> Documents liés : `docs/caelestia-veille.md` (quoi), `docs/techno.md` (avec quoi), `docs/da.md` (à quoi ça
> ressemble), `docs/git.md` (comment on livre), `CLAUDE.md` (ce qui est interdit).

## 0. Règles qui valent pour toutes les phases

### 0.1 Salle blanche (à relire à chaque phase)

Caelestia est sous GPL-3.0, et il est **lui aussi en QML**. La tentation d'aller « voir comment il fait » sera
forte : **c'est interdit.**

- **Autorisé** :
  - le README et la doc de configuration de Caelestia (des faits : modules, options, raccourcis) ;
  - les vidéos et captures (`References/caelestia-references.zip`, et les vidéos du propriétaire) ;
  - la spécification Material 3 ;
  - la doc Qt et la doc Microsoft ;
  - l'ancien code d'Azuria.
- **Interdit** : ouvrir, copier ou paraphraser un fichier `.qml`, `.js`, `.cpp`, `.hpp`, un shader ou une
  ressource des dépôts `caelestia-dots`, ou d'un de leurs forks. Pas de noms de composants copiés non plus.
- **Aucun média** de Caelestia dans le dépôt public : `References/` est dans `.gitignore`.
- En cas de doute sur un comportement, on regarde la vidéo, ou on demande au propriétaire de filmer son Caelestia.

### 0.2 Règles Vanguard (`CLAUDE.md`), et ce qu'elles imposent ici

- **Pas de pilote, pas d'injection.** La fenêtre de fond dans le WorkerW est autorisée par le propriétaire
  (1er décembre 2026). C'est une fenêtre à nous, reparentée, sans code chargé dans l'Explorateur.
- **Devant un jeu, Azuria s'efface complètement** :
  - les fenêtres sont masquées ;
  - le hook clavier est retiré ;
  - aucune miniature DWM ni capture du jeu ;
  - aucun `SendInput` pendant que le jeu est au premier plan.

  C'est vrai aussi pour un jeu **en fenêtre**. La détection d'un jeu combine trois signaux :
  - `SHQueryUserNotificationState` ;
  - une fenêtre plein écran au premier plan ;
  - le chemin de l'exe dans un dossier de jeux connu : Riot, Vanguard, `steamapps`, Epic, Battle.net, EA,
    Ubisoft, Xbox/`WindowsApps`, plus une liste réglable.
- `OpenProcess` se limite à `PROCESS_QUERY_LIMITED_INFORMATION`. Le handle est fermé tout de suite, et le
  résultat est mis en cache par PID.

### 0.3 Budget de performance (critère d'acceptation de **chaque** PR qui touche le shell)

| Mesure | Budget | Comment mesurer |
|---|---|---|
| Mémoire privée au repos, tout rangé | < 80 Mo | Gestionnaire des tâches (onglet Détails), après 1 min |
| CPU au repos | ~0 % (< 0,2 % en moyenne sur 60 s) | `typeperf "\Process(Azuria)\% Processor Time"` |
| Images rendues au repos | 0 | `QSG_RENDER_TIMING=1` ou compteur de `frameSwapped` en debug |
| Minuteurs | aucun sous 250 ms hors animation visible | relecture du code (`QTimer` interdit en dessous de 250 ms sans justification écrite) |
| Animation d'un tiroir | à la fréquence de l'écran, sans image perdue, sur l'iGPU du portable | `QSG_RENDER_TIMING`, et l'œil du propriétaire |

**Sondages interdits, à remplacer par des événements** :

| Domaine | Événement à utiliser |
|---|---|
| Son | `IAudioEndpointVolumeCallback`, `IMMNotificationClient` |
| Réseau | `INetworkListManagerEvents`, `NotifyIpInterfaceChange` |
| Bureaux virtuels | `RegNotifyChangeKeyValue` sur `VirtualDesktops` |
| Fenêtres | WinEvents `WINEVENT_OUTOFCONTEXT` |
| Batterie | `RegisterPowerSettingNotification` |
| Média | événements GSMTC |
| Radios | `Radio.StateChanged` |

Les seuls sondages admis sont les statistiques système (CPU, GPU, mémoire), à 1 s, **seulement quand un panneau
qui les montre est visible**.

### 0.4 Comment on livre

- Une phase donne **une ou plusieurs PR** vers `dev`, sur une branche partie de `dev` à jour (`docs/git.md`), sans
  jamais d'empilement.
- Le format des commits et des PR est celui de `docs/git.md` ; la description de PR contient « Vérifié » et « Non
  vérifié ».
- Après chaque livraison, la build locale est republiée dans `build/` depuis le commit poussé : c'est ce que lance
  le propriétaire. Commande, une fois la phase 1 en place :
  ```sh
  cmake --build out/release --config Release && cmake --install out/release --prefix build
  windeployqt --release --qmldir src/shell/qml build/azuria.exe
  ```
- Si `git push` échoue en mode auto (Git Credential Manager), on donne la commande au propriétaire.
- On ne fusionne jamais une PR, et on ne pousse aucun tag.
- Le flou, la fluidité et le « feeling » se jugent **devant l'écran physique**, pas via Parsec. Chaque PR
  d'interface dit ce que le propriétaire doit regarder.

### 0.5 Architecture cible (rappel de `docs/techno.md`)

```
azuria.exe
├─ core (C++)                       services Windows → QObject + Q_PROPERTY + signaux
│   Audio, Network, Radios, Bluetooth, Battery, Brightness, Media, Notifications, Weather,
│   SystemStats, VirtualDesktops, Windows (fenêtres ouvertes, active), Tray, Apps (catalogue),
│   Wallpaper (fichiers, miniatures, source de couleur), Session, GameGuard (plein écran / jeux),
│   Hotkeys (hook bas niveau), Taskbar, DesktopIcons, AppBar, Tiler, Ipc, Config
├─ shell (C++)                      par moniteur : une FrameSurface (cadre + flou, compositeur Windows) et
│                                   une fenêtre Qt par tiroir ; fenêtre de fond créée le temps d'un fondu ;
│                                   enregistrement QML
└─ qml/
    Theme/   Theme.qml (rôles M3, animés), Tokens.qml (coins, espacements, durées, courbes), Fonts
    Kit/     composants de base : Surface, Icon, Label, IconButton, Toggle, Slider, Tabs, Card,
             ListItem, CircularProgress, StateLayer (survol / appui)
    Frame/   le cadre + moteur de tiroirs (Drawer.qml, FrameShape)
    Bar/ Popouts/ Dashboard/ Launcher/ Sidebar/ Utilities/ Osd/ Session/ Background/ Settings/
```

- Le C++ ne dessine pas l'UI, sauf deux éléments : la forme du cadre et des tiroirs (`FrameShape`, si `Shape` ne
  suffit pas) et les composants coûteux (visualiseur, sparkline).
- Le QML ne parle jamais directement à Windows.

---

## Phase 0 : outillage et bancs d'essai

**Branche** : `feature/prototype-qt-tiroirs`. **But** : prouver que Qt tient les quatre points risqués **avant**
d'écrire le shell.

**Outillage**, à installer avec l'accord du propriétaire :
1. Visual Studio 2022 Build Tools, charge de travail « Desktop development with C++ » et SDK Windows 11, par
   winget.
2. Python, puis `aqtinstall` et Qt 6.10.3 `win64_msvc2022_64`, avec `qtshadertools`, dans le dossier de son choix (`QT_ROOT`, voir `local.env.example`).
3. Noter les chemins dans la mémoire du projet. Comme `dotnet` avant lui, ils peuvent être hors PATH.

**Prototype** `prototypes/qt-tiroirs/` (CMake, exe autonome). Il doit montrer cinq choses.

1. **Une fenêtre transparente plein écran par moniteur.**
   - `QQuickWindow` avec `color: "transparent"` et les drapeaux `FramelessWindowHint | WindowStaysOnTopHint |
     Tool | WindowDoesNotAcceptFocus`. On ajoute sur le HWND `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`.
   - On vérifie qu'il n'y a ni ombre, ni bord, ni entrée dans Alt+Tab ni dans la barre des tâches.
2. **Le cadre et un tiroir.**
   - Le cadre fait 10 px avec un rayon intérieur de 25. Un tiroir sort du bord haut et grandit (taille et
     position) avec la courbe `emphasized`, sur 500 ms.
   - Les congés concaves suivent la forme pendant l'animation.
   - On essaie **deux** rendus et on garde le plus fluide :
     - (a) `Shape` avec `preferredRendererType: Shape.CurveRenderer`, dont le `PathSvg` est recalculé à partir
       des propriétés animées ;
     - (b) un `ShaderEffect` en distance signée (union lisse rectangle arrondi ↔ cadre), qui n'est redessiné que
       pendant l'animation.
3. **Des clics qui traversent hors des tiroirs.**
   - `SetWindowRgn` est réglé sur l'union cadre + tiroirs à l'état final : au début de l'ouverture, à la fin de
     la fermeture.
   - On vérifie que les clics atteignent la fenêtre dessous et que le survol du cadre (bord haut) ouvre le tiroir
     **sans aucun minuteur**.
   - Si la région coupe le rendu DirectComposition, on essaie de basculer `WS_EX_TRANSPARENT` selon la position
     du curseur.
4. **Le fond dans le WorkerW.**
   - On envoie `0x052C` à `Progman`, on trouve le `WorkerW` (ou, depuis Windows 11 24H2, l'enfant de `Progman`
     placé sous `SHELLDLL_DefView`), puis on y reparente une `QQuickWindow` de fond.
   - On fait un fondu de 600 ms entre deux images 4K décodées en tâche de fond, à la taille de l'écran
     (`sourceSize`, `asynchronous: true`, `cache: false`).
   - On vérifie que les icônes du bureau restent au-dessus quand on les affiche, et que Win+D et le changement de
     bureau virtuel ne font pas disparaître le fond. On vérifie aussi qu'au redémarrage de l'Explorateur, le fond
     est rattaché à nouveau (`TaskbarCreated`).
5. **Le flou optionnel.**
   - Une fenêtre de surface (C++/WinRT, `HostBackdropBrush`, découpée à la forme du tiroir) est placée **sous**
     la fenêtre Qt.
   - Le fond du tiroir Qt passe à 0,85 d'opacité. On vérifie la superposition pendant l'animation : la surface est
     mise à jour au début et à la fin, et dans l'intervalle, une animation Composition calée sur la même courbe.

**Mesures**, notées dans la PR :
- RAM et CPU au repos ;
- images perdues pendant 20 ouvertures et fermetures ;
- sur le PC fixe (RX 6600, **sans juger le flou à cause de Parsec**) et sur le portable (iGPU Radeon).

**Sortie** : le propriétaire décide **go ou no-go** devant l'écran.
- On met à jour le tableau §10 de `docs/da.md` avec les résultats.
- En cas de no-go sur un point, on n'avance pas : on présente les options au propriétaire.

**Deuxième PR de la phase** : `ci/build-qt`, la CI Qt.
- Dans `.github/workflows/ci.yml`, un job « Build Qt » : `jurplel/install-qt-action` (6.10.3, msvc2022_64),
  configuration, build, `ctest`, `windeployqt`, puis l'artefact `azuria-win-x64`.
- Le job .NET actuel est gardé jusqu'à la phase 7.
- Le propriétaire ajoute le nouveau check aux protections de `dev` et `main` (`CLAUDE.md`) : on lui donne la
  commande `gh`.

---

## Phase 1 : le socle

**Branches** : `feature/socle-qt`, puis `feature/services-coeur` (au besoin, une PR par groupe de services).

1. **Le projet CMake racine**, avec `src/core`, `src/shell`, `src/shell/qml` (modules QML via
   `qt_add_qml_module`), `tests` et `third_party/material-color-utilities` (sources C++ et licence Apache-2.0).
   - La version du projet est `0.2.0`.
   - C'est une seule instance : un mutex nommé, comme `Program.cs`. Si l'exe est relancé avec des arguments, il
     les envoie à l'instance en cours par IPC.
2. **Config** : `%APPDATA%\Azuria\shell.json`.
   - Elle est rechargée à chaud (`QFileSystemWatcher`) et exposée en propriétés QML.
   - Toutes les options et leurs valeurs par défaut sont documentées dans `docs/config.md` (nouveau).
   - Les réglages de l'ancien `Settings.cs` sont repris à la première exécution.
3. **Thème** :
   - `Theme` (singleton QML) est alimenté par un `SchemeService` C++ : source → schéma M3 (variante, mode) →
     rôles. Le changement est animé.
   - `Tokens` contient les valeurs de `docs/da.md` §4 à §7.
   - Les ressorts M3 sont des courbes d'easing personnalisées.
   - Les polices sont embarquées dans `qrc`, téléchargées à leur source officielle, avec leurs licences dans
     `src/shell/assets/fonts/`.
4. **Kit de composants** (`qml/Kit`) : Surface, Icon (Material Symbols variable), Label, IconButton, Toggle,
   Slider, Tabs avec indicateur animé, Card, ListItem, CircularProgress, StateLayer.
   - On les teste sur une page « galerie » cachée (`azuria shell gallery`), qui sert aussi aux captures de PR.
5. **Services du cœur**, réécrits depuis `src/Azuria.Shell/Native/*.cs`, qui fait office de spécification :

   | Service C++ | Source C# | Changement imposé |
   |---|---|---|
   | `Audio` | `Audio.cs` | callbacks au lieu du sondage ; `IPolicyConfig` gardé pour la sortie par défaut |
   | `Network` | `Network.cs` | événements NLM ; handle WLAN gardé ouvert ; liste des réseaux et connexion via `Windows.Devices.WiFi` (phase 4) |
   | `Radios` | `Radios.cs` | `StateChanged` |
   | `Battery` | (dans `BarFeed`) | `RegisterPowerSettingNotification` |
   | `Brightness` | `Brightness.cs` | événement WMI `WmiMonitorBrightnessEvent` |
   | `Media` | `MediaSession.cs` | pochette sortie en **fichier en cache ou `QQuickImageProvider`**, jamais en base64 |
   | `Notifications` | `Notifications.cs` | idem pour les logos |
   | `Weather` | `Weather.cs` | inchangé (cache 30 min) |
   | `SystemStats` | `SystemStats.cs` | actif seulement quand un panneau le demande (compteur de références) |
   | `VirtualDesktops` | `VirtualDesktops.cs` | `RegNotifyChangeKeyValue` |
   | `Windows` (ouvertes, active) | `OpenWindows.cs` | icônes par `QQuickImageProvider` (`image://icon/<hwnd>`) |
   | `Apps` | `Catalog.cs` | idem pour les icônes ; scan en tâche de fond |
   | `Tray` | `TrayHost.cs` | logique conservée telle quelle (rodée par la PR #16) |
   | `Taskbar`, `DesktopIcons` | idem | remasquage sur `TaskbarCreated` et sur WinEvent, plus le minuteur 1 s |
   | `AppBar`, `Monitors` | idem | `WM_DISPLAYCHANGE` / `WM_DPICHANGED` |
   | `Session`, `Terminal` | idem | inchangé |
   | `Hotkeys` | `StartKey.cs` | coupé par `GameGuard` |
   | `GameGuard` | `FullScreen.cs` + `Tiler.IsGame` | événementiel (WinEvent premier plan et déplacement) ; jeux en fenêtre ; liste étendue (§0.2) |
   | `Tiler` + `StandIns` | `Tiler.cs`, `StandIns.cs` | phase 2 ; `FollowMouse` passe du minuteur à 50 ms à `EVENT_OBJECT_LOCATIONCHANGE` du curseur, ou au minimum un sondage à 100 ms coupé devant un jeu |

6. **IPC** : un tube nommé `\\.\pipe\azuria`, via `QLocalServer`.
   - CLI : `azuria shell toggle <bar|dashboard|launcher|sidebar|utilities|session>`, `azuria shell quit`,
     `azuria wallpaper -f <fichier> | -r`, `azuria scheme set -n <dynamic|…> [-v <variante>] [-m dark|light]`
     et `azuria shell gallery`.
7. **Tests (Qt Test)** :
   - la config : valeurs par défaut, fusion, fichier invalide ;
   - le schéma : une couleur source connue donne les rôles attendus (valeurs de référence de la bibliothèque) ;
   - les courbes et les ressorts : bornes, monotonie de fin, durée de stabilisation ;
   - le parseur de la CLI.

**Critères d'acceptation** :
- `ctest` est vert, ainsi que la CI ;
- la galerie s'affiche avec le schéma tiré du fond actuel ;
- un changement de couleur source anime tous les rôles ;
- le budget du §0.3 est tenu, galerie fermée.

**Le propriétaire juge** : la galerie, et le rendu des polices et des icônes.

---

## Phase 2 : le cadre, les tiroirs et le pavage

**Branches** : `feature/cadre-tiroirs`, puis `feature/pavage-qt`.

- **`FrameSurface`** par moniteur, recréée sur `WM_DISPLAYCHANGE` : le cadre dessiné par le compositeur, comme
  dans le banc d'essai. Il est réservé par AppBar sur chaque bord (épaisseur du cadre, plus la largeur de la
  barre à gauche si elle est permanente).
- **Une fenêtre Qt par tiroir**, à sa taille et placée nativement (HMONITOR), selon la méthode du banc d'essai :
  fente découpée, congés fixes mis à l'échelle, géométrie alignée sur les pixels physiques.
- **Le moteur de tiroirs** (`Frame/Drawer.qml`) : un tiroir a un bord d'attache (haut, bas, gauche, droite), un
  ancrage et une taille cible.
  - Il est **ouvert** par le survol de la bande du cadre en face de lui, sans délai (comme Caelestia), par un
    raccourci ou par IPC.
  - Son mouvement est le ressort M3 « spatial default », à l'aller comme au retour.
  - Il est **fermé** quand le curseur sort (avec une marge), par Échap ou par un clic ailleurs.
  - Le moteur tient la région de chaque fenêtre de tiroir à jour (bande déclencheur / fenêtre entière).
  - Un seul tiroir par bord ; le tableau de bord et le lanceur peuvent être ouverts en même temps.
  - Les tiroirs qui prennent le clavier (lanceur, session) activent la fenêtre le temps de leur ouverture.
- **`GameGuard` branché** : devant un jeu, toutes les fenêtres d'Azuria sont masquées (tiroirs et cadres), la réservation AppBar est
  levée et le hook est retiré. Tout revient à la sortie du jeu.
- **Le pavage** : `Tiler` et `StandIns` sont portés en C++ avec la même logique (dwindle, tailles minimales,
  plein écran qui garde sa case, glissé qui réordonne). La bordure de la fenêtre active prend la couleur
  `primary` du schéma.

**Critères d'acceptation** :
- un tiroir vide s'ouvre sur chaque bord et sur chaque écran ;
- les clics traversent partout ailleurs ;
- les fenêtres pavées respectent le cadre ;
- un jeu en plein écran et un jeu en fenêtre font tout disparaître ;
- le budget est tenu.

**Le propriétaire juge** : la forme et la fluidité des tiroirs, comparées à la vidéo officielle.

---

## Phase 3 : le fond d'écran

**Branche** : `feature/fond-azuria`. C'est la cause du « ça rame » signalé, donc la priorité.

- **Au repos, Windows affiche le fond**, posé pour tous les bureaux virtuels (méthode validée en phase 0).
  Pour un changement, une fenêtre de fondu neuve est créée par écran dans le WorkerW, puis détruite. Ne jamais la
  masquer puis la remontrer : Qt la replacerait à sa façon. Elle est rattachée à nouveau au redémarrage de
  l'Explorateur.
- **Les fonds** viennent du dossier `Images\Wallpapers` (ou `Images\Wallpaper`, comme `Wallpaper.cs`), avec un
  dossier réglable.
  - Les miniatures (≈ 320 px, en JPEG) sont générées **en tâche de fond** dans
    `%LOCALAPPDATA%\Azuria\cache\thumbs`, puis invalidées par date et taille.
  - La liste s'affiche **tout de suite** avec des emplacements vides, qui se remplissent au fil de l'eau.
- **Changer de fond** :
  1. décodage à la taille de l'écran, dans un fil de travail ;
  2. fondu de 600 ms (`effectsSlow`) dans la fenêtre de fondu, au-dessus du fond de Windows qui transparaît ;
  3. calcul de la couleur source sur la miniature (quantification + score, `material-color-utilities`), puis
     transition du schéma à 400 ms ;
  4. **une seule fois et en tâche de fond**, le fond est donné à Windows : `IDesktopWallpaper` pour le bureau
     courant, le service des bureaux virtuels pour tous les autres, et `LockScreen.SetImageFileAsync` pour l'écran
     de verrouillage. La fenêtre de fondu est détruite quand Windows l'a posé.
- **L'aperçu au survol** (lanceur, phase 5) ne fait que les étapes 1 et 2, sans toucher à l'Explorateur.
  L'annulation revient au fond d'avant avec le même fondu (la fenêtre de fondu reste ouverte pendant l'aperçu).
- **Horloge ou visualiseur activés** : la fenêtre de fond reste alors ouverte en permanence. C'est un coût
  mémoire accepté seulement si l'option est cochée.
- **Le changement de bureau virtuel** ne provoque plus de rattrapage : notre fond est le même sur tous les
  bureaux.
- **En option** (config `background.*`) :
  - une horloge de bureau (Rubik, bas-droite) ;
  - un visualiseur audio : WASAPI loopback dans le cœur, FFT sur environ 60 bandes, rendu par un `QQuickItem` C++
    à barres. Il n'est actif que si un son joue **et** si le bureau est visible.
- **CLI** : `azuria wallpaper -f/-r`.

**Critères d'acceptation** :
- 10 changements de fond de suite sont fluides sur les deux écrans, sans saccade de l'Explorateur ;
- les icônes du bureau, si elles sont affichées, restent au-dessus ;
- le budget est tenu, fondu terminé.

**Le propriétaire juge** : la fluidité du changement de fond, son point de départ.

---

## Phase 4 : la barre verticale et ses popouts

**Branches** : `feature/barre-qt`, puis `feature/popouts-qt`.

- **La barre**, à gauche dans le cadre. Elle est permanente par défaut (`bar.persistent`), ou révélée au survol.
  De haut en bas :
  - **Logo** : il ouvre le lanceur.
  - **Bureaux** : un nombre réglable (5 par défaut). Un bureau occupé a un fond tonal. L'indicateur du bureau actif
    **s'étire puis se rétracte** (`spatialFast`, bord arrière décalé). La molette change de bureau, et les icônes
    des fenêtres sont affichées en option.
  - **Fenêtre active** : icône et titre vertical tronqué.
  - **Zone de notification** : `Tray`.
  - **Horloge** en colonne (Rubik).
  - **Icônes d'état** : son, micro, disposition clavier, réseau, Bluetooth, batterie. La molette règle le
    volume sur le son et la luminosité sur la batterie.
  - **Alimentation** : elle ouvre le menu session.
- **Les popouts** forment un seul tiroir secondaire, collé à la barre en face de l'icône survolée. D'une icône à
  l'autre, il **glisse et change de taille** sans se fermer. Contenus :
  - son : volume, sortie, micro ;
  - réseau : état, **liste des Wi-Fi et connexion avec mot de passe** via `Windows.Devices.WiFi` ;
  - Bluetooth : appareils, connexion et appairage via `Windows.Devices.Enumeration`, P2 ;
  - batterie : niveau, temps restant, mode d'alimentation ;
  - menu d'une icône de la zone de notification ;
  - aperçu de la fenêtre active : miniature DWM, **jamais pour un jeu** ;
  - disposition clavier.

**Critères d'acceptation** :
- toutes les icônes reflètent l'état en direct, sans sondage ;
- les popouts suivent la barre ;
- le budget est tenu.

**Le propriétaire juge** : l'indicateur des bureaux et le glissé des popouts.

---

## Phase 5 : le lanceur

**Branche** : `feature/lanceur-qt`.

- Il s'ouvre par **Super seul** (`Hotkeys`, comme `StartKey.cs`) ou par le logo, en tiroir collé en bas. La liste
  est en haut et le champ en bas, avec le texte d'aide « Tape ">" pour les commandes ». Il affiche 7 résultats au
  maximum.
- **Les applis** sont triées par recherche floue (algorithme maison, testé), avec favoris, applis masquées et
  fréquence d'usage.
- **Les actions `>`** : `calc`, `wallpaper`, `scheme`, `variant`, `random`, `light`, `dark`, `lock`, `sleep`,
  `logout`, `reboot`, `shutdown` et `settings`.
  - Les actions dangereuses sont désactivées par défaut (`launcher.enableDangerousActions`).
  - `clip` donne l'historique Windows du presse-papiers. `emoji` vient d'une liste embarquée (données Unicode CLDR,
    licence Unicode).
- **`>wallpaper`** : un carrousel de miniatures (9 au maximum). Le survol fait un aperçu en direct (phase 3),
  Entrée valide, Échap annule.
- **`>scheme` et `>variant`** : une liste avec des pastilles de couleur. Le survol fait un aperçu, Entrée valide.
- **La calculatrice** : un évaluateur d'expressions maison (opérateurs, parenthèses, puissances, fonctions
  usuelles, conversions simples), avec des tests.

**Critères d'acceptation** :
- il s'ouvre en moins de 100 ms après l'appui sur Super ;
- la recherche est instantanée sur environ 500 applis ;
- la navigation au clavier est complète ;
- les tests de la recherche floue et de la calculatrice passent ;
- le budget est tenu.

---

## Phase 6 : le tableau de bord

**Branche** : `feature/tableau-de-bord-qt`.

C'est un tiroir collé en haut, ouvert au survol du bord haut ou par raccourci. Il a des onglets à icône et
libellé, avec un indicateur animé ; la molette et les flèches changent d'onglet.

- **Dash** : utilisateur (photo du compte Windows, nom de la machine, uptime), heure en colonne, calendrier du mois
  (navigation, jour courant en pastille `primary`), petite météo, média (pochette avec **progression circulaire**,
  contrôles) et trois jauges verticales (CPU, mémoire, stockage).
- **Media** : grande pochette, visualiseur, titre, artiste, album, barre de lecture, choix du lecteur, et paroles
  synchronisées si un `.lrc` correspondant est trouvé (dossier réglable).
- **Performance** : carte « héros » CPU et GPU (usage, température si elle est disponible sans pilote), mémoire,
  stockage par disque, réseau (débits, sparkline) et batterie.
- **Weather** : ville, date, lever et coucher, carte de température, humidité, ressenti, vent, prévisions 7 jours.

**Critères d'acceptation** : les données sont en direct, et les stats tournent **seulement** onglet visible.
Disposition et animation sont comparées aux captures `niri-fork-dashboard.png` et `niri-fork-weather.png`.

---

## Phase 7 : la barre latérale, les notifications, l'OSD, utilities et la session

**Branches** : `feature/notifications-qt`, `feature/osd-session-qt`, `feature/utilities-qt`, puis
`refactor/retrait-webview2`.

- **La barre latérale** (Super+N, bord droit, pleine hauteur) : les notifications sont groupées par appli, avec
  actions, effacement individuel ou par groupe, et un historique de session.
- **Les popups de notification** (haut-droite) : 5 s, 2 s en plein écran, 3 par groupe au maximum.
  - Avant d'écrire du code, **on essaie** de masquer les bannières Windows par un moyen documenté : réglage par
    appli, ou Ne pas déranger.
  - Sans moyen propre, on le dit au propriétaire et on garde seulement la barre latérale.
- **L'OSD** (bord droit, centré) : volume, micro (option), luminosité. Il se masque après 2 s. Il est déclenché
  par les callbacks, sans sondage.
- **Utilities** (bas-droite) :
  - bascules Wi-Fi, Bluetooth, micro, Ne pas déranger, mode jeu, réglages ;
  - inhibition de veille (`SetThreadExecutionState`) ;
  - toasts Azuria, 4 au maximum.
  - Le **mode jeu** coupe animations, flou et ombres.
- **La session** (Super+Échap, ou le bouton alimentation) : verrouiller, déconnecter, veille, hibernation,
  redémarrer, éteindre. La navigation se fait au clavier, et les actions irréversibles demandent un second appui.
- **Le retrait de l'ancien shell** : quand la parité est atteinte, on supprime `src/Azuria.Shell` et
  `prototypes/verre-floute`, ainsi que le job .NET de la CI. Il faut aussi mettre à jour `Azuria.sln` (ou le
  supprimer) et les README.
  - **Le propriétaire doit donner son accord avant cette PR.**

**Critères d'acceptation** : Azuria remplace l'ancien shell pour un usage quotidien, et le budget est tenu.

---

## Phase 8 : les réglages

**Branche** : `feature/reglages-qt`.

Ils sont dans une fenêtre normale d'Azuria (pas un tiroir), avec une navigation latérale. Les pages :
- **Panneaux** : barre, tableau de bord, lanceur, barre latérale, utilities, OSD ;
- **Fond et style** : fonds par dossier, schéma, variante, mode, transparence, échelle d'animation ;
- **Audio** : sorties et volume par appli, via `IAudioSessionManager2` ;
- **Réseau** et **Bluetooth** ;
- **Applis** : favoris et masquées ;
- **Notifications** ;
- **Pavage** ;
- **Raccourcis** ;
- **Démarrage avec Windows** ;
- **À propos**.

Chaque page écrit `shell.json`.

---

## Phase 9 : le thème appliqué à Windows

**Branche** : `feature/theme-systeme`.

Ce réglage est désactivable, et chaque cible l'est séparément :
- la couleur d'accent de Windows (`DWMWA_BORDER_COLOR` pour les fenêtres pavées, et l'accent système si une
  méthode documentée existe) ;
- le mode clair ou sombre des applis (`AppsUseLightTheme`, `SystemUsesLightTheme`) ;
- le schéma de Windows Terminal (fragment de `Terminal.cs`, regénéré à chaque changement de schéma) ;
- un fichier de couleurs exporté (JSON, CSS) pour les outils tiers.

---

## Phase 10 : capture et informations de fenêtre

**Branche** : `feature/capture`.

- **La capture de zone** : l'écran est gelé (image figée affichée par Azuria), puis on sélectionne une zone, une
  fenêtre ou un écran. Le résultat va dans le presse-papiers et dans un fichier, avec une notification.
  - On utilise `Windows.Graphics.Capture`.
  - **Refusée si un jeu est au premier plan.**
- **L'enregistrement d'écran** : `Windows.Graphics.Capture` + Media Foundation (H.264). Il se pilote depuis
  utilities, et la liste des enregistrements y est affichée.
- **Window info** : titre, processus, PID, taille, bureau, aperçu (sauf pour un jeu), et les boutons épingler,
  flotter et fermer.

---

## Phase 11 : finition et release

- Un **audit de performance** contre le §0.3, sur les deux machines, avec les mesures dans la PR.
- **L'essai League of Legends + Vanguard** sur la vraie machine : une partie entière avec Azuria lancé. On vérifie
  qu'il ne se passe aucun refus ni avertissement de Vanguard et qu'Azuria disparaît bien en jeu.
- Un **installeur**, par exemple Inno Setup ou MSIX non empaqueté : installation par utilisateur, démarrage avec
  Windows, désinstallation propre qui restaure la barre des tâches, les icônes et le fond.
- La **licence** du dépôt est choisie par le propriétaire, et le README est rédigé.
- La **release `v0.2.0`** suit `docs/git.md` §4 : PR `dev` → `main`, puis tag posé par le propriétaire.

---

## Annexe A : ce qu'on ne fera pas (et pourquoi)

| Fonction Caelestia | Raison |
|---|---|
| Écran de verrouillage d'Azuria | Il exigerait un fournisseur d'identification, c'est-à-dire une DLL chargée par LogonUI. C'est contraire aux règles Vanguard. On ne donne que l'image. |
| Ctrl+Alt+Suppr pour la session | Séquence réservée par Windows. |
| Special workspaces d'Hyprland | Pas d'équivalent sous Windows. Bureaux nommés en P3. |
| Supprimer l'OSD de volume de Windows | Pas d'API documentée. |
| Thème GTK/Qt/Discord… | Remplacé par les cibles Windows de la phase 9. |

## Annexe B : risques connus

| Risque | Parade |
|---|---|
| Structure WorkerW/Progman changée par une mise à jour de Windows | détection des deux structures ; repli : fenêtre au fond de la pile + fond posé par `IDesktopWallpaper` |
| Région de fenêtre incompatible avec la composition Qt | `WS_EX_TRANSPARENT` basculé selon le curseur (phase 0) |
| Mémoire des images 4K | décodage à la taille de l'écran, `cache: false`, l'ancienne image est libérée après le fondu |
| Notifications : événement absent hors paquet | rafraîchissement à l'ouverture de la barre latérale (comportement actuel) ; empaquetage MSIX étudié en phase 11 |
| Hook clavier retiré par Windows (délai dépassé) | traitement minimal dans le callback, réinstallation sur détection |
| Parsec fausse le jugement du flou | jugement sur le portable ou sur l'écran physique (mémoire du projet) |

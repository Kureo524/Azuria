# Veille : Caelestia, module par module, et son équivalent sous Windows

> État au 1er décembre 2026 : `caelestia-dots/shell` v2.5.0 (septembre 2026), dernier push le 29 novembre 2026,
> environ 13 600 étoiles.
> **Sources** :
> - le README et la doc de configuration de `caelestia-dots/shell`, `caelestia-dots/caelestia` et
>   `caelestia-dots/cli` ;
> - la liste des dossiers du dépôt (noms des modules) ;
> - la vidéo officielle et les captures de forks (pack `References/caelestia-references.zip`, voir son
>   `INDEX.md`).
>
> **Aucun fichier source de Caelestia n'a été lu pour en tirer du code.** Les trois dépôts sont sous
> **GPL-3.0**, et Azuria est une réécriture sans reprise de code (règle de salle blanche, `CLAUDE.md`).

## 1. Ce qu'est Caelestia

C'est un shell de bureau pour Hyprland (Wayland), écrit en QML sur Quickshell, avec un greffon C++/Qt. On le
reconnaît à quatre traits :

- **Un cadre continu** autour de chaque écran (~10 px, coins intérieurs arrondis ~25 px). Tous les panneaux
  **sortent de ce cadre** comme des tiroirs. Là où un tiroir rejoint le cadre, les congés sont concaves : le
  tiroir et le cadre forment une seule forme qui se déforme pendant l'animation.
- **Material You** : toutes les couleurs sont calculées depuis le fond d'écran (schéma « dynamic »), avec des
  variantes M3 et un mode clair/sombre. Le thème est poussé vers le terminal, GTK, Qt, Discord, etc.
- **Le mouvement Material 3 « expressive »** : les tailles et positions s'animent ensemble, avec des courbes
  emphasized et des ressorts légèrement dépassants. Rien ne se contente d'apparaître en fondu.
- **Des surfaces opaques par défaut.** La transparence est une option (`appearance.transparency`, éteinte par
  défaut).

Une **CLI `caelestia`** pilote le tout : `shell`, `toggle`, `scheme`, `wallpaper`, `screenshot`, `record`,
`clipboard`, `emoji`, `resizer`. Elle passe par l'IPC du shell.

## 2. Les modules et leur équivalent sous Windows

La faisabilité est notée ✅ (API documentée connue), 🟡 (faisable avec réserve) ou ❌ (impossible ou écarté). La
priorité va de P1 (indispensable au quotidien) à P3 (plus tard).

### 2.1 Cadre et tiroirs (`drawers`)

- **Caelestia** : une surface plein écran par moniteur, qui porte le cadre et tous les tiroirs. Elle a des
  régions d'entrée (le reste de l'écran laisse passer les clics) et des « exclusions » qui réservent la place du
  cadre aux fenêtres.
- **Windows** ✅ **P1** : une fenêtre Qt transparente plein écran par moniteur, au-dessus des autres et sans
  activation. La région de fenêtre sert à laisser passer les clics, et une AppBar réserve la place
  (`Native/AppBar.cs` le fait déjà).
- **Point critique** : tout doit disparaître devant un jeu en plein écran **et** devant un jeu en fenêtre.

### 2.2 Barre (`bar`) : verticale, à gauche

Elle est permanente, ou révélée au survol (`bar.persistent`, `showOnHover`). Ses éléments, de haut en bas :

| Élément | Caelestia | Windows | |
|---|---|---|---|
| Logo de l'OS | ouvre le lanceur | idem | ✅ P1 |
| Bureaux | 5 affichés, forme par bureau, fond « occupé », indicateur actif qui glisse en se déformant, icônes des fenêtres, molette pour changer | bureaux virtuels de Windows (`Native/VirtualDesktops.cs`) ; le passage direct à un bureau reste limité (Ctrl+Win+flèches) | 🟡 P1 |
| Fenêtre active | titre vertical, popout avec aperçu | `GetForegroundWindow` + `DwmRegisterThumbnail`, sans viser les jeux | ✅ P1 |
| Zone de notification | icônes, menu | `Native/TrayHost.cs` (fausse `Shell_TrayWnd`, déjà rodée) | ✅ P1 |
| Horloge | heures et minutes en colonne | idem | ✅ P1 |
| Icônes d'état | verrouillage, son, micro, disposition clavier, réseau, Bluetooth, batterie | Core Audio, `GetKeyboardLayout`, NLM et WLAN, `Windows.Devices.Radios`, `GetSystemPowerStatus` | ✅ P1 |
| Alimentation | ouvre le menu session | idem | ✅ P1 |

Les **popouts** sont des tiroirs secondaires collés à la barre, en face de l'icône survolée. Il y en a pour la
fenêtre active, le son, le réseau (liste et mot de passe Wi-Fi), le Bluetooth, la batterie, le menu de la zone de
notification et la disposition clavier.
- Sous Windows : Wi-Fi avec `Windows.Devices.WiFi` ✅, appairage Bluetooth avec
  `Windows.Devices.Enumeration` 🟡, disposition clavier avec `ActivateKeyboardLayout` ✅. **P1** pour son, réseau
  et batterie, **P2** pour le reste.

### 2.3 Tableau de bord (`dashboard`) : collé en haut

Il s'ouvre au survol du bord haut ou par raccourci. Il a des onglets à icône + libellé, avec un indicateur sous
l'onglet actif.

| Onglet | Contenu | Windows | |
|---|---|---|---|
| Dash | utilisateur (photo, OS, uptime), date et heure, calendrier du mois, petite météo, média (progression circulaire, contrôles), ressources (jauges CPU, mémoire, stockage) | photo du compte Windows (`AccountPicture`), GSMTC (`Native/MediaSession.cs`), PDH (`Native/SystemStats.cs`) | ✅ P1 |
| Media | pochette, visualiseur, détails, paroles synchronisées | GSMTC + WASAPI loopback pour le visualiseur ; paroles par fichiers `.lrc` locaux | ✅ / 🟡 P2 |
| Performance | carte « héros » CPU/GPU, mémoire, stockage, réseau (débits), batterie | PDH, `GetDiskFreeSpaceEx`, `GetIfTable2` | ✅ P2 |
| Weather | ville, date, lever/coucher, température, humidité, ressenti, vent, prévisions 7 jours | Open-Meteo (`Native/Weather.cs`) | ✅ P2 |

### 2.4 Lanceur (`launcher`) : collé en bas

Il s'ouvre par **appui-relâche de Super**. La liste est en haut et le champ de recherche en bas (« Type ">" for
commands »). Il affiche 7 résultats et 9 fonds au maximum, avec une recherche floue réglable par catégorie.

| Mode | Caelestia | Windows | |
|---|---|---|---|
| Applis | nom, description, icône, favoris, applis masquées | menu Démarrer, `shell:AppsFolder`, Steam, Epic et Riot (`Native/Catalog.cs`) | ✅ P1 |
| `>` actions | calc, scheme, wallpaper, variant, random, light, dark, shutdown, reboot, logout, lock, sleep, settings | idem ; les actions « dangereuses » sont désactivées par défaut | ✅ P1 |
| Calculatrice | Qalc | évaluateur maison (expressions, unités simples) | ✅ P2 |
| Fonds | carrousel, aperçu en direct | carrousel ; aperçu dessiné par Azuria, **sans** passer par l'Explorateur | ✅ P1 |
| Schémas et variantes | liste des schémas, puis des variantes M3 avec aperçu de couleurs | material-color-utilities | ✅ P1 |
| Presse-papiers, émojis | via fuzzel + cliphist (raccourcis Super+V, Super+.) | `Clipboard.GetHistoryItemsAsync` (historique Windows) ; liste d'émojis embarquée. Super+V et Super+. sont pris par Windows, donc on change de raccourci | 🟡 P2 |

### 2.5 Barre latérale (`sidebar`) et notifications (`notifications`)

- **Popups de notification** : elles expirent en 5 s (2 s en plein écran), les groupes affichent 3 aperçus, et
  Ctrl+Alt+C efface tout.
- **Sidebar** (Super+N) : le dock de notifications groupées par appli, avec actions.
- **Windows** :
  - lire et effacer avec `UserNotificationListener` 🟡 : il faut le consentement de l'utilisateur, et
    l'événement ne se déclenche pas toujours hors paquet (déjà constaté dans `Native/Notifications.cs`) ;
  - **les bannières de Windows ne peuvent pas être remplacées proprement** : on peut afficher les nôtres, mais
    les couper chez Windows demande un réglage par appli ou le mode Ne pas déranger. C'est à essayer, puis à
    trancher avec le propriétaire.
- **P1** pour le dock, **P2** pour les popups.

### 2.6 Utilities (coin bas-droit)

- Des toasts (4 au maximum).
- Des bascules : Wi-Fi, Bluetooth, micro, réglages, mode jeu, Ne pas déranger, VPN.
- L'enregistrement d'écran avec la liste des enregistrements, et l'inhibition de veille.
- **Le mode jeu de Caelestia coupe animations, flou, ombres, arrondis et marges.**
- **Windows** :
  - bascules : radios ✅, micro par Core Audio ✅, Ne pas déranger par focus assist 🟡 (pas d'API publique
    stable ; à essayer), VPN par `rasapi` 🟡 ;
  - inhibition de veille : `SetThreadExecutionState` ✅ ;
  - enregistrement : `Windows.Graphics.Capture` + Media Foundation ✅.
- **P1** pour les bascules, **P3** pour l'enregistrement.

### 2.7 OSD (`osd`)

Il s'affiche sur le bord droit pour le volume, la luminosité et, en option, le micro, et se masque après 2 s.
- **Windows** ✅ **P1** : on utilise `IAudioEndpointVolumeCallback` (événementiel, au lieu du sondage à 200 ms
  actuel) et la luminosité WMI (écran interne). Le DDC/CI pour les écrans externes est 🟡 P3.
- L'OSD de Windows reste affiché en plus (il n'y a pas d'API pour le masquer), ce qui est à signaler.

### 2.8 Session (`session`)

Le menu : déconnexion, extinction, hibernation, redémarrage.
- **Windows** ✅ **P1** : `ExitWindowsEx`, `SetSuspendState`, `LockWorkStation` (`Native/Session.cs`).
- **Ctrl+Alt+Suppr est réservé par Windows** (séquence sécurisée) : on prend un autre raccourci.

### 2.9 Fond et bureau (`background`)

- **Caelestia** : il dessine lui-même le fond d'écran, avec une transition. En option, une horloge de bureau
  (bas-droite, ombre, fond) et un visualiseur audio (60 barres).
- **Windows** ✅ **P1** : une fenêtre d'Azuria dans le **WorkerW** de l'Explorateur, derrière les icônes, ce que
  le propriétaire a autorisé le 1er décembre 2026.
  - Le fondu est fait par Azuria.
  - L'image est donnée **une fois** à Windows (`IDesktopWallpaper`, en tâche de fond) pour l'écran de
    verrouillage et les bureaux virtuels.
  - Horloge et visualiseur en **P2**.

### 2.10 Capture (`areapicker`)

- **Caelestia** : Print fait une capture ; Super+Shift+S gèle l'écran puis sélectionne une zone. L'édition passe
  par swappy.
- **Windows** 🟡 **P3** :
  - on utilise `Windows.Graphics.Capture`, ou BitBlt de l'écran ;
  - on ne capture **jamais** un jeu protégé : c'est la règle Vanguard, et la capture est refusée quand un jeu est
    au premier plan ;
  - Win+Shift+S est pris par Windows, donc on change de raccourci ou on laisse l'outil Capture de Windows.

### 2.11 Window info (`windowinfo`)

Aperçu, détails et boutons pour la fenêtre active.
- **Windows** ✅ **P3** : titre, processus, PID, taille, bureau. L'aperçu passe par une miniature DWM, jamais pour
  un jeu.

### 2.12 Nexus : l'application de réglages

Pages : à propos, applis, audio (volume par appli), Bluetooth (appairage), langue et région, réseau (Wi-Fi,
Ethernet, VPN), panneaux (barre, tableau de bord, lanceur, sidebar, utilities), services (notifications), fond et
style (fonds par catégorie, couleurs).
- **Windows** ✅ **P2** : chaque page écrit `shell.json`. Ce qui relève de Windows (Wi-Fi, Bluetooth, langue)
  renvoie si besoin vers les Paramètres Windows.

### 2.13 Verrouillage (`lock`) et veille (`idle`)

- **Caelestia** : écran de verrouillage complet (horloge, média, notifications, météo, PAM, empreinte), plus une
  veille en étapes (verrouillage à 3 min, écran éteint à 5 min, mise en veille à 10 min).
- **Windows** ❌ : **on ne remplace pas l'écran de verrouillage.** Il faudrait un fournisseur d'identification,
  c'est-à-dire une DLL chargée par LogonUI, donc par un processus système, ce qui est contraire aux règles
  Vanguard. On se limite à lui donner l'image du fond (`LockScreen.SetImageFileAsync`). La veille reste celle de
  Windows.

### 2.14 Batterie et thème appliqué au système

- **Alertes batterie** à 20, 10 et 5 % ✅ P2.
- **Thème appliqué au système** (Caelestia : terminal, GTK, Qt, Discord, btop…). Équivalents Windows ✅ P2 :
  - couleur d'accent Windows ;
  - mode clair/sombre des applis (`AppsUseLightTheme`) ;
  - schéma de Windows Terminal (fragment déjà écrit par `Native/Terminal.cs`) ;
  - bordure DWM des fenêtres pavées (`DWMWA_BORDER_COLOR`).

### 2.15 Ce qui n'existe pas chez Caelestia mais qu'Azuria doit fournir

Hyprland gère le pavage, les bureaux et les raccourcis ; sous Windows, c'est à Azuria de le faire.
- Le pavage (`Native/Tiler.cs`, dwindle).
- Le masquage de la barre des tâches et des icônes du bureau (`Native/Taskbar.cs`, `Native/DesktopIcons.cs`).
- Les raccourcis globaux (`Native/StartKey.cs`, hook clavier bas niveau, sans injection).
- Les « **special workspaces** » d'Hyprland (bureau de musique, de communication, de tâches qu'on fait
  apparaître) ❌ : ils n'ont pas d'équivalent. À la place, on propose des bureaux nommés, en P3.

## 3. Le langage visuel à retenir (d'après les références)

- **Surfaces** : opaques, dans le rôle `surface`/`surfaceContainer` du schéma M3. Les cartes sont un ton
  au-dessus (`surfaceContainerHigh`). L'élément actif est en `primary` / `primaryContainer`.
- **Formes** : de grands arrondis (échelle M3 de 4 à 48), des pastilles `full` pour les boutons et indicateurs, et
  les congés concaves cadre ↔ tiroir.
- **Typographie** :
  - une sans-serif arrondie (Google Sans Flex, axe `ROND`) pour le texte ;
  - Rubik pour l'horloge et les chiffres de la barre ;
  - une mono à ligatures (CaskaydiaCove Nerd Font) ;
  - les icônes en **Material Symbols Rounded**, qui est une police variable.
- **Mouvement** : courbes M3 *emphasized* pour les entrées, *standard* pour les petits changements, et ressorts
  *expressive* pour les déplacements, sur des durées de 200 à 600 ms. **On anime la taille, pas seulement
  l'opacité** : le tiroir grandit depuis le cadre.
- **Détails qui font le « feeling »** :
  - le tiroir et le cadre ne font qu'un pendant l'animation ;
  - l'indicateur de bureau actif s'étire avant de se rétracter vers sa nouvelle place ;
  - le changement de schéma de couleurs s'anime ;
  - le survol des bords se déclenche après un petit seuil.

Les valeurs exactes (jetons M3) sont dans `docs/da.md`.

## 4. Raccourcis de Caelestia et adaptation Windows

| Caelestia | Action | Windows (proposition) |
|---|---|---|
| Super (appui-relâche) | lanceur | idem (déjà fait par `StartKey`) |
| Super+N | sidebar | idem : Windows 11 s'en sert pour ses notifications, Azuria l'intercepte (hook bas niveau) |
| Super+K | tous les panneaux | idem |
| Ctrl+Alt+Suppr | session | **impossible** : Super+Échap |
| Super+L | verrouiller | idem (c'est celui de Windows) |
| Print / Super+Shift+S | capture | Print (si l'outil Capture de Windows est désactivé) / Super+Shift+X |
| Super+V / Super+. | presse-papiers / émojis | pris par Windows : passent par le lanceur (`>clip`, `>emoji`) |
| Ctrl+Super+Alt+R | redémarrer le shell | idem |

Les raccourcis Super+lettre que Windows réserve se contournent par le hook bas niveau déjà en place. C'est à
faire avec retenue, et jamais quand un jeu est au premier plan.

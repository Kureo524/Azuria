# Choix de technologie

> Décision du propriétaire le 1er décembre 2026. Elle remplace celle du 11 novembre (C# .NET 8 + WebView2).
> Le plan d'exécution est dans `docs/plan-refonte.md`.

## La décision

**Azuria est réécrit en C++20 avec Qt 6.10 : interface en Qt Quick (QML), cœur natif en Win32 et C++/WinRT.**

> Qt 6.10 plutôt que 6.8 LTS : les correctifs open source de la 6.8 s'arrêtent à 6.8.3 (les suivants sont
> réservés aux licences commerciales). Vérifié pendant la phase 0 (1er décembre 2026).

- **Interface : Qt Quick / QML**, rendue par le RHI Direct3D 11 de Qt.
  - Le graphe de scène est sur GPU, avec un fil de rendu dédié, et **rien n'est redessiné au repos**.
  - Animations : `Behavior`, `NumberAnimation` et `Easing.BezierSpline`, pour que les courbes Material 3 soient
    exactes.
  - Formes : `Shape`/`ShapePath` pour les congés concaves, et `MultiEffect` pour les ombres et le flou interne.
  - Modules autorisés : QtQuick, QtQuick.Shapes, QtQuick.Effects et QtQuick.Controls (style *Basic*).
  - **Interdits** : QtWebEngine, Qt Multimedia (le visualiseur passe par WASAPI en C++) et tout module lourd non
    justifié.
- **Cœur natif : C++20, Win32 et C++/WinRT** (fourni avec le SDK Windows).
  - Chaque service (son, réseau, média, notifications…) est un `QObject` exposé au QML. Ses `Q_PROPERTY` émettent
    un signal **quand Windows signale un changement**, au lieu d'être sondés en boucle.
  - Toutes les API sont documentées : **aucun pilote, aucune injection** (`CLAUDE.md`).
- **Le modèle de fenêtres**, validé par la phase 0 (`prototypes/qt-tiroirs/README.md`). Le modèle de Caelestia,
  une fenêtre plein écran par moniteur, **ne se transpose pas** : une fenêtre Qt porte deux tampons de sa taille
  (32 Mo en 2560×1600), même presque vide.
  - **Le cadre** de chaque écran est dessiné par le compositeur de Windows (`Windows.UI.Composition`), sur une
    fenêtre sans tampon et transparente aux clics. Il ne coûte presque rien.
  - **Chaque tiroir** est une fenêtre Qt à sa taille, transparente (D3D11 + DirectComposition), au-dessus des
    autres et jamais activée. Le panneau glisse dans une fente découpée : rien n'est recalculé pendant
    l'animation, et on ne déplace jamais une fenêtre image par image.
  - **Tiroir rangé = fenêtre Qt masquée** (phase 2, mesuré le 2 décembre 2026). Une fenêtre Qt visible coûte
    ~18 Mo même vide : son périphérique Direct3D. Quatre tiroirs toujours visibles faisaient 94 Mo au repos sur un
    seul écran. Rangée, la fenêtre est donc masquée. Une petite fenêtre Win32 sans rendu (`Trigger`, dans
    `src/shell/frame/frames.cpp`) guette le curseur sur la bande du cadre et fait sortir le tiroir.
    - **Froide** (elle rend son périphérique une fois masquée) : ~32 ms avant la première image, et une image
      perdue au départ. C'est le cas des tiroirs ouverts au clavier ou par commande.
    - **Chaude** (`setPersistentGraphics`) : ~1,2 ms, aucune image perdue, ~14 Mo. C'est le cas des tiroirs qui
      s'ouvrent au survol, préparés dès le démarrage.
  - **La région** de la fenêtre sortie laisse passer les clics hors du tiroir et de la bande du cadre.
  - **La réservation des bords** : une barre d'application Windows (`SHAppBarMessage`) par bord et par écran,
    de l'épaisseur du cadre (`src/core/appbar.*`). Elle est levée devant un jeu.
- **Le pavage** (`src/core/tiler.*`) : porté du premier Azuria, sans sondage. Le focus qui suit la souris écoute
  les déplacements du curseur (`EVENT_OBJECT_LOCATIONCHANGE`, `OBJID_CURSOR`) et attend 100 ms d'arrêt. Le
  passage d'une fenêtre pavée en plein écran est suivi par `GameGuard`. L'animation fait glisser des miniatures
  DWM (`standins.*`), cadencées par `DwmFlush` dans un fil à part, avec le ressort `spatialDefault`. Tous les
  crochets sont retirés devant un jeu.
  - **Boucle de rendu `threaded` obligatoire** : la boucle `basic` plafonnait à ~60 i/s avec des à-coups.
  - **Placement natif** : le rectangle physique de l'écran, avec son HMONITOR. Les coordonnées logiques de Qt sont
    fausses avec des écrans à échelles différentes.
- **Le fond d'écran** : au repos, c'est Windows qui l'affiche, avec la même image pour **tous** les bureaux
  virtuels, car c'est ce fond que montre l'animation Ctrl+Win+flèche.
  - L'API documentée `IDesktopWallpaper` ne change que le bureau courant. Pour les autres, on passe par
    `IVirtualDesktopManagerInternal::UpdateWallpaperPathForAllDesktops`, un appel COM non documenté vers
    l'Explorateur, ignoré s'il est introuvable.
  - Pour un changement, une fenêtre neuve fait le fondu derrière les icônes (WorkerW, texture BC7 en cache), puis
    elle est détruite.
- **Flou optionnel** : le pinceau HostBackdrop de `Windows.UI.Composition`, dans la fenêtre du cadre, découpé à la
  forme du cadre et du tiroir. Il est synchronisé sur les images présentées par Qt (voir `docs/flou-windows.md`).
- **Mouvement** : les mouvements de Caelestia sont des **ressorts** M3 Expressive, confirmés sur sa vidéo. Ils
  sont calculés en C++ et fournis au QML comme courbes d'easing.
- **Couleurs** : `material-color-utilities` (C++, Google, Apache-2.0), vendorisé dans `third_party/`.

## Pourquoi

Le propriétaire demande un shell **qui ne fait pas ramer le PC** et le *feeling* exact de Caelestia.

1. **La cause des ralentissements actuels est l'architecture, pas seulement le langage.**
   - 8 WebView2 vivants, donc 8 rendus Chromium.
   - Des minuteurs permanents à 30, 50, 200 et 500 ms.
   - Des animations par `SetWindowPos` image par image, avec une région recalculée à chaque image.
   - Des images en base64 dans le JSON.

   Le nouveau modèle corrige tout cela, quel que soit le langage.
2. **Le langage décide de la mémoire et de la qualité du mouvement.** Qt Quick est le moteur qui sait le mieux
   faire des tailles et des formes animées avec des courbes M3, et c'est celui que Caelestia utilise. En C++, il
   n'y a pas de runtime ni de ramasse-miettes.

| Option | RAM au repos (ordre de grandeur) | Verdict |
|---|---|---|
| **C++ + Qt 6 / QML** | ~50–80 Mo | **Retenu** : le meilleur moteur d'animation et léger. Prix à payer : le cœur natif est réécrit en C++. |
| C# + Avalonia (Native AOT) | ~60–100 Mo | Il gardait le code C#, mais il est plus lourd et son moteur d'animation est moins riche. |
| Rust/C++ sans boîte à outils (DirectComposition + Direct2D) | ~15–30 Mo | Il faudrait écrire un moteur d'interface : beaucoup trop long, et risqué pour les animations. |
| Garder C# + WebView2 | 300 Mo et plus | C'est la cause des ralentissements. |

**Budget mesuré à chaque phase** :
- moins de **80 Mo** de mémoire privée au repos ;
- **~0 % CPU** au repos ;
- aucun minuteur sous 250 ms hors animation visible ;
- animations à la fréquence de l'écran sur la carte graphique intégrée du portable.

## Licences

- **Qt** : open source sous LGPL-3.0, **lié dynamiquement** (les DLL Qt sont livrées à côté de l'exe, via
  `windeployqt`). Azuria reste libre du choix de sa licence, qui n'est pas encore décidée.
- **material-color-utilities** : Apache-2.0.
- **Polices** : Google Sans Flex (OFL), Rubik (OFL), Material Symbols Rounded (Apache-2.0), CaskaydiaCove Nerd
  Font (OFL). On les télécharge depuis leur source officielle, **jamais** depuis le dépôt de Caelestia.
- **Caelestia (GPL-3.0)** : on n'en reprend **aucun** fichier (règle de salle blanche, `CLAUDE.md`).

## Outils de build

- **Compilateur** : MSVC (Visual Studio 2022 Build Tools, charge de travail « Desktop C++ » et SDK Windows 11).
  Ils sont installés par winget, avec l'accord du propriétaire.
- **Qt 6.10.3** (`win64_msvc2022_64`, avec les modules `qtshadertools` et `qtimageformats`), installé par
  `aqtinstall` :
  ```sh
  pip install aqtinstall
  aqt install-qt windows desktop 6.10.3 win64_msvc2022_64 -m qtshadertools qtimageformats -O <dossier de Qt>
  ```
  La version minimale est dans `CMakeLists.txt` (`find_package(Qt6 6.10 ...)`), la version exacte dans la CI.
- **CMake + Ninja**, qui viennent avec les Build Tools.
- **CI** : `jurplel/install-qt-action`, puis configuration, build, `ctest` et `windeployqt`. L'artefact est
  `azuria-win-x64`.
- **Tests** : Qt Test, lancés par CTest.

## Structure du dépôt (cible)

```
CMakeLists.txt            projet racine
src/core/                 services C++ (Win32, C++/WinRT), sans QML
src/shell/                exe Azuria : main, fenêtres, enregistrement des types QML
src/shell/qml/            modules QML (Bar/, Dashboard/, Launcher/, Sidebar/, Osd/, Session/, Background/…)
src/shell/assets/         polices, icônes, logo
src/cli/                  azuria.exe en mode CLI (même exe, ou petit exe séparé) → IPC par tube nommé
tests/                    Qt Test
third_party/              material-color-utilities (vendorisé, licence à côté)
prototypes/               bancs d'essai jetables
src/Azuria.Shell/         ancien shell C#/WebView2 : référence fonctionnelle, supprimé en phase 7
```

L'ancien code de `src/Azuria.Shell/Native/` sert de **spécification** au nouveau cœur C++ : mêmes API Windows,
mêmes pièges déjà corrigés par les PR #5 à #18.

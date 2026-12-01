# Choix de technologie

> Décision du propriétaire le 1er décembre 2026. Elle remplace celle du 11 novembre (C# .NET 8 + WebView2).
> Le plan d'exécution est dans `docs/plan-refonte.md`.

## La décision

**Azuria est réécrit en C++20 avec Qt 6.8 LTS : interface en Qt Quick (QML), cœur natif en Win32 et
C++/WinRT.**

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
- **Une fenêtre par moniteur, comme Caelestia.**
  - C'est une fenêtre Qt transparente plein écran, au-dessus des autres, sans activation ni entrée dans la barre
    des tâches. Elle porte le cadre et tous les tiroirs.
  - Les tiroirs s'animent **dans** la fenêtre ; on ne déplace jamais une fenêtre image par image.
  - La région de fenêtre laisse passer les clics hors des tiroirs. Elle est mise à jour au début et à la fin d'une
    animation (enveloppe maximale), pas à chaque image.
- **Transparence** : pour une fenêtre translucide, le RHI D3D11 de Qt 6.8 passe par DirectComposition
  (`dcompDevice` et `dcompVisual` dans `qrhid3d11.cpp`). La phase 0 le confirme sur la machine.
- **Flou optionnel** : le pinceau HostBackdrop de `Windows.UI.Composition`, en C++/WinRT, sur une fenêtre de
  surface placée sous la fenêtre Qt. C'est le principe actuel de `ScreenSurface`/`GlassSurface`, voir
  `docs/flou-windows.md`. Les formes sont transmises au changement d'état seulement.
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
- **Qt 6.8 LTS** (`win64_msvc2022_64`, avec le module `qtshadertools`), installé par `aqtinstall` :
  ```sh
  pip install aqtinstall
  aqt list-qt windows desktop                      # prendre le dernier correctif 6.8.x
  aqt install-qt windows desktop 6.8.<x> win64_msvc2022_64 -m qtshadertools -O C:\Qt
  ```
  La version exacte est figée dans `CMakeLists.txt` (`find_package(Qt6 6.8 ...)`) et dans la CI.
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

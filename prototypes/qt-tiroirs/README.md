# Banc d'essai Qt : phase 0 de la refonte

> Phase 0 de `docs/plan-refonte.md` : prouver, avant d'écrire le shell, que Qt tient les points risqués.
> C'est un banc d'essai **jetable** ; rien ici n'engage le futur shell, sauf les méthodes validées.
> Les mesures ont été prises le 1er décembre 2026 sur le portable du propriétaire : Radeon intégrée + RTX 3060,
> un écran 1920×1080 à 144 Hz et 125 %, Windows 11 build 26300.

## Ce que montre le banc d'essai

L'architecture a été revue le 1er décembre 2026, après les retours du propriétaire (voir plus bas).

- **Le cadre** (10 px, rayon 25) est dessiné par le compositeur de Windows (`FrameSurface` :
  Windows.UI.Composition sur une fenêtre sans tampon, transparente aux clics). Il ne coûte presque rien en
  mémoire.
- **Le tiroir** du haut est une fenêtre Qt **à la taille du tiroir**. Le panneau, déjà à sa taille, **glisse**
  depuis le bord avec son contenu, comme le tableau de bord de Caelestia (vidéo de référence analysée à 60 i/s).
  - Il s'ouvre dès que le curseur touche la bande du cadre en face de lui, sans délai, comme chez Caelestia.
  - Mouvement : un **vrai ressort** M3 Expressive « spatial default » (raideur 700, amortissement 0,9), calculé
    en C++ (`Native::spring`), à l'aller comme au retour.
  - Mesuré sur la vidéo de Caelestia à 60 i/s : 20 / 55 / 80 / 93 / 99 % du trajet à 33 / 66 / 100 / 133 /
    166 ms. Ce ressort donne 23 / 55 / 79 / 91 / 97 %.
  - Une courbe de Bézier ne fait qu'approcher ce mouvement : la première version démarrait trop lentement.
  - Rien n'est recalculé pendant l'animation : le panneau se déplace dans une fente découpée, et les congés
    concaves sont des formes fixes mises à l'échelle.
- **Le fond** :
  - au repos, c'est **Windows qui l'affiche** : on lui donne la même image, **pour tous les bureaux virtuels**.
    `IDesktopWallpaper`, l'API documentée, ne change que le bureau courant. Pour les autres, on passe par
    `IVirtualDesktopManagerInternal::UpdateWallpaperPathForAllDesktops`, le service de l'Explorateur qu'utilisent
    les Paramètres :
    - c'est un appel COM, rien n'est chargé dans l'Explorateur ;
    - l'interface n'est **pas documentée** : identifiant et ordre des méthodes de Windows 11 24H2+, d'après le
      projet MIT MScholtes/VirtualDesktop ;
    - si l'interface n'est pas trouvée, on s'en passe ;
  - pour un changement, une fenêtre transparente **neuve** est créée derrière les icônes (WorkerW) et y fait le
    fondu du nouveau fond (600 ms, texture BC7 en cache) ;
  - Windows reçoit ensuite l'image, puis la fenêtre est **détruite**.
  - Deux variantes ont échoué :
    - masquer puis remontrer la fenêtre : Qt la replaçait à sa façon, et le fond du deuxième écran se
      retrouvait sur le premier ;
    - la garder réduite à 1 pixel : 12 Mo de plus par écran.
- **`--flou`** : le cadre et le tiroir passent en mode transparent (teinte à 85 % sur le flou de Windows). La
  forme du flou suit le tiroir et est appliquée après chaque image présentée par Qt.

## Résultats

Les mesures ont été prises sur le portable : écran 1 en 1920×1080 à 144 Hz et 125 %, écran 2 en 2560×1600 à
150 %, à gauche.

| Point | Résultat |
|---|---|
| Fluidité du tiroir | ✅ **144 i/s stables** : 6,9 ms en moyenne entre deux images, pire 7–16 ms, sur 3 ouvertures et fermetures |
| Mémoire privée au repos, **deux écrans** | ✅ **53–56 Mo**. Le budget est de 80 Mo ; la première version faisait 131 Mo sur ce montage. |
| Mémoire pendant un changement de fond | environ 114 Mo pendant 2 à 3 s, puis retour à 56 Mo |
| CPU au repos | ✅ ~0 % |
| Deuxième écran (échelle différente, coordonnées négatives) | ✅ tiroir centré ; fond placé avec le rectangle physique de l'écran (HMONITOR), plus avec les coordonnées logiques de Qt |
| Coutures cadre / tiroir | ✅ invisibles : géométrie alignée sur des pixels physiques entiers, et une rangée de recouvrement en mode opaque |
| Changement de bureau virtuel (Ctrl+Win+flèche) | ✅ même fond pendant toute l'animation. Le journal relit le fond de chaque bureau dans l'Explorateur. Cadre et tiroir présents sur tous les bureaux. |
| Changement de fond | ✅ fondu sur les deux écrans, sans flash ; 4 changements espacés et 7 changements rapides (1,2 s) de suite : état final cohérent, fenêtres masquées |
| Clics qui traversent | ✅ région de la fenêtre de tiroir : la bande déclencheur quand il est rangé, toute la fenêtre quand il est sorti |
| GPU | ✅ Radeon intégrée |

### Ce qu'on a appris (et qui vaut pour le vrai shell)

1. **Une fenêtre Qt plein écran coûte deux tampons de la taille de l'écran**, même si elle est presque vide :
   16 Mo en 1920×1080, 32 Mo en 2560×1600.
   - D'où : un cadre dessiné par le compositeur, une fenêtre par tiroir à sa taille, et pas de fenêtre de fond au
     repos.
   - Le « une seule fenêtre plein écran par moniteur » de Caelestia **ne se transpose pas** sous Windows.
2. **La boucle de rendu `threaded` est indispensable.**
   - La boucle `basic` (toutes les fenêtres dans le fil principal) plafonnait à ~60 i/s avec des à-coups
     (16 ms en moyenne, pire 39 ms) : c'était le « pas smooth du tout ».
   - Partager un périphérique D3D11 entre fenêtres impose `basic` : abandonné.
3. **Recalculer une forme `Shape` à chaque image est trop cher.** Il faut animer des transformations (position,
   échelle) et des découpes.
4. **Le fond de Windows doit toujours être le même que celui d'Azuria, sur tous les bureaux** : c'est lui que
   Windows montre pendant l'animation de changement de bureau. L'API documentée ne suffit pas (voir plus haut).
6. **Les mouvements de Caelestia sont des ressorts M3**, pas des courbes de Bézier.
5. **Fond compressé en BC7** (fenêtre de fond, pendant le fondu) :
   - une texture RGBA coûte ~2,8 fois sa taille en mémoire privée, et le BC7 est 4 fois plus petit ;
   - Qt Quick ne lit pas le BC7 depuis un KTX : la texture est créée sur le périphérique D3D11 de la fenêtre,
     puis importée (`QRhiTexture::createFrom`).

## Pièges notés

- **La capture d'écran GDI ne voit pas les fenêtres DirectComposition.** Pour capturer, il faut ffmpeg
  `ddagrab` (Desktop Duplication) :
  `ffmpeg -f lavfi -i ddagrab=output_idx=0:framerate=5 -frames:v 1 -vf "hwdownload,format=bgra" out.png`
- **Une propriété QML qui commence par `on` + majuscule** (`onSurface`) est prise pour un gestionnaire de
  signal. Les rôles M3 `on*` devront être nommés autrement dans le QML.
- **Un élément d'opacité 0 n'est pas synchronisé par Qt** : sa texture n'est jamais créée. Le calque suivant du
  fondu part donc de 0,001.
- **Depuis Qt 6.10**, les modules privés (`GuiPrivate`, pour QRhi) doivent être demandés explicitement dans
  `find_package`.
- **QScreen::name()** ne donne pas toujours le nom de périphérique (« Display » pour le deuxième écran). Pour
  Win32, il faut passer par `QNativeInterface::QWindowsScreen::handle()` (HMONITOR).
- **`persistentGraphics` et `persistentSceneGraph`** ne sont pas des propriétés QML : on les règle en C++
  (`setPersistentGraphics(false)`).
- **En PowerShell**, `script.ps1 -1280` lit `-1280` comme un nom d'option : il faut des paramètres nommés.
- **`Qt.application.screens` donne des `QQuickScreenInfo`, pas des `QScreen`.** Pour les passer au C++, on
  retrouve le `QScreen` par sa position (`toScreen`).
- **Ne jamais masquer puis remontrer une fenêtre Qt reparentée dans l'Explorateur** : Qt lui réapplique sa
  propre géométrie de fenêtre de premier niveau.
- **Une demande de vidage de texture faite pendant que la fenêtre est masquée** reste en attente. Elle ne doit pas
  annuler l'image suivante : c'était la cause de « Fond suivant » qui échouait une fois sur deux.
- **L'ancien Azuria** (`build\Azuria.exe`, lancé au démarrage de Windows) masque la barre des tâches et les
  icônes, et ouvre son tableau de bord sur le même bord. Il faut le fermer pendant les essais :
  `build\Azuria.exe --quitter`.

## Compiler et lancer

Prérequis : Visual Studio 2022 Build Tools (C++, SDK Windows 11) et Qt 6.10.3 `msvc2022_64`, avec les modules
`qtshadertools` et `qtimageformats`.

Pour installer Qt :

```sh
pip install aqtinstall
aqt install-qt windows desktop 6.10.3 win64_msvc2022_64 -m qtshadertools qtimageformats -O <dossier de Qt>
```

- **Pourquoi Qt 6.10 et pas 6.8** : les correctifs open source de la 6.8 s'arrêtent à 6.8.3, et `aqt` ne
  liste pas encore les 6.11 et 6.12.
- **Compiler** : `build.cmd`, à lancer depuis PowerShell ou cmd, pas depuis bash. Il produit
  `out\deploy\qt-tiroirs.exe`.
- **Lancer** : `out\deploy\qt-tiroirs.exe`. Options :
  - `--flou` : mode transparent ;
  - `--contraste` : cadre clair, pour juger la forme ;
  - `--sans-fond`, `--sans-cadre`, `--fond-vide` : pour mesurer une fenêtre seule.
- **Variables de mesure** : `AZURIA_SANS_PARTAGE`, `AZURIA_SANS_TEXTURE`, `AZURIA_FOND_DIVISEUR`.
- **La CI** compile le banc d'essai et le joint en artefact (`qt-tiroirs-win-x64`).

## Reste à juger par le propriétaire, devant l'écran

- **Le tiroir** : son « feeling » comparé à Caelestia (courbe, durée, dépassement), et les délais de survol
  (ouverture immédiate, fermeture 300 ms après la sortie).
- **Le fondu du fond** et la qualité du BC7 sur ses propres fonds.
- **Le flou** (`--flou`).

## Non essayé

- Le redémarrage de l'Explorateur (le fond et la fenêtre de fond doivent être rattachés à nouveau).
- Win+D (afficher le bureau).
- Le PC fixe (Parsec, RX 6600).

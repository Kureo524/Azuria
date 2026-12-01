# Banc d'essai Qt : phase 0 de la refonte

> Phase 0 de `docs/plan-refonte.md` : prouver, avant d'écrire le shell, que Qt tient les points risqués.
> C'est un banc d'essai **jetable** ; rien ici n'engage le futur shell, sauf les méthodes validées.
> Les mesures ont été prises le 1er décembre 2026 sur le portable du propriétaire : Radeon intégrée + RTX 3060,
> un écran 1920×1080 à 144 Hz et 125 %, Windows 11 build 26300.

## Ce que montre le banc d'essai

- **Une fenêtre de cadre par écran.** C'est une fenêtre Qt Quick transparente en plein écran, au-dessus des
  autres et jamais activée. Elle dessine le cadre (10 px, rayon 25) et un **tiroir** qui sort du bord haut au
  survol. Le tiroir a des congés concaves, et s'ouvre en 500 ms avec la courbe M3 emphasized, et se ferme en
  350 ms avec emphasized accelerate.
- **Une fenêtre de fond par écran.** Elle est placée dans le WorkerW de l'Explorateur, sous les icônes du
  bureau. Le bouton « Fond suivant » change de fond avec un fondu de 600 ms.
- **`--flou`** active le mode transparent : la surface passe à 85 % d'opacité et le flou de Windows apparaît
  dessous.

## Résultats

| Point de la phase 0 | Résultat |
|---|---|
| Fenêtre Qt transparente en plein écran | ✅ D3D11 + DirectComposition. Qt pose lui-même `WS_EX_LAYERED`. |
| GPU utilisé | ✅ la Radeon intégrée (adaptateur 0) : la RTX ne se réveille pas |
| Cadre + tiroir à congés concaves, courbe M3 | ✅ `Shape` (CurveRenderer) + `PathSvg`. La forme est définie une seule fois en C++ (`FrameShape`). |
| Clics qui traversent hors du cadre et du tiroir | ✅ `SetWindowRgn`, mis à jour au début de l'ouverture et à la fin de la fermeture. La région coupe aussi le rendu : elle doit englober les congés. |
| Ouverture au survol, sans sondage | ✅ `HoverHandler` sur le bord du cadre (fermeture 300 ms après la sortie) |
| Fond dans le WorkerW (structure Windows 11 24H2+) | ✅ enfant de Progman, sous `SHELLDLL_DefView`. Les icônes et la barre des tâches restent au-dessus. |
| Fondu du fond | ✅ 600 ms, sans toucher au fond de Windows |
| Flou optionnel | ✅ fenêtre HostBackdrop sous la fenêtre Qt, à la même forme. Elle est synchronisée sur `frameSwapped`, faute de quoi elle avait une image d'avance. |
| CPU au repos | ✅ 0,00 à 0,02 % |
| Mémoire privée au repos | ✅ 61 Mo au démarrage, 71 Mo stable après ouverture du tiroir et changements de fond (8 changements de suite, sans fuite). Le budget est de 80 Mo. |

### Ce qui a fait baisser la mémoire (85 → 61 Mo)

1. **Le fond en BC7.** L'image est décodée hors du fil principal, recadrée à la taille de l'écran et compressée
   en BC7 (`third_party/bc7enc`, MIT ou domaine public), puis mise en cache sur disque en KTX
   (`%LOCALAPPDATA%\cache\Azuria\fonds`). L'encodage prend environ 0,35 s la première fois et devient
   instantané ensuite.
   - Une texture RGBA coûte environ 2,8 fois sa taille en mémoire privée (pilote) ; le BC7 est 4 fois plus
     petit.
   - Qt Quick ne sait pas lire le BC7 depuis un KTX. La texture est donc créée directement sur le
     périphérique D3D11 (`WallpaperLayer`), puis importée par `QRhiTexture::createFrom`.
2. **Un seul périphérique D3D11** partagé par toutes les fenêtres, avec la boucle de rendu `basic`. Le gain
   est faible (environ 2 Mo par fenêtre), mais il se cumule avec plusieurs écrans.

### Ce qui n'a rien donné

- **Une fenêtre de fond opaque, sans canal alpha.** Aucun gain, et sans DirectComposition l'enfant de Progman
  passe **devant** les icônes et la barre des tâches.
- **Un atlas de textures réduit.** Aucun effet.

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
- **L'ancien Azuria** (`build\Azuria.exe`, lancé au démarrage de Windows) masque la barre des tâches et les
  icônes, et ouvre son tableau de bord sur le même bord. Il faut le fermer pendant les essais :
  `build\Azuria.exe --quitter`.

## Compiler et lancer

Prérequis : Visual Studio 2022 Build Tools (C++, SDK Windows 11) et Qt 6.10.3 `msvc2022_64`, avec les modules
`qtshadertools` et `qtimageformats`.

Pour installer Qt :

```sh
pip install aqtinstall
aqt install-qt windows desktop 6.10.3 win64_msvc2022_64 -m qtshadertools qtimageformats -O C:\Qt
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

- **La fluidité et le « feeling »** de l'ouverture et de la fermeture du tiroir, à comparer avec la vidéo de
  Caelestia.
- **Le fondu du fond**, et la qualité du BC7 sur ses propres fonds.
- **Le flou** : rendu, et synchronisation avec l'animation. Sur la toute première image de l'ouverture, une
  fine bande floue peut encore dépasser.
- **Les délais du survol** : 120 ms pour ouvrir, 300 ms pour fermer.

## Non essayé

- Deux écrans, à essayer sur le PC fixe. Le flou ne doit pas y être jugé à cause de Parsec.
- Le redémarrage de l'Explorateur avec le fond rattaché, et le changement de bureau virtuel.
- Win+D (afficher le bureau) avec le cadre.

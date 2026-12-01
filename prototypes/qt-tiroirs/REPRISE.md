# Reprise : phase 0 (banc d'essai Qt), en pause le 1er décembre 2026 vers 17 h 30

## Où on en est

- **PR #19** (docs : veille, techno, DA, plan) : ouverte, à fusionner par le propriétaire.
- **Branche `feature/prototype-qt-tiroirs`** (ce dossier) : le banc d'essai de la phase 0, **pas encore de PR**.

## Outils installés sur le portable (1er décembre 2026)

| Outil | Emplacement |
|---|---|
| VS 2022 Build Tools (C++, SDK Windows 11) | `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools` |
| Qt 6.10.3 msvc2022_64 (+ qtshadertools, qtimageformats) | `C:\Qt\6.10.3\msvc2022_64` |
| Python 3.12 + aqtinstall | `%LOCALAPPDATA%\Programs\Python\Python312` |
| ffmpeg 9.0.2 | `%LOCALAPPDATA%\Microsoft\WinGet\Packages\Gyan.FFmpeg.Essentials_*\ffmpeg-9.0.2-essentials_build\bin` |

- **Qt 6.10.3, pas 6.8.** Les correctifs open source de la 6.8 s'arrêtent à 6.8.3. `aqt` ne liste pas encore
  les versions 6.11 et 6.12 (erreur sur `Updates.xml`). `docs/techno.md` est à corriger en conséquence.
- **Compiler** : `prototypes\qt-tiroirs\build.cmd`, à lancer depuis PowerShell ou cmd (pas depuis bash). Il
  produit `out\deploy\qt-tiroirs.exe`.
- **Lancer** : `out\deploy\qt-tiroirs.exe`. Options :
  - `--contraste` : cadre clair, pour juger la forme ;
  - `--sans-fond`, `--sans-cadre` : pour mesurer le coût d'une seule fenêtre.
- **Capturer l'écran** : il faut passer par ffmpeg `ddagrab` (Desktop Duplication), parce que la capture GDI
  ne voit pas les fenêtres DirectComposition.
  ```
  ffmpeg -f lavfi -i ddagrab=output_idx=0:framerate=5 -frames:v 1 -vf "hwdownload,format=bgra" out.png
  ```

## Résultats du banc d'essai (portable : Radeon intégrée + RTX 3060, écran 1920×1080 à 144 Hz, 125 %)

| Point de la phase 0 | Résultat |
|---|---|
| Fenêtre Qt transparente plein écran | ✅ D3D11 + DirectComposition (log Qt : « Creating Direct Composition device »). Qt pose lui-même `WS_EX_LAYERED`. |
| GPU utilisé | ✅ Radeon intégrée (adaptateur 0) : la RTX ne se réveille pas |
| Cadre 10/25 + tiroir haut avec congés concaves, courbe M3 emphasized | ✅ `Shape` + CurveRenderer + `PathSvg` recalculé. La région de fenêtre doit englober les congés, sinon elle les coupe (corrigé). |
| Clics qui traversent hors du cadre et du tiroir | ✅ `SetWindowRgn`, mis à jour au début de l'ouverture et à la fin de la fermeture |
| Ouverture au survol du bord, sans sondage | ✅ `HoverHandler` sur le bord du cadre |
| Fond dans le WorkerW (Windows 11 build 26300) | ✅ structure « 24H2+ » : enfant de Progman, sous `SHELLDLL_DefView`. Les icônes restent au-dessus, et le fond change sans toucher au fond de Windows. |
| Fondu de 600 ms | ⚠️ fonctionne, mais le propriétaire ne l'a pas encore jugé à l'œil |
| CPU au repos | ✅ 0,000 % sur 30 s |
| Mémoire privée au repos | ❌ ~87 Mo, budget 80 Mo |
| Flou optionnel (HostBackdrop sous la fenêtre Qt) | ⏳ pas commencé |

**Détail de la mémoire** (privée, mesurée à 8 s) :

| Configuration | Mémoire privée |
|---|---|
| Processus vide | 22 Mo |
| + fenêtre de cadre | 44 Mo |
| + fenêtre de fond seule | 69 Mo |
| Les deux | ~88–91 Mo |

Effet des réglages essayés :
- Périphérique D3D11 partagé entre les fenêtres, avec la boucle de rendu `basic` (déjà dans le code) : 88,6 →
  86,7 Mo, donc un gain faible.
- Atlas de textures réduit : aucun effet.

## Prochaines étapes

1. **Mémoire de la fenêtre de fond** (~45 Mo). Pistes :
   - un `QQuickItem` C++ qui envoie l'image au GPU puis libère la `QImage`, au lieu d'`Image`, qui garde la copie
     en mémoire ;
   - une fenêtre de fond opaque, sans canal alpha ;
   - vérifier si la mémoire privée compte la mémoire du pilote AMD ; dans ce cas, revoir le budget avec le
     propriétaire.
2. **Le flou optionnel** : une fenêtre de surface HostBackdrop (C++/WinRT) sous la fenêtre Qt.
3. **Faire juger par le propriétaire**, devant l'écran : l'animation du tiroir, le fondu du fond, et l'ouverture
   au survol (délai de 120 ms, fermeture à 300 ms).
4. **Plusieurs écrans** : à essayer sur le PC fixe.
5. **CI Qt** (`ci/build-qt`), puis la PR du banc d'essai avec les mesures ci-dessus.
6. **Corriger `docs/techno.md` et `docs/plan-refonte.md`** : Qt 6.10.3 au lieu de 6.8.

## À savoir

- **L'ancien Azuria a été fermé** pendant les essais (`build\Azuria.exe --quitter`), parce que son tableau de
  bord s'ouvrait sur le même bord. Pour le relancer : `build\Azuria.exe`.
- **Vidéo du propriétaire** : `References\Caelestia-References.mp4.zip`. Elle est décompressée dans
  `References\_proprio\`, avec une image toutes les 2 s dans `frames-2s\` et une planche dans `planche.jpg`.
  Elle montre :
  - la barre masquée et révélée au survol ;
  - le tableau de bord ;
  - les réglages ;
  - le pavage avec marges ;
  - le popout « window info » (aperçu + détails + Float/Kill) ;
  - les actions du lanceur ;
  - le carrousel de fonds en bas, avec l'élément choisi agrandi et l'aperçu du fond en direct.

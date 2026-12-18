# Spike S1-a : cadre organique en Rust natif (DirectComposition + Direct2D)

Banc d'essai jetable du jalon M0 d'Azuria V3 (`Documentation/Azuria_V3_Preproduction/04_Technical/SOURCES_AND_SPIKES.md`,
spike S1). Il ne touche à rien d'autre que ses propres fenêtres et se ferme seul au bout d'environ 45 s.

## Ce qu'il fait

- Une fenêtre par écran, `WS_EX_NOREDIRECTIONBITMAP` (aucun tampon de fenêtre), au-dessus des autres, jamais activée.
- **Cadre** : 6 DIP, rayon intérieur 16 DIP, couleur `obsidian` opaque (jetons DS-01). Il est dessiné une seule fois
  dans une **surface virtuelle** DirectComposition de la taille de l'écran, dont seules les quatre bandes du bord sont
  allouées.
- **Tiroir** gauche (320 × 360 DIP) : **un seul tracé** Direct2D qui part de la bande du cadre, avec congés concaves de
  12 DIP à la jonction et coins convexes de 12 DIP. Un reflet d'un pixel, très faible, éclaire seulement l'arête
  extérieure. Il s'ouvre et se ferme 5 fois par écran avec un ressort critique (raideur 700), une image par
  composition DWM (`DwmFlush`).
- **Hit-testing** : la région de la fenêtre se limite à la bande du cadre et à l'emprise du tiroir ouvert. Partout
  ailleurs, les clics passent aux fenêtres du dessous. Le banc le vérifie par `WindowFromPoint`.
- **Mesures** : CPU pendant 30 s de repos (tiroir ouvert), mémoire privée, working set et mémoire vidéo du processus
  (`IDXGIAdapter3::QueryVideoMemoryInfo`), intervalles entre images pendant l'animation.

## Reproduire

```sh
# Rust stable MSVC (testé : rustc 1.100.1, windows-rs 0.101.0, verrouillé par Cargo.lock)
cargo build --release
./target/release/s1-cadre.exe > resultats.json
```

## Résultats du 18 décembre 2026

Machine : ASUS TUF Gaming A15 FA506QM, Ryzen 7 5800H, Radeon intégrée + RTX 3060 Laptop, 32 Go, Windows 11 Pro 26H2
build 26300.10251, pilote AMD 31.0.21925.1001. Écran 1 : 1920 × 1080 à 144 Hz et 125 %, principal. Écran 2 :
3840 × 2160 à 59 Hz et 300 %, en (-3840, -1080). Secteur branché. Une seule exécution : il faut en faire 3 de plus
pour en tirer une variance.

| Mesure | Résultat | Budget V3 (PERFORMANCE_BUDGET.md) |
|---|---|---|
| Première image (création du périphérique compris) | 184 ms | démarrage < 1,5 s |
| CPU au repos, 30 s | **0,0 ms** (0 %) | < 0,5 % |
| Mémoire privée, deux écrans, tiroir ouvert | **33,2 Mo** | < 180 Mo |
| Working set | 51,7 Mo | — |
| Mémoire vidéo locale du processus | 32,0 Mo | « ~0 au repos » à préciser |
| Animation, écran 144 Hz (474 images) | p50 6,93 ms, p95 7,29, p99 7,48, max 14,54 ; 1 image au-delà de 1,5 × le budget | 6,9 ms |
| Animation, écran 59 Hz (477 images) | p50 6,90 ms, p95 7,66, max 9,93 | 16,9 ms |
| Hit-testing (5 points × 2 écrans) | 10 / 10 corrects | clics transparents hors surfaces |

Constat visuel, sur une capture agrandie au pixel : la jonction concave entre le cadre et le tiroir est continue,
lissée, sans joint ni décrochement. La capture n'est pas versionnée, car elle montre une session de travail.

## Ce que ça montre, et ce que ça ne montre pas

- ✅ Le modèle « fenêtre sans tampon + surfaces DirectComposition à la taille du dessin » tient le budget mémoire et
  CPU au repos de très loin, et le tracé organique d'un seul tenant est simple en Direct2D.
- ⚠️ **Le rythme est faux sur l'écran à 60 Hz** : `DwmFlush` suit la composition la plus rapide (144 Hz). Sur l'écran
  à 59 Hz, le banc dessine donc environ 2,4 fois plus d'images que l'écran n'en affiche. Il faut un rythme par
  écran : soit des animations DirectComposition (`IDCompositionAnimation`, évaluées par DWM sans travail du
  processus), soit une horloge de composition par sortie. C'est à corriger avant toute conclusion sur la fluidité
  à 60 Hz.
- ⚠️ La mémoire vidéo (32 Mo) n'est pas expliquée : périphérique D3D11, atlas DirectComposition, ou surface
  virtuelle du 4K ? Une mesure avec un seul écran, puis sans tiroir, permettra de le dire.
- ❌ Pas encore testé : le texte (DirectWrite), le flou, l'accessibilité (UI Automation), un changement de DPI à
  chaud (`WM_DPICHANGED`), le branchement d'un écran, la translucidité (les deux surfaces superposées doublent
  l'opacité là où elles se recouvrent : ici c'est invisible parce que la matière est opaque).
- ❌ **Le vrai coût de cette voie n'est pas mesuré par ce banc** : il n'y a ni mise en page, ni composants, ni texte, ni
  focus clavier. C'est la boîte à outils d'interface qu'il faudrait écrire. La comparaison avec Slint et avec Qt
  Quick (dans les mêmes conditions) reste à faire avant l'ADR.

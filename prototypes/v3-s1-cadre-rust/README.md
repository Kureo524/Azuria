# Spike S1-a : cadre organique en Rust natif (DirectComposition + Direct2D)

Banc d'essai jetable du jalon M0 d'Azuria V3 (`Documentation/Azuria_V3_Preproduction/04_Technical/SOURCES_AND_SPIKES.md`,
spike S1). Il ne touche à rien d'autre que ses propres fenêtres et se ferme seul au bout d’environ 2 min 30.

## Ce qu'il fait

- Une fenêtre par écran, `WS_EX_NOREDIRECTIONBITMAP` (aucun tampon de fenêtre), au-dessus des autres, jamais activée.
- **Cadre** : 6 DIP, rayon intérieur 16 DIP, couleur `obsidian` opaque (jetons DS-01). Il est dessiné une seule fois
  dans une **surface virtuelle** DirectComposition de la taille de l'écran, dont seules les quatre bandes du bord sont
  allouées.
- **Tiroir** gauche (320 × 360 DIP) : **un seul tracé** Direct2D qui part de la bande du cadre, avec congés concaves de
  12 DIP à la jonction et coins convexes de 12 DIP. Un reflet d'un pixel, très faible, éclaire seulement l'arête
  extérieure. Il s'ouvre et se ferme 5 fois par écran avec un ressort critique (raideur 700), une image par
  composition DWM (`DwmFlush`).
- **Hit-testing** : la région de la fenêtre se limite à la bande du cadre, plus l'emprise du tiroir **seulement quand
  il s'ouvre ou est ouvert** (posée au début d'une ouverture, retirée à la fin d'une fermeture, jamais à chaque image).
  Partout ailleurs, les clics passent aux fenêtres du dessous. Le banc le vérifie par `WindowFromPoint`, tiroirs fermés
  puis tiroir ouvert.
- **Mesures** : CPU pendant 120 s de repos (tiroir de l'écran 1 ouvert), mémoire privée et working set à trois étapes,
  adaptateur graphique réellement utilisé et mémoire vidéo du processus (segments local et non local), intervalles de
  la boucle d'animation. Une API de mesure en échec arrête le banc au lieu de publier un zéro.

## Reproduire

```sh
# Rust stable MSVC (testé : rustc 1.100.1, windows-rs 0.101.0, verrouillé par Cargo.lock)
S1_COMMIT=$(git rev-parse --short HEAD) cargo build --release   # le commit est inscrit dans le JSON
./target/release/s1-cadre.exe > resultats/run.json
```

## Résultats du 18 décembre 2026 (commit `507b793`, 3 exécutions)

Machine : ASUS TUF Gaming A15 FA506QM, Ryzen 7 5800H (16 processeurs logiques), Radeon intégrée + RTX 3060 Laptop,
32 Go, Windows 11 Pro 26H2 build 26300.10251. Le banc tourne sur la **Radeon intégrée** (pilote 31.0.21925.1001,
496 Mio dédiés, mémoire unifiée). Écran 1 : 1920 × 1080 à 144 Hz et 125 %, principal. Écran 2 : 3840 × 2160 à 59 Hz
et 300 %, en (−3840, −1080). Secteur branché. Unités en Mio (2^20 octets). Sorties brutes : `resultats/s1-v2-run{1,2,3}.json`.

| Mesure | Run 1 | Run 2 | Run 3 | Budget V3 (PERFORMANCE_BUDGET.md) |
|---|---|---|---|---|
| Initialisation → premier commit (hors lancement du processus) | 101 ms | 85 ms | 86 ms | démarrage < 1,5 s (pas comparable) |
| CPU sur 120 s de repos | 0,0 ms | 31,3 ms (0,0016 % du total, 0,026 % d'un cœur) | 0,0 ms | < 0,5 % |
| Mémoire privée : après init / après animations / fin | 12,7 / 17,4 / 17,0 | 12,8 / 17,4 / 17,0 | 12,8 / 17,3 / 16,9 | < 180 Mo |
| Working set : init / fin | 27,5 / 30,8 | 27,5 / 30,7 | 27,6 / 31,1 | — |
| Mémoire vidéo locale du processus (iGPU) | 13,9 | 26,7 | 18,9 | à préciser |
| Boucle d'animation, écran 144 Hz : p50 / p95 / p99 / max (ms) | 6,95 / 7,23 / 7,50 / 8,05 | 6,93 / 7,23 / 7,37 / 8,47 | 6,95 / 7,68 / 8,20 / 9,56 | 6,9 ms |
| Boucle d'animation, écran 59 Hz : p50 / p95 / p99 / max (ms) | 6,90 / 7,70 / 8,05 / 9,48 | 6,92 / 7,80 / 8,99 / 9,76 | 6,93 / 7,54 / 7,72 / 12,11 | 16,9 ms |
| Hit-testing (tiroirs fermés : 5 points × 2 écrans ; ouvert : 5 points) | 15 / 15 | 15 / 15 | 15 / 15 | clics transparents hors surfaces |

**Rythme par écran (commit `86410c4`, 3 exécutions, `resultats/s1-v3-run*.json`)** : la boucle d'animation attend
désormais le balayage de **la sortie DXGI de l'écran du tiroir** (`IDXGIOutput::WaitForVBlank`) au lieu de `DwmFlush`.

| Écran | Avant (`DwmFlush`) | Après (balayage propre à l'écran) |
|---|---|---|
| 144 Hz | ~472 tours, p50 6,95 ms | 470 tours, p50 6,94–6,95 ms, p99 7,04–7,43 ms, max ≤ 7,69 ms |
| 59 Hz | ~472 tours, p50 6,9 ms (≈ 2,4 dessins par image affichée) | **200 tours, p50 16,68 ms**, p99 ≤ 17,15 ms, max ≤ 17,27 ms |

Le surplus de dessins sur l'écran à 59 Hz a disparu. Limites : un tour de boucle par balayage ne prouve toujours pas
que chaque image a été composée et affichée (il faut une mesure ETW/PresentMon ou une capture externe) ; et les deux
tiroirs ne sont pas encore animés **en même temps** (une boucle par écran, donc un fil par écran, sera nécessaire).

**Mémoire : la valeur varie d'une exécution à l'autre, en deux paliers.** Une première exécution (commit `2fd3b1a`)
avait donné 33,2 Mio. Un A/B alterné (`resultats/ab-*.json`) l'explique : le **même binaire** `2fd3b1a` donne
34,2 Mio puis 16,9 Mio, et le banc corrigé (`b6a670d`) 17,3 Mio entre les deux. Ce n'est donc pas le code : la mémoire
privée tombe sur un palier d'environ 17 ou 34 Mio selon l'exécution, et la mémoire vidéo varie de 14 à 32 Mio. La
cause (allocation du pilote, du runtime D3D ?) n'est pas établie. **Valeur à retenir : 34 Mio au pire**, sur 5
exécutions ; il en faut au moins 10 pour l'ADR.

Constat visuel, sur une capture agrandie au pixel : la jonction concave entre le cadre et le tiroir est continue,
lissée, sans joint ni décrochement. La capture n'est pas versionnée, car elle montre une session de travail.

## Ce que ça montre, et ce que ça ne montre pas

- ✅ Le modèle « fenêtre sans tampon + surfaces DirectComposition à la taille du dessin » est très en dessous du
  budget mémoire et CPU au repos, pour une **scène statique** sans texte ni service.
- ✅ Le tracé organique d'un seul tenant (congés concaves, coins convexes) est simple et propre en Direct2D.
- 🐞 **Corrigé après la revue Codex** : la première version posait la région du tiroir **même tiroir fermé**, donc
  environ 9 % de l'écran 1 et 13 % de l'écran 2 captaient des clics sans rien afficher. Le test « 10/10 » validait
  justement ce défaut. Les tests vérifient maintenant les deux états.
- ✅ **Rythme par écran corrigé** (`86410c4`) : chaque écran est cadencé par son propre balayage. ⚠️ Les intervalles
  de boucle ne sont toujours pas des images présentées : la cadence réellement affichée reste à mesurer (ETW,
  PresentMon ou capture externe). `IDCompositionAnimation` ne remplace pas un tracé redessiné à chaque image : il faudrait une autre
  décomposition graphique (masque ou clip animé).
- ⚠️ Pendant l'ouverture, toute l'emprise du tiroir capte les clics dès le premier instant (choix : poser la région
  une seule fois). Pendant la fermeture, elle les capte jusqu'à la fin.
- ⚠️ La région GDI est binaire, au pixel entier, alors que le dessin est anticrénelé et en coordonnées fractionnaires
  (6 DIP × 1,25 = 7,5 px) : un écart d'un pixel entre rendu et zone cliquable est possible.
- ⚠️ Le test passe par `WindowFromPoint`, pas par un vrai clic reçu par une fenêtre témoin (le banc ne bouge pas la
  souris de l'utilisateur).
- ❌ Pas encore testé : le texte (DirectWrite), le flou, l'accessibilité (UI Automation), `WM_DPICHANGED` et
  `WM_DISPLAYCHANGE`, l'inversion d'une animation en cours (la boucle d'animation bloque la file de messages), les
  deux tiroirs animés en même temps, la translucidité (les deux surfaces superposées doubleraient l'opacité à la
  jonction : 85 % → 97,75 %), la perte du périphérique graphique, l'endurance.
- ❌ **Le vrai coût de cette voie n'est pas mesuré** : ni mise en page, ni composants, ni texte, ni focus clavier.
  C'est la boîte à outils d'interface qu'il faudrait écrire. Ces chiffres ne permettent **pas** de classer Rust, Slint
  et Qt Quick : il faut la même scène pour les trois (revue Codex, verdict NO GO pour l'ADR sur la base de ce seul
  spike).

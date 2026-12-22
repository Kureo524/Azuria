# Spike S2 : gestion des fenêtres (M0)

Banc jetable d'Azuria V3 (`SOURCES_AND_SPIKES.md`, S2). Il ne touche qu'aux fenêtres qu'il ouvre lui-même. Tout passe
par des API documentées, sans DLL chargée dans un autre processus.

```sh
cargo test --release --lib                              # le pavage, en logique pure
cargo build --release
./target/release/s2-windows.exe > resultats/run.json    # découverte, classement, placement (18 décembre)
./target/release/minsize.exe > resultats/minsize.json   # tailles minimales refusées (19 décembre)
```

`minsize.exe` place de vraies fenêtres pendant environ une minute et fait **un vrai clic** : session inoccupée.

## Quand une application refuse sa taille

Règle : rien ne déborde, rien de pavé ne se recouvre, chaque fenêtre garde au moins son minimum. On change le moins de
choses possible, dans cet ordre (`src/lib.rs`, sans Windows) :

1. **ratio** : la coupe se décale pour donner à chacun son minimum ;
2. **axe** : une coupe passe de côte à côte à l'une sur l'autre, ou l'inverse ;
3. **promotion** : la plus exigeante prend toute la hauteur ou la largeur, à côté des autres ;
4. **flottante** : elle sort du pavage, au-dessus, entièrement dans l'écran ;
5. **plus grande que l'écran** : le confinement est impossible. Sa barre de titre et ses boutons restent visibles, et
   Azuria peut la faire glisser d'un bord à l'autre.

Le minimum s'apprend en relisant la taille réellement prise, deux fois de suite. Au plus 4 essais, puis le repli. Une
application qui regrossit plus tard est corrigée trois fois, puis flotte : la boucle est bornée quoi qu'elle fasse.

## Résultats (19 décembre 2026, 1920 × 1080 à 125 %)

20 000 bureaux aléatoires de 1 à 8 fenêtres en logique pure : invariants tenus. Sur de vraies fenêtres, **13 scénarios
sur 13**, trois passages de suite (le fichier versionné est le dernier) :

| Scénario | Ce qui se passe |
|---|---|
| Deuxième fenêtre 900 × 500 | ratio décalé |
| **Cas du 18 décembre**, 900 × 700 en troisième, qui débordait | promue, rien ne dépasse |
| Deux fenêtres larges de 900 | axe inversé |
| Deux fenêtres exigeantes sur quatre | l'une est promue, l'autre flotte |
| 1800 × 1000, plus grande que l'écran | quatre bords atteints, puis fermée d'un clic sur « Fermer » |
| Impose toujours 700 × 500 | reste dans sa case, plus petite qu'elle |
| Reprend sa taille après 150 ou 900 ms | corrigée, et le minimum est retenu |
| Minimum qui grandit à chaque essai | 4 essais, puis flottante |
| Regrossit sans fin | trois corrections, puis flottante |
| Refuse tout déplacement | laissée sur place et passée devant ; **elle recouvre les deux autres**, et le rapport le dit |
| Application bloquée 4 s | Azuria n'attend pas ; elle prend sa place à son réveil |
| Fermée pendant le placement | sa place est rendue aux autres |

Aucune fenêtre ne bouge pendant la seconde de repos qui suit. Appel le plus lent : moins de 1 ms, car les placements
sont asynchrones.

Le 18 décembre : classement conforme à la spec, placement **exact au pixel**, bordures invisibles de DWM compensées.

**Constat pour le produit** : Windows ne laisse pas un programme d'arrière-plan passer devant la fenêtre active avec un
simple `HWND_TOP`. Il faut un aller-retour « toujours devant », puis normal.

## Revue Codex : GO sous réserves, trois points pour M2

- Une flottante qui touche à peine une fenêtre pavée suffit à excuser un bouton « Fermer » caché ailleurs.
- Le temps de reprise d'une application bloquée est noté avant la dernière convergence : il est sous-estimé.
- Si une fenêtre immobile et une fenêtre qui grossit cohabitent jusqu'au repli, la première est notée « flottante ».

## Pas encore testé

- Fenêtres élevées : Windows (UIPI) refusera de les déplacer. Elles devraient suivre le chemin « refuse tout
  déplacement » ; à vérifier avec une vraie.
- Applications réelles (Explorateur, Rider, Firefox, Unity, Unreal, jeux fenêtrés) : à faire avec l'accord du
  propriétaire, car cela déplace ses fenêtres.
- Plusieurs écrans, changement d'échelle à chaud, glisser entre cases, plein écran, réduction.
- Oubli d'un minimum appris : rien ne l'efface pendant la session.

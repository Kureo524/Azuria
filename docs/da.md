> **Archive (18 décembre 2026)** : cette DA « Material You » est abandonnée. La référence est la charte V3,
> `Documentation/Azuria_V3_Preproduction/02_ArtDirection/`.

# Direction artistique « Material You »

> DA d'Azuria depuis le 1er décembre 2026. Elle remplace la DA « Encre », qui reste lisible dans l'historique git.
> But : le *feeling* de Caelestia sur Windows 11. Ses idées viennent des vidéos et des captures (voir
> `References/caelestia-references.zip`, `docs/caelestia-veille.md`). **Toutes les valeurs ci-dessous viennent de
> la spécification publique Material 3 de Google**, ou de la documentation de configuration de Caelestia (des
> faits : épaisseur du cadre, durées d'affichage). **Aucune ne vient de son code** : c'est la règle de salle
> blanche de `CLAUDE.md`.

## 1. L'idée en une phrase

Un **cadre** fin autour de l'écran, d'où **sortent des tiroirs** qui grandissent et se rétractent en restant
d'un seul tenant avec lui. Les couleurs sont tirées du fond d'écran, et le mouvement est souple et expressif sans
jamais traîner.

## 2. Principes non négociables

1. **Material You dynamique.** Toutes les couleurs viennent d'un schéma M3 calculé depuis le fond d'écran
   (`material-color-utilities`). Aucune couleur n'est écrite en dur dans le QML : on passe toujours par un rôle
   (`Theme.primary`, `Theme.surfaceContainer`…).
2. **Sombre par défaut**, clair disponible (mode du schéma M3).
3. **Surfaces opaques par défaut.** La **transparence** est un réglage : le fond des surfaces devient translucide
   et le flou de Windows apparaît derrière (`docs/flou-windows.md`). Une UI doit être lisible dans les deux modes.
4. **Le tiroir ne fait qu'un avec le cadre.** Là où il le rejoint, il y a des congés concaves, et pas de trait
   de séparation. Pendant l'animation, la forme entière se déforme : on n'utilise jamais un simple fondu.
5. **On anime la taille et la position, pas seulement l'opacité.** L'opacité accompagne, elle ne remplace pas.
6. **Rien n'est redessiné au repos.** Une animation infinie n'est permise que si elle est visible : un média en
   lecture, un indicateur de chargement. Elle s'arrête quand le tiroir est rangé.
7. **États** : la couleur `error` est réservée aux erreurs et aux alertes. Les avertissements utilisent
   `tertiary`.

## 3. Couleurs : rôles M3

Le schéma est généré à partir de la couleur source du fond (« dynamic ») ou d'une couleur choisie. La variante
par défaut est **tonalSpot**. Les autres variantes sont proposées : vibrant, expressive, fidelity, content,
monochrome, neutral, rainbow, fruitSalad.

| Rôle | Usage |
|---|---|
| `surface` | le cadre et le fond des tiroirs |
| `surfaceContainerLow` / `surfaceContainer` / `surfaceContainerHigh` / `surfaceContainerHighest` | cartes et blocs, du plus discret au plus en avant |
| `onSurface` / `onSurfaceVariant` | texte principal / texte secondaire et icônes inactives |
| `primary` / `onPrimary` | élément actif fort : jour courant, curseur de jauge, bouton principal |
| `primaryContainer` / `onPrimaryContainer` | fond d'élément sélectionné, bascule allumée |
| `secondaryContainer` / `onSecondaryContainer` | onglet actif, pastille d'état neutre |
| `tertiary` / `tertiaryContainer` | accents secondaires, avertissements |
| `outline` / `outlineVariant` | séparateurs rares, contours de champ |
| `error` / `errorContainer` | erreurs, batterie critique |

Le changement de schéma **s'anime** : chaque rôle passe à sa nouvelle valeur en `ColorAnimation`, 400 ms,
`standard`.

## 4. Formes : l'échelle des coins M3

| Jeton | Valeur | Usage |
|---|---|---|
| `extraSmall` | 4 | petites pastilles d'état |
| `small` | 8 | éléments de liste, champs |
| `medium` | 12 | cartes compactes |
| `large` | 16 | cartes |
| `largeIncreased` | 20 | grandes cartes |
| `extraLarge` | 28 | tiroirs (coins côté libre) |
| `extraLargeIncreased` | 32 | grands tiroirs |
| `extraExtraLarge` | 48 | carrousel du lanceur |
| `full` | hauteur / 2 | boutons, onglets, indicateurs, bascules |

**Le cadre** : épaisseur **10**, rayon intérieur **25** (valeurs par défaut documentées de Caelestia). Les deux
sont réglables. Les congés concaves entre le cadre et le tiroir ont le même rayon que le cadre.

## 5. Espacements

On suit la grille de 4 de M3. Les jetons sont `4, 8, 12, 16, 20, 24, 32, 48`. Le padding intérieur d'un tiroir
vaut 16, et l'écart entre les cartes vaut 8 ou 12.

## 6. Typographie

| Usage | Police | Taille (échelle M3) |
|---|---|---|
| Texte courant, titres | **Google Sans Flex** (axe `ROND` arrondi) | label S 11 · label M 12 · body M 14 · body L 16 · title L 22 · headline S 24 · display S 36 |
| Horloge, chiffres de la barre | **Rubik** | selon le composant |
| Code, terminal, champ de commande | **CaskaydiaCove Nerd Font** | 13 |
| Icônes | **Material Symbols Rounded** (variable : `FILL`, `wght`, `GRAD`, `opsz`) | 20 par défaut |

Une icône active passe de `FILL 0` à `FILL 1` avec une animation de 200 ms.

## 7. Mouvement

**Courbes** (spécification M3, « Easing and duration »). On les écrit en `Easing.BezierSpline` (QML) :

| Jeton | Courbe | Usage |
|---|---|---|
| `emphasized` | chemin M3 : `[0.05,0, 0.133333,0.06, 0.166666,0.4, 0.208333,0.82, 0.25,1, 1,1]` | ouverture et fermeture des tiroirs, changement de taille |
| `emphasizedDecelerate` | `cubic-bezier(0.05, 0.7, 0.1, 1)` | entrée à l'écran |
| `emphasizedAccelerate` | `cubic-bezier(0.3, 0, 0.8, 0.15)` | sortie de l'écran |
| `standard` | `cubic-bezier(0.2, 0, 0, 1)` | petits changements d'état |
| `standardDecelerate` | `cubic-bezier(0, 0, 0, 1)` | apparition simple |
| `standardAccelerate` | `cubic-bezier(0.3, 0, 1, 1)` | disparition simple |

**Durées** (M3) :
- `short1` 50 à `short4` 200, par pas de 50 ;
- `medium1` 250 à `medium4` 400 ;
- `long1` 450 à `long4` 600 ;
- `extraLong1` 700 à `extraLong4` 1000.

**Ressorts expressifs** (M3 Expressive). **C'est le mouvement de Caelestia** : mesuré sur sa vidéo à 60 i/s
(20 / 55 / 80 / 93 / 99 % du trajet à 33 / 66 / 100 / 133 / 166 ms), il colle au ressort `spatialDefault`. Les
ressorts sont implémentés en C++ comme courbe d'easing personnalisée (`QEasingCurve::setCustomType`), avec une
durée calculée au temps de stabilisation. Une courbe de Bézier ne fait qu'approcher ce mouvement, et son départ
est trop lent :

| Jeton | Amortissement | Raideur | Usage |
|---|---|---|---|
| `spatialFast` | 0.9 | 1400 | petits déplacements (indicateur, pastille) |
| `spatialDefault` | 0.9 | 700 | tiroirs, popouts |
| `spatialSlow` | 0.9 | 300 | grands panneaux |
| `effectsFast` | 1 | 3800 | opacité, couleur rapides |
| `effectsDefault` | 1 | 1600 | opacité, couleur |
| `effectsSlow` | 1 | 800 | fondu du fond d'écran |

**Barème par composant** (à ajuster d'après les vidéos de référence, devant l'écran) :
- **Tiroir**, ouverture et fermeture : `spatialDefault`. Le panneau, déjà à sa taille, **glisse** d'un bloc avec
  son contenu, qui est visible dès le départ. Il ne grandit pas. Il part dès que le curseur touche le bord.
- **Popout de la barre** : `spatialFast`. Quand on passe d'une icône à l'autre, le popout **glisse et change de
  taille** ; il ne se ferme pas pour se rouvrir.
- **Indicateur de bureau actif** : il s'étire vers la cible puis se rétracte. Le bord avant suit `spatialFast` et
  le bord arrière arrive ~80 ms plus tard.
- **Fond d'écran** : fondu de 600 ms (`effectsSlow`), puis transition du schéma de couleurs à 400 ms.
- **Mode jeu** : multiplicateur de durée 0, sans flou ni ombres.
- **Toutes les durées** sont multipliées par un facteur réglable : `appearance.anim.scale` (1 par défaut).

## 8. Le shell : disposition par défaut

| Zone | Contenu | Ouverture |
|---|---|---|
| Cadre | tout autour de chaque écran | permanent |
| Gauche | **barre verticale** : logo, bureaux, fenêtre active, zone de notification, horloge en colonne, icônes d'état, alimentation | permanente (réglable : au survol) |
| Popouts | à droite de la barre, en face de l'icône | survol de l'icône |
| Haut | **tableau de bord** à onglets : Dash, Media, Performance, Weather | survol du bord haut, ou raccourci |
| Bas | **lanceur** : liste en haut, champ en bas | Super seul |
| Droite | **OSD** (volume, luminosité), **menu session** | événement / raccourci |
| Droite, pleine hauteur | **barre latérale** de notifications | Super+N |
| Bas-droite | **utilities** : bascules, toasts | raccourci, ou depuis la barre latérale |
| Bureau | fond d'écran ; horloge et visualiseur en option | toujours |

Les deux écrans ont chacun leur cadre. La barre n'est que sur l'écran principal par défaut, et c'est réglable.

## 9. Transparence (option)

- Désactivée par défaut.
- Activée, elle donne une opacité de base des surfaces de **0,85** et une opacité des calques (cartes) de **0,4**.
  Les deux sont réglables.
- Le flou est celui de Windows (pinceau HostBackdrop), sous la forme exacte des tiroirs.
- Si les effets de transparence de Windows sont coupés, ou en mode économie d'énergie, Azuria revient en opaque.

## 10. Ce qui reste à prouver sur Windows

| Point | Statut |
|---|---|
| Fenêtre Qt translucide via DirectComposition | ✅ prouvé (phase 0). Pas de fenêtre plein écran (mémoire) : une fenêtre par tiroir. |
| Clics qui traversent hors des tiroirs (région de fenêtre) | ✅ prouvé (phase 0) |
| Fond dans le WorkerW, fondu fluide | ✅ prouvé (phase 0), en fenêtre de fondu temporaire |
| Flou HostBackdrop sous une fenêtre Qt | ✅ prouvé (phase 0, portable sans Parsec) |
| Animations à la fréquence de l'écran sur iGPU, < 80 Mo | ✅ 144 i/s, 43–55 Mo sur deux écrans (phase 0) ; à remesurer à chaque phase |

## 11. Checklist avant de livrer une UI

- [ ] Aucune couleur en dur : uniquement des rôles du schéma.
- [ ] Lisible en sombre et en clair, en opaque et en transparent.
- [ ] Rayons, espacements et polices pris dans les jetons (§4 à §6).
- [ ] Ouverture et fermeture animent la **taille**, avec les courbes ou ressorts du §7 ; aucune durée en dur hors
      jetons.
- [ ] Rien ne s'anime quand c'est rangé : un profilage de 10 s au repos montre 0 image rendue.
- [ ] Le mode jeu coupe animations, flou et ombres.
- [ ] Comparé côte à côte avec la référence vidéo du module concerné.
- [ ] Jugé sur l'écran physique, pas via Parsec.

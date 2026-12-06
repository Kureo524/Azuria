# Configuration d'Azuria

> Fichier : `%APPDATA%\Azuria\shell.json`. Il est créé avec les valeurs par défaut au premier lancement, et
> relu à chaud à chaque enregistrement. Code : `src/core/config.*`.

## Règles

- Une clé absente garde sa valeur par défaut.
- Une clé d'un **type différent** de celui par défaut est ignorée et signalée (journal, galerie).
- Une **clé inconnue** est ignorée et signalée.
- Un fichier illisible ou un JSON invalide : tout reprend les valeurs par défaut, et l'erreur est signalée. Une
  marque d'ordre des octets (BOM, ajoutée par le Bloc-notes ou PowerShell) est acceptée.
- **Premier lancement** : les réglages de l'ancien shell C# (`settings.json`, même dossier) sont repris pour le
  pavage et le focus. La couleur d'accent ne l'est pas, puisque le schéma est désormais tiré du fond d'écran.

## Options

| Clé | Défaut | Rôle |
|---|---|---|
| `appearance.scheme` | `"dynamic"` | Couleur source du schéma : `"dynamic"` = tirée du fond d'écran de Windows ; sinon une couleur `"#rrggbb"`. |
| `appearance.variant` | `"tonalSpot"` | Variante M3 : `tonalSpot`, `vibrant`, `expressive`, `fidelity`, `content`, `monochrome`, `neutral`, `rainbow`, `fruitSalad`. |
| `appearance.mode` | `"dark"` | `"dark"` ou `"light"`. Les barres de titre natives suivent. |
| `appearance.anim.scale` | `1.0` | Multiplicateur des durées d'animation (0 = sans animation, maximum 4). |
| `appearance.transparency.enabled` | `false` | Mode transparent : surfaces translucides sur le flou de Windows (`docs/da.md` §9). |
| `appearance.transparency.base` | `0.85` | Opacité des surfaces en mode transparent. |
| `appearance.transparency.layers` | `0.4` | Opacité des calques (cartes) en mode transparent. |
| `border.thickness` | `10` | Épaisseur du cadre autour des écrans (phase 2). |
| `border.rounding` | `25` | Rayon intérieur du cadre (phase 2). |
| `bar.persistent` | `true` | Barre verticale permanente, à gauche de l'écran principal (phase 4). Le mode « au survol » n'est pas encore fait : `false` retire la barre. |
| `bar.width` | `48` | Largeur de la barre (de 32 à 96) : c'est aussi l'épaisseur du bord gauche du cadre sur cet écran. |
| `bar.workspaces` | `5` | Nombre minimal de bureaux affichés dans la barre (s'il en existe davantage, ils s'affichent tous). Cliquer un bureau qui n'existe pas encore le crée. |
| `background.clock` | `false` | Horloge du bureau, en bas à droite (Rubik). |
| `background.visualiser` | `false` | Visualiseur audio en bas du bureau, actif seulement si le bureau est visible et pas pendant un jeu. |
| `paths.wallpaperDir` | `""` | Dossier des fonds d'écran ; vide = `Images\Wallpapers`, ou `Images\Wallpaper` (phase 3). |
| `tiling.enabled` | `true` | Pavage des fenêtres (phase 2). |
| `tiling.focusFollowsMouse` | `true` | Le focus suit la souris (phase 2). |
| `general.startWithWindows` | `false` | Lancer Azuria avec Windows (phase 11). |

Les options marquées d'une phase sont lues dès maintenant, mais elles ne prennent effet qu'avec cette phase de
`docs/plan-refonte.md`.

## Depuis la ligne de commande

```
azuria scheme set -n dynamic|#rrggbb -v <variante> -m dark|light
```

Cette commande écrit dans ce fichier. Le shell en cours applique le changement aussitôt, avec une transition
animée.

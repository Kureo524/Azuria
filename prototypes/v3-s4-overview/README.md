# Spike S4 : Overview avec glisser de fichier maintenu (M0)

Banc jetable d'Azuria V3 (`WINDOW_MANAGEMENT.md`, Overview, « cas essentiel » ; `SOURCES_AND_SPIKES.md`, S4).

**Scénario** : un fichier est en cours de glisser (vrai glisser OLE, bouton maintenu) ; Ctrl+Alt+O ouvre l'Overview ;
survoler 400 ms la miniature d'une fenêtre l'active et ferme l'Overview ; le glisser continue et le fichier est
déposé dans cette application, qui était **entièrement cachée** derrière une autre fenêtre (sans l'Overview, le dépôt
y est impossible).

Règles respectées : l'Overview ne lit jamais le contenu du glisser, refuse tout dépôt sur lui-même
(`DROPEFFECT_NONE`) et ne synthétise aucun relâchement. Miniatures par `DwmRegisterThumbnail`, activation par
`SetForegroundWindow` (autorisée parce que le processus vient de recevoir le raccourci). Aucune injection.

```sh
cargo build --release
./target/release/s4-overview.exe --auto     # banc : déplace le VRAI curseur pendant ~3,5 s
./target/release/s4-overview.exe --manual   # Overview seul sur toutes les fenêtres : Ctrl+Alt+O, à essayer à la main
```

Le **banc** simule la main de l'utilisateur avec `SendInput` (appui, déplacement, raccourci, survol, relâchement) sur
trois processus de test : source (démarre `DoDragDrop` avec l'objet de données du Shell pour un fichier temporaire),
cible (accepte les fichiers, journalise le dépôt) et cache (recouvre la cible).

## Résultats (18 décembre 2026, portable, écran principal 1920 × 1080 à 125 %) : `resultats/s4-run{1,2,3}.json`

| Point | Résultat |
|---|---|
| Raccourci reçu pendant un glisser OLE maintenu | ✅ 3/3 |
| Miniatures DWM des fenêtres (source, cache, cible) | ✅ 3/3 |
| L'Overview reçoit le glisser (`DragEnter`) et le refuse | ✅ |
| Activation de la cible au survol (400 ms), `SetForegroundWindow` | ✅ 3/3, la cible devient bien la fenêtre de premier plan |
| **Fichier déposé dans la cible cachée** | ✅ **3/3** (`target:drop azuria-s4-fichier.txt`), scénario complet en ~3,4 s |

**Défaut trouvé et corrigé** : au premier essai, l'Overview a activé la fenêtre *source*. Le curseur était déjà sur sa
miniature à l'ouverture et le délai de survol a couru sans mouvement. Règle retenue pour le produit : une miniature
sous le curseur à l'ouverture n'est activable qu'après que le pointeur en est sorti.

## Avec le vrai Explorateur (19 décembre 2026)

`demo-explorateur.ps1` ouvre sa propre fenêtre de l'Explorateur sur un dossier temporaire ; le glisser part donc du
**vrai** `explorer.exe`.

```sh
powershell -ExecutionPolicy Bypass -File demo-explorateur.ps1            # à la main : suivre les quatre étapes affichées
powershell -ExecutionPolicy Bypass -File demo-explorateur.ps1 -Auto 3    # gestes joués, session inoccupée
```

| Source | Main | Résultat |
|---|---|---|
| Explorateur réel | simulée | ✅ 10/10 : fichier déposé dans la fenêtre entièrement cachée, original toujours en place (`resultats/explorateur.json`) |
| Explorateur réel | **réelle** | ⏳ **à faire par le propriétaire**, environ une minute ; le script écrit `resultats/explorateur-main-reelle.json` |

Les versions précédentes du script ont échoué deux fois : la main simulée appuyait avant que l'Explorateur ait fini de
s'ouvrir, puis un journal était lu pendant son écriture. Les deux causes venaient du banc et sont corrigées ; l'Overview,
lui, n'a pas manqué un dépôt quand le glisser avait commencé.

**L'interaction n'est pas encore déclarée validée : il manque la main réelle.**

## Limites et prochaines vérifications

- **Main réelle** : voir ci-dessus. Puis avec des cibles réelles (Rider, navigateur, Unity, Unreal) : la cible du banc est
  une fenêtre de test.
- Fenêtres réduites : proposées dans l'Overview, mais leur miniature DWM est souvent vide ou figée ; non vérifié ici
  (repli icône + titre prévu par la spec).
- Contenus protégés (DRM, `WDA_EXCLUDEFROMCAPTURE`) : non testés.
- `SetForegroundWindow` peut être refusé si l'utilisateur a interagi ailleurs entre le raccourci et le survol :
  à mesurer, et prévoir le repli (`AllowSetForegroundWindow` n'est pas applicable à une autre application).
- Fenêtres élevées : l'Overview, non élevé, ne pourra pas les activer de façon fiable (UIPI).
- La DA de l'Overview reste à concevoir (fond, disposition, animation de zoom).

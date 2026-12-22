# S1-c : cœur Rust, interface Qt Quick, pont CXX-Qt

Spike jetable du M0. Question, critères et règle de décision : `CRITERES.md`, figé avant le code. La scène est celle de
S1-b, avec **les mêmes fichiers QML** ; seul ce qu'il y a derrière change.

```
core/       Rust pur : catalogue, filtre, sélection, recherche annulable. Ni Qt, ni Windows.
platform/   windows-rs : cadre DirectComposition, raccourci, placement, ressources. Pas de Qt.
app/        le pont CXX-Qt et le démarrage. Seul endroit où Qt et Rust se rencontrent.
```

| Commande | Effet |
|---|---|
| `cargo test -p s1c-core` | teste le cœur, sans Qt |
| `build.cmd --release` | compile, versions de MSVC, du SDK et de Qt imposées |
| `package.ps1` (`-SelfTest`, `-Cpp`) | dossier autonome dans `dist/` |
| `s1c-hybrid.exe --selftest sortie.json` | critères E1 à E5, dans un vrai moteur QML (paquet `-SelfTest`) |
| `smoke.ps1` | bout en bout, vu de l'extérieur : vraies touches, vrais clics, UI Automation |
| `quit.ps1` | arrêt complet pendant une recherche de 10 s (E4) |
| `parity.ps1` | huit captures comparées au C++, pixel par pixel |
| `bench.ps1`, puis `compare.py` | 20 exécutions alternées, puis budgets M1 à M8 |
| `licences.py dist/hybrid` | inventaire des licences ; échoue sur une licence ou un fichier inconnu |

## Ce que le pont a demandé

1. **`/utf-8`** : CXX-Qt 0.10 compile sans ce drapeau le C++ produit par `qmlcachegen`. Sous MSVC, « Résultats » devenait
   « RÃ©sultats ». Contourné dans `.cargo/config.toml`.
2. **QML dans la crate** : CXX-Qt refuse un fichier QML situé ailleurs. `build.rs` copie ceux de S1-b. Sans objet dans le
   produit, où le QML sera à sa place.
3. **Paniques** : cxx arrête le processus si une panique atteint la frontière. Chaque entrée passe donc par `guard`.
   C'est une discipline à tenir, que le compilateur ne vérifie pas.
4. **Réentrance** : un signal Qt peut rappeler le modèle au milieu d'une commande. Règle : changer tout l'état d'abord,
   émettre ensuite, revérifier après chaque signal. Le C++ a le même piège ; Rust ne l'évite pas.
5. **Un peu de C++** (`shim.cpp`) : ce que CXX-Qt ne couvre pas (polices, propriétés de contexte, `frameSwapped`).

Les relectures de Codex ont trouvé dans ce code des défauts que les premiers tests ne voyaient pas : sélection
perdue, favori qui revenait, état « occupé » bloqué. Tous sont corrigés et couverts par un test. Ils étaient dans la
logique du modèle, pas dans CXX-Qt ; ils auraient pu exister à l'identique en C++.

## Constats Qt, valables aussi en C++

Après une insertion ciblée dans une `ListView` : les lignes préparées hors champ perdent leur `ListItem` UI Automation
(évité par `cacheBuffer: 0`), et l'ordre lu suit l'ordre de création (remis par `orderByIndex`). Le premier est reproduit
en C++ pur.

## Évolution témoin (CRITERES.md, §4)

Même demande sur les deux candidats : un rôle de liste (`favorite`), une commande (`toggleFavorite`), un état d'erreur
visible en QML. Commits `ff90d07` (C++) et `f0baa9f` (hybride).

| | C++ | Hybride | Rapport | Plafond |
|---|---|---|---|---|
| Fichiers modifiés | 2 | 2 | 1 | 2 |
| Lignes ajoutées | 43 | 62 | 1,44 | 1,75 |

Périmètre : le code derrière l'interface. Le QML est commun aux deux ; ses 10 lignes (`Launcher.qml`, `Satellite.qml`) sont
dans le commit C++ et ne sont comptées pour personne. En les comptant au C++ seul, le rapport serait de 62 pour 53.

À l'avantage de l'hybride : le type d'erreur `NoSuchRow` existait déjà dans le cœur. Les corrections de réentrance
venues ensuite ne sont pas comptées ; la scène C++ ne les a pas reçues, car elle n'a ni recherche asynchrone ni insertions
ciblées.

## Sortir du pont

Si CXX-Qt était abandonné ou bloquait une version de Qt :

1. **Rien à changer** dans `core/`, `platform/` et le QML : aucun ne connaît CXX-Qt.
2. **À réécrire** : `catalog_model.rs`, `shell_bridge.rs` et `shim.rs`, en `QAbstractListModel` et `QObject` C++. La scène
   S1-b montre ce C++ (`catalog.*`, `shell.*`, environ 500 lignes), avec le même QML.
3. **Le cœur Rust reste** : une bibliothèque statique à interface C (cxx seul, sans CXX-Qt, ou `extern "C"`), appelée par
   ce C++. L'interface à exposer est petite : `filter`, `transition`, `submit`, `cancel`.
4. **Preuve à repasser** : l'autotest et `smoke.ps1`, qui parlent à l'application de l'extérieur.

Maintenance de CXX-Qt, relevée le 19 décembre 2026 : version 0.10.0 du 24 août 2026, MIT/Apache-2.0, éditée par KDAB ;
0.7 (oct. 2024), 0.8 (déc. 2025), 0.9 (juin 2026) ; Qt 5.15 et « toutes les versions de Qt 6 » ; Windows testé en CI ;
83 tickets ouverts. Un contributeur porte environ 900 contributions, le suivant 118 : **dépendance forte à une personne**.
Le README la dit encore « en développement précoce », les notes de la 0.8 annoncent une API stable.

## Limites

- « Autre machine » : un Windows Server 2025 de GitHub Actions, sans GPU. Pas encore un second PC sous Windows 11.
- Les cadences sont mesurées dans l'application. Elles **ne prouvent pas** la fluidité affichée.
- Écran à 300 %, flou, IME et lecteur d'écran : non couverts.
- Les fichiers de travail viennent d'un portable ; le nouveau PC reste à mesurer.

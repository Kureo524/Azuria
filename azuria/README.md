# Azuria V3 : code de production

Environnement de bureau pour Windows 11 : interface Qt Quick, cœur Rust, pont CXX-Qt. Les décisions sont dans
`Documentation/ADR/0001-stack-interface.md`, le plan dans `Documentation/M0/PLAN_M1_M2.md`. Les prototypes M0
(`prototypes/v3-*`) ne sont pas recopiés : leur logique pure et leurs tests sont repris, le reste est réécrit ici.

État : **lot 1.1, le socle**. Le programme se construit, se livre, se contrôle et tourne sur une autre machine ; il
n'affiche encore rien. Le cadre arrive au lot 1.4.

## Arbre

```
azuria/
  core/       azuria-core      logique pure : ni Qt, ni Windows. Testée sans Qt en CI.
  platform/   azuria-platform  Windows : écrans, fenêtres, session, touches. Ne connaît pas Qt.
  bridge/     azuria-bridge    le pont avec Qt, et rien d'autre. Seul crate à dépendre de cxx et cxx-qt.
  ui/qml/     interface QML (module « Azuria ») ; recopiée dans bridge/qml/ à la compilation.
  app/        azuria-app       exécutable azuria.exe : arguments, verrou d'instance, cycle de vie.
```

Règles (ADR-0001, §4), vérifiées par `deps.py` et le job Linux en CI :

1. `core` ne connaît ni Qt ni Windows ; `platform` ne connaît pas Qt.
2. Seul `bridge` dépend de `cxx`, `cxx-qt`, `cxx-qt-lib`, `cxx-qt-build`. Le pont ne décide rien : il traduit.
3. Toute méthode invocable par Qt passe par `bridge::guard::guard` (détail : `bridge/README.md`). L'état d'abord, les
   signaux ensuite.
4. Aucun pilote, aucune injection dans un autre processus, rien qui dessine dans un jeu (`CLAUDE.md`).

## Versions imposées

| Outil | Version | Où c'est fixé |
|---|---|---|
| Rust | 1.100.1, clippy, rustfmt | `rust-toolchain.toml` |
| Crates | exactes | `Cargo.lock` (`--locked` partout) ; CXX-Qt `=0.10.0` |
| Qt | 6.10.3, `win64_msvc2022_64`, liaison dynamique | `build.cmd` refuse une autre version |
| MSVC | 14.44, SDK Windows 10.0.26100 | `build.cmd` |

Une version absente est une erreur, jamais un repli silencieux.

## Commandes

Prérequis : Rust par rustup, Visual Studio 2022 Build Tools (MSVC 14.44, SDK 10.0.26100), Qt 6.10.3, Python 3.
Copier `local.env.example` (racine du dépôt) en `local.env` et y mettre `QT_ROOT`.

| Commande (depuis `azuria/`) | Effet |
|---|---|
| `build.cmd` (`--release`) | compile `azuria.exe` dans `target\debug` (ou `release`) |
| `powershell -ExecutionPolicy Bypass -File package.ps1` | paquet autonome dans `dist\azuria`, avec `LICENCES.md` |
| `python deps.py` | vérifie les frontières entre crates (liste blanche des dépendances du cœur) |
| `python licences.py dist\azuria --crt <runtime MSVC> --out LICENCES.md` | inventaire des licences (appelé par `package.ps1`) ; échoue sur une licence, un module Qt ou un fichier inconnu |
| `cargo test --locked -p azuria-core -p azuria-platform` | tests sans Qt |

Pour `cargo test --workspace` ou `cargo clippy --workspace` (le pont compile du C++) : lancer depuis une invite
Visual Studio (`VsDevCmd.bat -vcvars_ver=14.44`), avec `QMAKE` et `%QT_ROOT%\bin` dans le `PATH`.

## L'exécutable

```
azuria.exe                          lance Azuria (socle : charge l'interface et s'arrête)
azuria.exe --version                écrit « Azuria x.y.z » sur la sortie standard (visible redirigée)
azuria.exe --selftest sortie.json   contrôle le programme livré et écrit le rapport
```

Codes de sortie : 0 réussite, 1 contrôle ou chargement en échec (ou rapport impossible à écrire), 2 arguments
invalides, 3 déjà lancé dans la session.

L'autotest vérifie, dans le binaire livré : la mise à l'échelle Per-Monitor V2 déclarée par le manifeste, le verrou
d'instance (premier lancement accepté, second refusé), le moteur QML, le chargement de `Main.qml` et la version lue par
l'interface à travers le pont. Un rapport vide n'est pas un succès.

- Pendant l'autotest, les alertes de Qt partent sur la sortie d'erreur (`QT_FORCE_STDERR_LOGGING`, posée par l'UCRT :
  voir `platform/src/env.rs`). En lancement normal, elles vont au débogueur, sauf si l'appelant pose la variable.
- Un rapport provisoire en échec est écrit avant de démarrer Qt : une erreur fatale de Qt laisse un rapport, pas rien.
  Si le rapport ne peut pas être écrit, il part sur la sortie d'erreur.
- Le socle n'importe que `QtQml` : le paquet ne contient pas encore Qt Quick ni de rendu. Le déploiement du rendu
  (RHI, Direct3D, machine sans carte graphique) sera prouvé au lot 1.4.

## CI (`.github/workflows/azuria.yml`)

| Job | Machine | Ce qu'il prouve |
|---|---|---|
| Azuria core on Linux | Ubuntu | le cœur compile et passe ses tests hors de Windows |
| Azuria core without Qt | Windows Server 2025, sans Qt | frontières, tests et lint du cœur et de la plateforme |
| Azuria package | Windows Server 2022, Qt 6.10.3 | tests et lint de tout l'espace de travail, paquet Release, inventaire des licences |
| Azuria on another machine | Windows Server 2025, chemin réduit à Windows | le paquet seul : autotest, version, lancement normal, `LICENCES.md` lisible |

Les jobs tournent sur toutes les PR (pas de filtre de chemins), pour pouvoir devenir des checks requis.

## Limites du socle

- « Autre machine » est un Windows Server sans carte graphique, pas un second PC sous Windows 11.
- Le lancement normal ne fait encore rien de visible : il charge l'interface et rend la main.
- La licence du dépôt n'est pas choisie (réserve R12) : `LICENCES.md` le rappelle.

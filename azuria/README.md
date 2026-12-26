# Azuria V3 : code de production

Environnement de bureau pour Windows 11 : interface Qt Quick, cœur Rust, pont CXX-Qt. Les décisions sont dans
`Documentation/ADR/0001-stack-interface.md`, le plan dans `Documentation/M0/PLAN_M1_M2.md`. Les prototypes M0
(`prototypes/v3-*`) ne sont pas recopiés : leur logique pure et leurs tests sont repris, le reste est réécrit ici.

État : lots 1.1 à 1.6 et 1.8 du plan. `azuria.exe` pose le cadre de chaque écran, masque les barres des tâches de Windows
et reste ouvert jusqu'à `--quit`. Ctrl+Alt+Espace est entendu, mais aucun panneau ne s'ouvre encore (lot 1.7).

**Barres des tâches introuvables ?** Double-cliquer `azuria-recovery.exe`, à côté d'`azuria.exe`, ou taper
Ctrl+Alt+Maj+Retour arrière.

## Arbre

```
azuria/
  core/       azuria-core      la logique : ni Qt, ni Windows. Testée sans Qt en CI. Seul `store` touche au disque.
  platform/   azuria-platform  Windows : écrans, fenêtres, session, touches. Ne connaît pas Qt.
  recovery/   azuria-recovery  rend les barres des tâches : état sur le disque, gardiens, secours manuel. Sans Qt.
  bridge/     azuria-bridge    le pont avec Qt, et rien d'autre. Seul crate à dépendre de cxx et cxx-qt.
                               selftest/ : la scène de l'autotest du pont (version de test seulement).
  ui/         interface : tokens.json (jetons DS-01, seule source des valeurs), qml/ (module « Azuria »),
              fonts/ (Inter) ; qml/ et fonts/ sont recopiés dans bridge/qml/ à la compilation.
  app/        azuria-app       exécutable azuria.exe : arguments, verrou d'instance, cycle de vie.
```

Règles (ADR-0001, §4), vérifiées par `deps.py` et le job Linux en CI :

1. `core` ne connaît ni Qt ni Windows ; `platform` et `recovery` ne connaissent pas Qt.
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
| `build.cmd` (`--release`) | compile `azuria.exe` et `azuria-recovery.exe` dans `target\debug` (ou `release`) |
| `powershell -ExecutionPolicy Bypass -File package.ps1` | paquet autonome dans `dist\azuria`, avec `LICENCES.md` |
| `python deps.py` | vérifie les frontières entre crates (liste blanche des dépendances du cœur) |
| `python licences.py dist\azuria --crt <runtime MSVC> --out LICENCES.md` | inventaire des licences (appelé par `package.ps1`) ; échoue sur une licence, un module Qt ou un fichier inconnu |
| `cargo test --locked -p azuria-core -p azuria-platform -p azuria-recovery` | tests sans Qt |
| `python session_check.py dist\azuria` | joue la vraie session (voir « Session ») : les barres clignotent deux minutes |
| `python keys_check.py dist\azuria` | joue le vrai clavier (voir « Touches »), session inoccupée ; `--hook` : machine jetable seulement |

Pour `cargo test --workspace` ou `cargo clippy --workspace` (le pont compile du C++) : lancer depuis une invite
Visual Studio (`VsDevCmd.bat -vcvars_ver=14.44`), avec `QMAKE` et `%QT_ROOT%\bin` dans le `PATH`.

## L'exécutable

```
azuria.exe                          lance Azuria : cadre de chaque écran, barres des tâches masquées, jusqu'à --quit
azuria.exe --quit                   ferme l'Azuria de cette session et attend sa fin
azuria.exe --version                écrit « Azuria x.y.z » sur la sortie standard
azuria.exe --config fichier.json    contrôle ce fichier de configuration, sans le modifier ; code 1 et la liste des
                                    défauts s'il y en a
azuria.exe --selftest sortie.json   contrôle le programme livré et écrit le rapport
azuria.exe --scene [--window] [--tokens jetons.json]
                                    scène du design system ; avec --tokens, chaque enregistrement l'actualise
azuria.exe --render dossier [--tokens jetons.json] [--scales 1,1.25,1.5,3]
                                    planche : chaque état en PNG à chaque échelle, contrôles dans dossier/checks.json
azuria.exe --bridge-test sortie.json
                                    autotest du pont, critères E1 à E5 (version de test seulement, voir « Pont »)
azuria-recovery.exe                 ferme Azuria, même bloquée, et rend les barres des tâches
```

Les commandes répondent dans la console d'où elles sont lancées, ou dans le fichier vers lequel on les redirige (`cmd`). La
console n'attend pas un programme fenêtré : `start /wait azuria.exe …` pour lire le résultat avant l'invite, et le code
de sortie. PowerShell 5.1 ne sait pas rediriger sa sortie avec `>` : passer par `cmd`, ou par `Start-Process`.

Codes de sortie : 0 réussite, 1 contrôle ou chargement en échec (ou rapport impossible à écrire), 2 arguments
invalides, 3 déjà lancé dans la session, ou rien à fermer.

L'autotest vérifie, dans le binaire livré : la mise à l'échelle Per-Monitor V2 déclarée par le manifeste, le verrou
d'instance (premier lancement accepté, second refusé), le programme de secours, le moteur QML, le chargement de `Main.qml` et la version lue par
l'interface à travers le pont. Un rapport vide n'est pas un succès.

- Pendant l'autotest, les alertes de Qt partent sur la sortie d'erreur (`QT_FORCE_STDERR_LOGGING`, posée par l'UCRT :
  voir `platform/src/env.rs`). En lancement normal, elles vont au débogueur, sauf si l'appelant pose la variable.
- Un rapport provisoire en échec est écrit avant de démarrer Qt : une erreur fatale de Qt laisse un rapport, pas rien.
  Si le rapport ne peut pas être écrit, il part sur la sortie d'erreur.
- Le lancement normal (`Main.qml`) n'importe que `QtQml` ; la scène apporte Qt Quick, Shapes et Effects au paquet.

## Design system (lot 1.3)

Une seule source : `ui/tokens.json`. Aucun composant QML n'écrit de couleur, de rayon, d'espacement ni de durée en dur :
tout passe par `Theme.qml`, qui lit les jetons servis par le pont (`DesignSystem.tokens`).

| Contrôle | Où | Exemples |
|---|---|---|
| Règles de la charte | `core/src/tokens.rs`, testé sous Linux | contrastes WCAG, grille de 4 DIP (dont toute l'échelle `space`), cibles ≥ 32 DIP, jetons manquants ou mal typés ; un jeton hors règle arrête `--render` avant Qt |
| État atteint par chaque pose | `Scene.qml`, `reached()` | recherche, satellite ouvert, fond, sans condition : une pose ratée échoue |
| Comportement | `Scene.qml`, `behaviour()` | menu au clavier, ↓ et Entrée dans le menu, fermeture avec le launcher, clic sur ••• |
| Mise en page de chaque état | `Scene.qml`, `check()` | axes communs, textes entiers, lignes affichées, satellite dans l'écran, infobulle, police |
| Pixels réellement dessinés | `Scene.qml`, `probes()`, mesurés en Rust | cadre, jonction sans couture, congés, panneau, loupe, filet de sélection, taille de l'image |

**Retoucher** : `azuria.exe --scene --window --tokens ui\tokens.json`, modifier le fichier, enregistrer : la scène se met
à jour. Un fichier invalide garde les valeurs précédentes et affiche la raison. Puis
`azuria.exe --render planche --tokens ui\tokens.json` rend 13 états à 100, 125, 150 et 300 % (environ 1 600 contrôles, 20 s). Chaque échelle tourne dans son propre
processus, avec un délai de 180 s. Les sous-dossiers d'échelle et le rapport d'un rendu précédent sont effacés
avant chaque rendu : le dossier ne montre que la dernière planche.

Touches de la scène : Ctrl+Espace ouvre ou ferme le launcher ; ↑ ↓, frappe, `>` ; Menu ou Maj+F10 : actions ; F2 fond
clair ; F3 planche des états ; F4 repères ; Ctrl+Q quitte.

## Pont (lot 1.2)

Le pont traduit, il ne décide rien : le catalogue, le filtre sans casse ni accents, la sélection qui suit son élément,
les étapes d'une transition et les tâches de fond (la dernière demande gagne) sont dans le cœur (`catalog`, `results`,
`listdiff`, `tasks`), testés sans Qt. `LauncherModel` (`bridge/src/launcher.rs`) les montre au QML : modifications
ciblées des lignes, recherche asynchrone, erreurs visibles dans `errorText`. Le contrat est dans `bridge/README.md`.

Deux règles, appliquées partout et éprouvées par l'autotest :

- tout ce que Qt appelle passe par `guard`, qui rattrape et compte les paniques (`bridge/src/guard.rs`) ;
- l'état d'abord, les signaux ensuite : tout ce qui peut échouer est calculé avant la première modification.

L'autotest rejoue les critères E1 à E5 du spike S1-c sur ce code, dans un vrai moteur QML et en profil Release :

```
cargo build --release --features selftest -p azuria-app --target-dir target-selftest
target-selftest\release\azuria.exe --bridge-test rapport.json      (Qt dans le PATH : il faut Qt6Test.dll)
```

74 contrôles, environ 15 s : deux sens et liaisons (E1), 441 transitions de liste sous `QAbstractItemModelTester`
(E2), 100 demandes dans le désordre, annulations, réentrance QML, fil de l'interface jamais bloqué plus de 50 ms (E3),
3 000 objets détruits avant, pendant et après la mise en file d'un résultat, handles, GDI, USER et octets vivants du tas
stables, arrêt pendant une recherche (E4), paniques provoquées à chaque entrée du modèle, au milieu d'une commande, dans
une tâche, une réception et une commande différée (E5). Le tas compté est celui du processus, où Rust et le C++ de Qt
allouent ; ni le moteur JavaScript, ni le pilote graphique n'y sont. Les pannes (`bridge/src/faults.rs`) et la sonde
(`bridge/src/probe.rs`) n'existent que dans la version de test : aucun texte tapé ne peut en déclencher une. La fenêtre
de l'autotest ne montre qu'un pixel, dans le coin de l'écran le plus à droite.

## Cadre (lot 1.4)

Quatre bandes par écran, chacune une petite fenêtre Windows peinte **une seule fois**, sans Qt. Le cœur calcule les
places et les pixels (`core/src/frame.rs`), la plateforme pose les fenêtres (`overlay`) et écoute Windows (`desktop`,
`screens`, `windows`), l'application relie les deux sur un fil à part (`app/src/frame.rs`).

Pourquoi pas Qt Quick ici : mesuré le 23 décembre 2026 sur deux écrans (1920 × 1080 à 100 %, 2560 × 1600 à 150 %), Qt
6.10.3, anticrénelage ×4, pour un budget de 180 Mio pour tout Azuria.

| Cadre | Mémoire privée | Mémoire graphique |
|---|---|---|
| Qt Quick, une fenêtre par écran | 462 Mio | 413 Mio |
| Qt Quick, quatre bandes par écran | 305 Mio | 136 Mio |
| programme Qt témoin, sans cadre | 53 Mio | 8 Mio |
| **bandes natives, Azuria entier** (Qt chargé, sans Qt Quick) | **22,5 Mio** | 0 |

À 150 %, les fenêtres Qt débordaient aussi d'un pixel sur l'écran voisin. Les panneaux restent en Qt Quick (ADR-0001) :
ils se dessinent par-dessus le cadre avec la même couleur et les mêmes courbes. Les jetons sont communs ; les deux
constantes de courbe sont recopiées de `FrameShape.qml`, et un test échoue si elles divergent.

| Situation | Ce que fait le cadre |
|---|---|
| fenêtre maximisée, ou qui couvre tout l'écran (jeu, vidéo) | s'efface sur cet écran seulement, même si elle est derrière une autre |
| écran branché, débranché, déplacé, changé d'échelle ou de taille | refait sur cet écran seulement |
| clic sur une bande | va à la fenêtre du dessous |
| la barre des tâches passe devant (touche Windows, clic sur elle) | revient juste devant elle, sous les menus ouverts, au changement de fenêtre active |
| rien ne se passe | le fil dort : ni horloge, ni image |

Les événements des autres programmes sont reçus dans notre processus (`WINEVENT_OUTOFCONTEXT`) : rien n'est chargé chez
eux. Leurs déplacements ne sont suivis que pour le programme actif et ceux qui couvrent un écran.
Une console (PowerShell, cmd) est suivie au nom de `conhost.exe`, son vrai propriétaire. Une fenêtre ouverte en
administrateur est suivie comme les autres (mesuré le 25 décembre 2026).

`--quit` marche dès le lancement : si Azuria se charge encore, l'ordre attend sa fenêtre d'annonces (10 s au plus). Il
répond 3 seulement s'il n'y a ni fenêtre, ni verrou d'instance, ni `azuria.exe` lancé depuis moins de 5 s.

Limites :

- un Azuria lancé en administrateur ne se ferme que par un `--quit` lancé en administrateur (sinon : « Accès refusé »,
  code 1) ;
- un programme qui se maximise ou passe en plein écran **sans devenir actif** garde le cadre par-dessus lui jusqu'au
  prochain changement de fenêtre active : le voir plus tôt demanderait d'écouter tous les programmes en permanence ;
- une fenêtre calée par Windows (Win + flèche) va jusqu'au bord de l'écran : le cadre en recouvre 6 DIP, jusqu'à la
  gestion des fenêtres (M2).

Règles pour les panneaux (lot 1.7), tirées de la relecture design :

- un panneau ne redessine pas les coins du cadre ;
- il recouvre toute l'épaisseur de la bande à laquelle il s'attache ;
- il se cale sur les pixels physiques de son écran, comme les bandes ;
- il reste opaque à la jonction : une transparence y montrerait la bande.

À décider au lot 1.7 : à quoi s'attache un panneau quand une fenêtre maximisée a effacé le cadre.

## Session (lot 1.5)

Deux gestes, sans rien charger dans l'Explorateur : le **masquage automatique**, réglage officiel de Windows
(`ABM_SETSTATE`), laisse la place des barres aux fenêtres maximisées, que l'Explorateur recale lui-même ; puis les barres
sont **cachées**. Au lancement, la principale glisse hors de l'écran, et les autres disparaissent environ une seconde après.

Quatre protections, de la plus rapide à la plus lente :

1. Azuria rend les barres en se fermant, et avant de répondre à Windows quand il ferme la session (sauf au milieu d'un
   geste : elle le finit, puis les rend aussitôt) ;
2. deux **gardiens** (`azuria-recovery.exe`) dorment jusqu'à la fin d'Azuria et les rendent si elle est morte. Le second est
   détaché : arrêter Azuria « et ses enfants » ne l'atteint pas. Un gardien mort est remplacé, cinq fois par minute au plus ;
3. **Ctrl+Alt+Maj+Retour arrière**, tenu par le premier gardien, arrête une Azuria bloquée. Double-cliquer
   `azuria-recovery.exe` fait de même, et répare aussi quand plus rien ne tourne. Si tout est déjà rendu, il ne touche à rien ;
4. l'état d'avant est sur le disque (`%LOCALAPPDATA%\Azuria\barres.json`) : le lancement suivant répare. Et si
   l'Explorateur est tué, il revient seul avec les barres d'avant.

Dans le doute, rien n'est masqué : pas de gardien prêt, raccourci de secours déjà pris, état impossible à écrire, session
précédente non réparée. Azuria s'ouvre alors avec les barres et le dit sur la sortie d'erreur. De même, elle rend les barres si
un autre programme les remontre plus de quarante fois en une minute, ou si l'Explorateur n'obéit pas.

Ce que l'Explorateur supporte, relevé le 25 décembre 2026 (Windows 11, trois écrans) :

| Geste | Effet |
|---|---|
| forcer la place des fenêtres (`SPI_SETWORKAREA`) | **exclu** : il la reprend, remontre ses barres, et se bloque plusieurs minutes si on insiste |
| masquage automatique | environ 0,5 s de calcul au lancement, autant à la fermeture ; rien entre les deux |
| ordre déposé (`ShowWindowAsync`) | perdu 1 fois sur 12 : ordre direct, après avoir vérifié qu'il répond |
| enregistrement du réglage | 5 à 7 s après son démarrage, et quand il se ferme proprement. Azuria lui rend le réglage de l'utilisateur pendant ses 12 premières secondes, et demande à Windows d'être prévenue avant lui à la fermeture de session |

`session_check.py` joue tout cela sur les vrais programmes : cycles, seconde Azuria, chaque mort possible, blocage, raccourci
déjà pris, barre remontrée, réglage de l'utilisateur. `--keyboard` tape le vrai raccourci, `--explorer` redémarre l'Explorateur. Il surveille
l'Explorateur et s'arrête à la première surcharge.

Limites :

- les trois programmes tués ensemble : les barres reviennent au secours manuel, au lancement suivant, ou quand
  l'Explorateur est tué. S'il se ferme proprement dans cet état (ou avec la session Windows), le masquage automatique est
  enregistré : le lancement suivant ou le secours manuel le retire, et l'Explorateur l'enregistre à sa prochaine fermeture ;
- le raccourci de secours dépend du premier gardien : s'il meurt pendant qu'Azuria est bloquée, reste le double-clic ;
- l'âge de l'Explorateur se lit sur l'heure du PC : si elle change juste à l'ouverture de session, le masquage automatique peut
  être demandé trop tôt ou trop tard ;
- un gardien vivant mais bloqué n'est pas détecté ; l'autre couvre un plantage ;
- lancée en administrateur, Azuria refuse un `--quit` lancé en droits normaux. Le secours, lui, l'a arrêtée lors de l'essai du
  25 décembre 2026 ; si Windows le lui refuse, il rend quand même les barres et le dit dans une boîte de message ;
- le second gardien sort du groupe de processus (« job ») d'où Azuria est lancée, si ce groupe le permet ; sinon, arrêter ce
  groupe arrête les trois ;
- non essayés, faute de quelqu'un pour rouvrir la session : vraie fermeture de session, verrouillage, veille, fenêtre UAC ;
- Win+T et Win+B donnent le clavier à la barre cachée : ils restent ceux de Windows, comme toutes les combinaisons.

## Touches (lot 1.6)

| Touche | Moyen | Quand |
|---|---|---|
| **Ctrl+Alt+Espace** | demandée à Windows (`RegisterHotKey`) : rien n'est écouté | toujours, sauf dans une application réglée sur `off` |
| **Windows seule** | crochet clavier (`WH_KEYBOARD_LL`), appelé dans notre processus | **option, désactivée par défaut** ; jamais dès que le client Riot tourne |

Jusqu'au lot 1.7, demander le lanceur l'écrit seulement sur la sortie d'erreur.

Le crochet ne lit que le code de la touche, n'enregistre rien, et ne retient qu'un événement : le relâchement de Windows
seule. Win+E, Win+R, Win+Maj+S… passent sans être touchés. Il vit sur un fil prioritaire qui ne fait que cela, et Windows le
retire si Azuria meurt. Dans le doute (programmes illisibles, application active inconnue), il n'est pas posé.

Règles, dans `config.json` : `full` (les deux), `shortcut` (pas de crochet), `off` (rien).

```json
{ "schemaVersion": 1, "keys": { "windowsKey": true,
    "apps":  { "mstsc.exe": "off", "vlc.exe": "full" },
    "games": { "jeu.exe": "shortcut" } } }
```

- `apps` : pendant que l'application est active. Passe avant la règle du plein écran (`shortcut`).
- `games` : tant que le programme tourne, même en arrière-plan.
- Livrées avec Azuria, et impossibles à assouplir pour le crochet : `shortcut` dès que le client Riot, League of Legends ou
  VALORANT tourne ; `off` pendant la partie. En cas de désaccord, la plus discrète l'emporte. Une valeur mal écrite vaut `off`.

**AltGr + Espace** vaut Ctrl+Alt+Espace pour Windows : « { » puis Espace, tapés vite sur un clavier français, demanderaient le
lanceur. Azuria l'ignore quand AltGr est enfoncée, et rend cet Espace à l'application (« _ » du bépo, espace insécable d'autres
claviers).

Surveillance : sans crochet ni règle de jeu, rien n'est regardé en dehors des changements d'application active. Sinon, un coup
d'œil par seconde à la liste des numéros de programmes (0,01 ms), et les noms (4 ms) seulement si elle a changé. Mesuré le
26 décembre 2026, avec une règle de jeu : 0,05 % d'un cœur en moyenne sur 30 s au calme ; 0,19 % quand des programmes démarrent
un quart du temps. Sans crochet ni règle : 0,006 %.

`keys_check.py` envoie de vraies touches : raccourci, AltGr, règles, plein écran, touches Windows gauche et droite, Win+R, faux
programmes de Riot, Explorateur redémarré. Il refuse `--hook` si un anti-triche tourne.

Limites :

- **le crochet n'a été essayé qu'en CI, jamais avec Vanguard** : réserve R6, avec le propriétaire ;
- dans une fenêtre ouverte en administrateur, le crochet ne voit rien : la touche Windows y ouvre le menu Démarrer.
  Ctrl+Alt+Espace y marche ;
- AltGr+Espace n'est pas rendu en plein écran (un jeu ne reçoit aucune touche simulée), ni à une application ouverte en
  administrateur : Windows refuse d'y taper ;
- un jeu lancé en arrière-plan est vu en une seconde au plus : il peut côtoyer le crochet ce temps-là. Le client Riot démarre
  bien avant ses jeux ;
- la configuration est lue au lancement : relancer Azuria après l'avoir changée.

## Configuration

`%APPDATA%\Azuria\config.json`, lu au lancement. Il n'est créé qu'au premier réglage changé.

```json
{ "schemaVersion": 1, "keys": { "windowsKey": false } }
```

Règles par application et par jeu : voir « Touches ».

| Fichier | Ce que fait Azuria |
|---|---|
| absent | réglages par défaut, rien n'est écrit |
| ancien format | migré, étape par étape ; l'original est gardé (`config.format1.json`), et sans cette copie il n'est pas remplacé |
| illisible, ou un réglage écrit deux fois | réglages par défaut et avertissement ; laissé en place, puis copié (`config.illisible.json`) avant la première écriture |
| plus récent, refusé par Windows, ou lien vers un fichier introuvable | réglages par défaut et avertissement ; jamais modifié |
| modifié par un autre programme depuis sa lecture | l'enregistrement est refusé |
| réglage de mauvais type ou inconnu | avertissement ; les autres réglages servent, les clés inconnues sont gardées |

Une copie n'en remplace jamais une autre. L'écriture passe par un fichier temporaire, puis un renommage ; les clés sont
alors triées. Les réglages des anciennes versions d'Azuria (`settings.json`, `shell.json`, même dossier) ne sont ni lus ni
modifiés. Nouveau format : ajouter une étape à la fin de `STEPS` (`core/src/config.rs`), avec son test ; une étape
publiée ne change plus. Au lancement, les avertissements vont sur la sortie d'erreur, donc nulle
part de visible : leur affichage est la réserve R13 (`Documentation/BACKLOG.md`).

## CI (`.github/workflows/azuria.yml`)

| Job | Machine | Ce qu'il prouve |
|---|---|---|
| Azuria core on Linux | Ubuntu | le cœur compile et passe ses tests hors de Windows |
| Azuria core without Qt | Windows Server 2025, sans Qt | frontières, tests et lint du cœur, de la plateforme et du secours |
| Azuria package | Windows Server 2022, Qt 6.10.3 | tests et lint de tout l'espace de travail (avec et sans `selftest`), paquet Release, inventaire des licences, autotest du pont E1 à E5 en profil Release (artefact `azuria-bridge-test`) |
| Azuria on another machine | Windows Server 2025, chemin réduit à Windows | le paquet seul : autotest, version, lancement normal, aucun code de test dans le paquet, planche du design system (artefact `azuria-render`), `LICENCES.md` lisible |
| Azuria session | Windows Server 2025 | `session_check.py` sur le paquet, 100 cycles, raccourci tapé et Explorateur redémarré |
| Azuria keyboard | Windows Server 2025 | `keys_check.py --hook` sur le paquet : raccourci, règles, touche Windows, faux programmes de Riot |

Les jobs tournent sur toutes les PR (pas de filtre de chemins), pour pouvoir devenir des checks requis.

## Limites du socle

- « Autre machine » est un Windows Server sans carte graphique, pas un second PC sous Windows 11.
- La planche est rendue par Qt à chaque échelle, pas vue sur un écran physique à cette échelle. En CI, sans carte
  graphique, Direct3D passe par le rendu logiciel de Windows.
- La scène active l'anticrénelage ×8 pour toutes ses fenêtres : 410 Mo de mémoire privée en fenêtre 1536 × 864, au-delà
  du budget de repos (180 Mo). Acceptable pour un outil de jugement, pas pour le produit : à régler pour les panneaux au
  lot 1.7 (le cadre, lui, n'utilise pas Qt).
- Les valeurs qui s'écartent de la charte sont listées dans `ui/tokens.json` (`ownerDecisions`) : le propriétaire a
  validé la scène en l'état le 22 décembre 2026, elles font référence.
- La licence du dépôt n'est pas choisie (réserve R12) : `LICENCES.md` le rappelle.

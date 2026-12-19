# Rapport M0 : audit et fondations d'Azuria V3

> État au **19 décembre 2026**, version finale. Les §2 à §7 ter datent du 18 décembre et restent vrais ; le §7 quater
> ajoute les travaux du 19. Les décisions sont dans `Documentation/ADR/0001-stack-interface.md`, la suite dans
> `Documentation/M0/PLAN_M1_M2.md`.

## Résumé

| Sujet | Résultat |
|---|---|
| **Interface** | Qt Quick, décidé par le propriétaire |
| **Cœur** | Rust avec CXX-Qt **recommandé** : tous les critères fixés d'avance sont tenus. Pas plus rapide que C++, et 2,3 fois plus lent à recompiler |
| **Fenêtres (S2)** | une application qui refuse sa taille est rangée, ou flotte dans l'écran |
| **Session (S3)** | barres rendues en 7 ms au pire sur 100 cycles ; Explorateur redémarré en CI |
| **Touche Windows** | fonctionne, réversible, avec exclusions ; **Vanguard non essayé** |
| **Overview (S4)** | glisser depuis le vrai Explorateur 10 fois sur 10 ; **main réelle à faire** |
| **Scène DS-01** | Codex : GO sous réserves ; **jugement du propriétaire attendu** |

## 1. Avancement des livrables M0

| Livrable (START_CLAUDE.md, ROADMAP.md) | État | Où |
|---|---|---|
| Lecture complète du dossier de préproduction | ✅ fait | §2 (ce qui a été compris et les contradictions trouvées) |
| Audit Git : branches, tags, PR, réglages GitHub | ✅ fait | §3 |
| Audit des deux itérations (C#, C++/Qt) | 🟡 sur documents, mesures et taille du code. Pas de relance de la V2 sur cette machine : elle pave les fenêtres ouvertes et réserve les bords, donc il faut l'accord du propriétaire | §4 |
| Relevé machine, Windows, écrans, DPI, pilotes | ✅ fait (portable). Le nouveau PC de Noël sera à relever à son arrivée | §5 |
| Codex CLI validé en local | ✅ fait : 0.179.0, connecté par compte ChatGPT, exécution en lecture seule vérifiée, aucun secret transmis | §6 |
| Spike S1-a cadre (Rust natif) | ✅ mesuré, rythme par écran corrigé, revues Codex GO (région, rythme, intégrité) | §7, PR #29 |
| Spike S1-b scène commune (Qt Quick, Slint, Rust natif) | ✅ trois implémentations, 35 exécutions alternées, captures, arbres UIA, revue Codex « GO sous réserves » | §7 bis, PR #31 |
| Spikes S2 fenêtres, S3 session, S4 Overview + glisser de fichier | ✅ faits, puis consolidés le 19 décembre | §7 ter et §7 quater, PR #32 à #34 |
| Spike S1-c cœur Rust, interface Qt Quick | ✅ critères fixés avant le code, 20 exécutions alternées, parité au pixel | §7 quater, PR #31 |
| Scène DS-01 et retouches chronométrées | ✅ faites ; validation du propriétaire attendue | §7 quater, `prototypes/v3-ds01/` |
| ADR stack et architecture | ✅ Qt Quick décidé, cœur Rust recommandé, à valider | `Documentation/ADR/0001-stack-interface.md` |
| Stratégie Git non destructive | ✅ proposée, à valider | §9 |
| Arbre de projet, session et sécurité, plan M1/M2 | ✅ proposés, à valider | §10, §11, `PLAN_M1_M2.md` |
| Revue Codex | ✅ chaque spike, plusieurs fois ; verdicts au §7 quater | §6, §7 quater |

## 2. Ce que la préproduction change par rapport au dépôt actuel

Décisions du propriétaire du 18 décembre 2026, appliquées :

| Sujet | Avant | Décision |
|---|---|---|
| Cap | « le feeling exact de Caelestia » | **Abandonné.** Caelestia reste une référence d'ergonomie ; la préproduction V3 est la référence artistique et fonctionnelle. La salle blanche (GPL-3.0) reste. |
| DA | « Material You » (`docs/da.md`) | **Abandonnée** au profit de la charte V3 (DS-01). `docs/da.md` est gardé comme archive de la V2. |
| Barre | barre verticale permanente (PR #28) | **Contraire à la V3.** PR #28 fermée comme remplacée ; sa tête est préservée par le tag `archive/v2-qt-bar`. |
| Stack | C++20 + Qt 6.10 (1er déc.) | Le 19 décembre : Qt Quick décidé, cœur Rust recommandé (ADR-0001). |
| Commits et PR | Conventional Commits en français | **V3 : messages et titres simples, en anglais**, bonne granularité, aucune mention d'agent. |
| API non documentées | `IVirtualDesktopManagerInternal` (V2) | Hors du socle V3, sauf justification, test et désactivation possible. |
| Données personnelles | — | Nom complet remplacé par le pseudonyme `Kureo524` dans les documents publics. |

## 3. Audit Git (dépôt `Kureo524/Azuria`, public)

- `dev` (branche par défaut, protégée : PR obligatoire, check requis « Build Windows », pas de force-push) contient
  toute l'histoire : 146 commits, PR #1 à #27 fusionnées en merge commit.
- `main` n'a **que** le commit initial `257a3db` : aucune release. Tags : les trois tags `archive/*` (§9). Ruleset « Tags de version protégés »
  actif sur `v*`.
- PR **#28** `feature/barre-qt` (barre verticale + bureaux) : fermée le 18 décembre 2026 comme remplacée par la V3, branche conservée.
- Branches distantes fusionnées mais encore présentes (10), alors que `delete_branch_on_merge` est activé :
  `docs/lecons-phase-0`, `docs/refonte-caelestia`, `feature/cadre-tiroirs`, `feature/commandes-lanceur`,
  `feature/fond-azuria`, `feature/fond-options`, `feature/pavage-qt`, `feature/prototype-qt-tiroirs`,
  `feature/socle-qt`, `fix/jeux-blizzard`. Elles ne gênent pas ; on **ne les supprime pas** sans accord.
- Le check requis « Build Windows » est le build **.NET** de la V1. Le job « Build Qt » n'est pas requis. La CI de la
  V3 (selon l'ADR-0001) devra être ajoutée et rendue requise quand la V3 aura du code de production.
- Pas de licence (`license: null`) : à décider avant toute distribution (déjà noté dans `docs/contexte.md`).

## 4. Les deux itérations

| | V1 : C# .NET 8 + WebView2 | V2 : C++20 + Qt 6.10 (QML) |
|---|---|---|
| Période, PR | 11 → 23 nov. 2026, PR #1 à #18 | 1er → 6 déc. 2026, PR #19 à #27, #28 ouverte |
| Bornes dans `dev` | `e7816dd` → `edd4616` (fusion de #18) | `3894cc8` → `5f94258` (fusion de #27) ; `7e10438` pour #28 |
| Code | `src/Azuria.Shell/` : 9,6 k lignes (C#, JS, CSS, HTML) | `src/core/`, `src/shell/`, `tests/` : 9,6 k lignes (C++, QML) + `third_party/` |
| Fonctions | cadre, barre, popouts, tableau de bord, panneau droit, lanceur, `>wallpaper`, pavage, zone de notification, terminal, réglages | socle, thème, config + CLI, galerie de composants, services (son, alimentation, bureaux, garde des jeux), cadre + tiroirs, pavage, fond, horloge et visualiseur ; barre en PR |
| Défauts établis | **Le PC rame** : 8 WebView2 vivants, minuteurs permanents (30 à 500 ms), animations par `SetWindowPos` image par image avec région recalculée, images en base64 (audit du 1er décembre, `docs/techno.md`) | Pas de mesure de défaut de performance : phase 0 = 144 i/s, 53–56 Mo sur deux écrans. Les défauts relevés sont **de direction**, pas de moteur : DA Material You et barre permanente, contraires à la V3 ; dépendance à une API non documentée pour le fond ; catalogue du lanceur jamais refait |
| Leçons à garder | `Native/` : les pièges Win32 déjà corrigés (taille minimale, Snap, focus souris, zone de notification) | modèle de fenêtres (aucune fenêtre plein écran avec tampon ; tiroir rangé = fenêtre masquée ; boucle de rendu `threaded`), placement en pixels physiques par HMONITOR, ressorts M3, fondu de fond en BC7 |

**Diagnostic provisoire** : la V1 a échoué sur l'architecture (WebView2 multiples, sondage). La V2 n'a pas échoué sur
la technique d'après les mesures disponibles : elle a été écrite vers une cible (copier Caelestia) que la V3
abandonne. **Il manque l'avis du propriétaire** sur ce qui l'a déçu dans la V2 (fluidité ressentie ? rendu ?
fonctions ?). C'est une donnée d'entrée de l'ADR : si la V2 était fluide et légère, changer de langage ne se
justifie que par le coût de maintenance, les licences ou un défaut mesuré.

## 5. Machine de test (relevé du 18 décembre 2026)

| Élément | Valeur |
|---|---|
| Machine | ASUS TUF Gaming A15 FA506QM (le portable) |
| Windows | 11 Professionnel 26H2, build **26300.10251**, 64 bits |
| CPU, RAM | AMD Ryzen 7 5800H (8 c / 16 t), 31,4 Go utilisables |
| GPU | Radeon intégrée (pilote 31.0.21925.1001, 2026-05-20) + RTX 3060 Laptop (pilote 32.0.16.2124, 2026-11-07) |
| Écran 1 (principal) | interne CMN, 1920 × 1080, **144 Hz**, 125 % (120 dpi), en (0, 0) |
| Écran 2 | externe LG (GSM), 3840 × 2160, **59 Hz**, **300 %** (288 dpi), en (−3840, −1080) : coordonnées négatives |
| Anti-triche | `vgtray` (Riot Vanguard) en cours d'exécution |
| Outils | Rust 1.100.1 MSVC (installé le 18 déc. par winget, niveau utilisateur), MSVC Build Tools 2022, Qt 6.10.3, .NET 8.0.428, Node 26, Python 3.12, gh 2.104, Codex CLI 0.179.0 |

Commandes de relevé : `Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'` (DisplayVersion,
CurrentBuild, UBR), `Win32_ComputerSystem`, `Win32_Processor`, `Win32_VideoController`, `WmiMonitorID`, puis
`EnumDisplayMonitors` + `GetDpiForMonitor` + `EnumDisplaySettings` en Per-Monitor V2.

Écarts avec la préproduction : elle annonce le nouveau PC (Core Ultra 7 255HX, 16 Go, RTX 5070 Ti) ; ce relevé est
celui du portable actuel. La configuration réelle du nouveau PC (et la quantité de RAM, 16 Go annoncés) est à relever
à son arrivée : le budget mémoire en dépend.

## 6. Revue Codex

Codex CLI 0.179.0 est utilisé en `codex exec -s read-only --ephemeral`, dans un **worktree séparé** (`git worktree
add --detach`), pour ne jamais partager le répertoire de travail. Le résultat de la revue du spike S1-a est reporté
dans `prototypes/v3-s1-cadre-rust/README.md` et ci-dessous.

**Revue du spike S1-a (commit `2fd3b1a`), verdict de Codex : NO GO** pour s'appuyer sur S1-a dans l'ADR, **GO**
pour poursuivre la voie native en S1-b. Revue statique, sources Microsoft citées. Ses constats, et ce qui en a été
fait :

| Sévérité | Constat de Codex | Suite |
|---|---|---|
| 🔴 | La région du tiroir était posée **même tiroir fermé** : ~9 % de l'écran 1 et ~13 % de l'écran 2 captaient des clics sans rien afficher. Le « 10/10 » validait ce défaut. **Constat exact : le test du banc était faux.** | ✅ corrigé (`507b793`) : la région suit l'état du tiroir, et les tests vérifient les deux états |
| 🔴 | `DwmFlush` ne mesure pas les images présentées par écran : « 474 images » = 474 tours de boucle | ✅ requalifié dans le README ; ❌ mesure par sortie (ETW/PresentMon) à faire |
| 🔴 | Comparaison avec Qt sur des scènes et des écrans différents ; rien sur Slint | ✅ accepté : scène commune obligatoire avant l'ADR (§8) |
| 🔴 | Des échecs d'API de mesure pouvaient devenir des zéros publiés | ✅ corrigé : les erreurs sont propagées |
| 🟠 | Repos de 30 s, mémoire lue une seule fois, VRAM sans adaptateur ni segment non local | ✅ 120 s, mémoire à trois étapes, adaptateur et deux segments publiés ; ❌ mesures différentielles par étape à faire |
| 🟠 | Pas de `WM_DPICHANGED` / `WM_DISPLAYCHANGE` ; `GetDpiForMonitor` déconseillé en Per-Monitor V2 | ❌ à faire en S1-b |
| 🟠 | Boucle d'animation bloquante : interruption et inversion non démontrées | ❌ à faire en S1-b |
| 🟠 | `IDCompositionAnimation` ne remplace pas un tracé redessiné : il faut une autre décomposition graphique | accepté, à prouver |
| 🟠 | Deux surfaces superposées : la translucidité doublerait l'opacité à la jonction (85 % → 97,75 %) | accepté, déjà noté ; test translucide en S1-b |
| 🟢 | Géométrie : congés concaves et clamp des rayons corrects, jonction continue sur la capture | — |

Recommandations de Codex retenues pour le protocole de l'ADR : même scène pour les trois candidats (cadre + tiroir +
liste de 30 à 50 éléments, recherche éditable, clavier, inversion d'animation, DPI à chaud, opaque et translucide,
UI Automation) ; 10 lancements par candidat, ordre alterné, 120 s de repos, 30 cycles d'animation ; et l'étude d'une
**architecture hybride** (cadre natif + contenu par une boîte à outils).

**Revue de suivi (commit `507b793`)** : **GO** sur la correction des clics (région fermée dès la création, agrandie
avant l'ouverture, réduite après la fermeture, propriété du HRGN correcte). **NO GO** sur l'intégrité des mesures :
trois chemins transformaient encore une erreur en valeur (nombre de processeurs, DPI et fréquence de l'écran,
horloge QPC), plus une fuite de région sur un chemin d'échec. Corrigés dans `b6a670d`. L'A/B alterné demandé a été fait : le même binaire ancien donne 34,2 puis 16,9 Mio, l'écart
n'est donc pas dû au code.

Revues complètes : conservées hors dépôt (sorties de `codex exec`), résumées ici.

## 7. Spike S1-a : cadre organique en Rust natif

Détails, code, sorties brutes et commande de reproduction : `prototypes/v3-s1-cadre-rust/README.md` (branche
`feature/spike-s1-cadre-rust`, commits `2fd3b1a`, `507b793`, `e5dbb08`).

Sur le portable, deux écrans, Radeon intégrée, trois exécutions du commit `507b793` :

- CPU sur 120 s de repos : 0 ms, 31 ms, 0 ms (au plus 0,0016 % du total) ;
- mémoire privée : ~12,8 Mio après l'initialisation, **17 ou 34 Mio** en fin d'exécution selon le lancement (deux
  paliers, même binaire : A/B alterné) ; mémoire vidéo du processus 14 à 32 Mio ;
- clics : 15/15 points corrects, tiroirs fermés puis tiroir ouvert ;
- boucle d'animation à ~6,9 ms (p95 7,2 à 7,8 ms) sur les deux écrans, ce qui révèle un défaut : l'écran à 59 Hz
  reçoit ~2,4 fois trop de dessins, et la cadence réellement présentée par écran n'est pas mesurée ;
- jonction concave d'un seul tracé, continue au pixel près.

La première version avait un **défaut de clics** (zone invisible du tiroir fermé qui captait la souris) que le
propre test du banc validait à tort ; Codex l'a trouvé, il est corrigé. L'écart 33,2 / 17 Mio entre deux mesures
vient d'une variation d'une exécution à l'autre, prouvée par un A/B sur le même binaire ; sa cause n'est pas établie.

Ce que ce spike ne prouve pas : le coût d'écrire la boîte à outils (texte, mise en page, composants, focus,
accessibilité). C'est le vrai risque de la voie native, et la raison pour laquelle l'ADR attend une scène commune.

## 7 bis. Spike S1-b : la même scène en Qt Quick, Slint et Rust natif

Scène de référence (launcher émergeant du cadre, recherche, liste dynamique, icônes, survol, sélection clavier,
satellite organique, ressort identique, masque de clics, UIA) écrite trois fois. Détails, captures et chiffres :
`prototypes/v3-s1b-scene/RAPPORT.md` (branche `feature/m0-stack-comparison`). Constats déjà acquis, indépendants de
la série de mesures :

- **Dans les trois cas, cadre, masque de clics, placement, raccourci et flou sont du code natif Windows** : le choix
  porte sur la couche « contenu interactif ». L'architecture réelle est hybride.
- **Slint, parmi les configurations testées** : transparence noire avec ses moteurs OpenGL ; transparence correcte
  avec Skia-D3D (≈ 677 Mio, reproductible sur 2 exécutions) ou Skia logiciel (≈ 19–20 Mio mais ≈ 75 % d'un cœur sur
  les cycles d'animation) ; images non observables hors OpenGL (limite d'instrumentation) ; licence gratuite avec
  attribution et interdiction d'exposer ses API.
- **Accessibilité** (arbres UIA réels, sans lecteur d'écran ni test des actions) : Qt la plus fournie ; Slint correcte
  pour la liste et la saisie, boutons sans `Invoke` ; natif : ≈ 290 lignes de COM pour une couverture partielle.
- **Mesures (35 exécutions, 10 par candidat principal)** : intervalles internes médians ≈ 6,9 ms sur l'écran à
  144 Hz pour Qt et le natif (maxima 63 et 77 ms ; présentation effective non prouvée) ; mémoire de la scène
  ≈ 58–60 Mio (Qt) et ≈ 25 Mio (natif) ; aucune image au repos fermé ; CPU des cycles non concluant (dispersion
  ×5 à ×13 entre exécutions, cause non établie). Anomalie : une rafale d'≈ 1 s d'animation au repos dans une
  exécution native sur 10, cause externe probable, non établie.
- **Coût** : interface 511 lignes QML, 320 lignes `.slint`, ≈ 700 lignes de rendu, mise en page et saisie en natif.
- **Livré** : Qt 42 Mio, Slint 27 Mio, natif 0,6 Mio.

## 7 ter. Spikes S2, S3, S4

| Spike | Résultat | Limites et suites |
|---|---|---|
| **S2 fenêtres** (`EnumWindows`, `SetWinEventHook` hors contexte, `DeferWindowPos`) | classification conforme à la spec ; placement **exact au pixel** (bordures DWM compensées), lot de 3 fenêtres en 3,6–4,2 ms ; refus de taille minimale **détecté** (débordement hors écran) ; remise en état exacte | parade au refus de taille à concevoir ; préférence d'arrondi DWM « acceptée » même sur des fenêtres invisibles (effet à vérifier à l'œil) ; fenêtres élevées (UIPI) et vraies applis non testées |
| **S3 session** (barres des tâches masquées, rien de persistant) | 2 barres masquées, non réaffichées par l'Explorateur ; sortie normale ✅ ; **kill brutal : chien de garde séparé, barres rendues en 11 ms** | touche Windows seule impossible par `RegisterHotKey` : crochet `WH_KEYBOARD_LL` (retiré devant un jeu) **ou** raccourci à combinaison, **décision du propriétaire** ; `TaskbarCreated`, verrouillage, UAC et veille non testés |
| **S4 Overview + glisser maintenu** | **3/3** : raccourci pendant un glisser OLE, miniatures DWM, activation au survol, **fichier déposé dans une fenêtre entièrement cachée** ; l'Overview ne lit ni n'accepte jamais le dépôt | règle trouvée : ignorer la miniature sous le curseur à l'ouverture ; banc par entrées simulées : **à confirmer à la main** avec l'Explorateur (`--manual`) ; fenêtres réduites, protégées et élevées non testées |

## 7 quater. Travaux du 19 décembre 2026

### S1-c : cœur Rust, interface Qt Quick

Les critères ont été refusés deux fois par Codex, corrigés, puis commités avant le code. Tableaux complets dans l'ADR,
preuves dans `prototypes/v3-s1c-hybride/`.

- **Fait** : E1 à E10, M1 à M8 et les exigences de maintenabilité sont satisfaits. La dernière preuve, l'arrêt complet
  pendant une recherche, a été archivée après la relecture finale (`resultats/arret-pendant-tache.json`).
- **À expliquer** : deux pointes de CPU au repos côté Rust, 1,1 et 3,6 s sur 120 s, sans cause connue.
- **Fait** : les premières versions ne l'étaient pas. Codex a trouvé une sélection perdue, un favori qui revenait, un état
  « occupé » bloqué et des entrées non protégées, alors que mes tests étaient verts. Tout a été corrigé et couvert par un
  test, puis la série de performances entièrement rejouée.
- **Limite** : l'autre machine est un Windows Server 2025 de GitHub, sans carte graphique.

### S2, S3 et S4 consolidés

| Spike | Ce qui est établi | Ce qui ne l'est pas | Codex |
|---|---|---|---|
| **S2** | 13 scénarios de placement réussis sur de vraies fenêtres de test, 3 passages dont le dernier est archivé ; 20 000 bureaux simulés | fenêtres élevées, applications réelles, plusieurs écrans | NO GO deux fois, puis **GO sous réserves** |
| **S3 session** | 100 cycles, gardien tué, double mort, Azuria bloquée, Explorateur redémarré (CI) | verrouillage, UAC, veille ; si les deux processus meurent ensemble, rien ne répare avant le lancement suivant | NO GO deux fois, puis **GO sous réserves** |
| **Touche Windows** | Windows seule : 20 demandes d'ouverture sur 20, sans menu Démarrer ; Win+R intact ; crochet retiré en environ 1 s quand un jeu protégé simulé démarre | **aucun jeu réel, Vanguard non essayé** ; évaluation des règles en 5 ms environ chaque seconde, soit au plus 0,5 % d'un cœur, pour un budget de 0,1 % ; CPU réel à mesurer | avec S3 |
| **S4** | glisser depuis le vrai Explorateur vers une fenêtre cachée, 10 fois sur 10 | la main est simulée : **pas encore validé** | démo relue à la fin, deux corrections appliquées |

### Scène DS-01

Cadre, launcher et satellite, rendus à 100, 125, 150 et 300 %. 1 216 contrôles pour la première
retouche, 1 272 pour la série finale de 48 images. Deux retouches, sans régression.
Codex juge la composition statique utilisable comme référence ; l'animation ne peut pas se juger sur des images. Détails et
avant/après : `prototypes/v3-ds01/README.md`.

### Verdict final de Codex

**Recommandation Rust : GO**, sous validation du propriétaire. **M0 : GO sous réserves** :

- valider le cœur Rust et le rendu DS-01 ;
- rejouer S4 à la main ;
- décider pour la touche Windows, et faire les essais avec Vanguard ;
- expliquer les pointes de CPU, et compléter en M1 les essais de session et du nouveau PC.

### Hypothèses à ne pas prendre pour des faits

- « Vanguard tolère ce crochet » : aucun texte de Riot trouvé, aucun essai.
- « L'affichage est fluide » : nos cadences sont internes, aucune mesure de présentation réelle.
- « Porter les spikes en C++ coûterait plus cher » : raisonnable, non mesuré.

## 8. ADR-0001

Voir `Documentation/ADR/0001-stack-interface.md`. Qt Quick est décidé. Le cœur Rust est recommandé et attend la validation
du propriétaire.

## 9. Stratégie Git non destructive (proposée)

1. **Les deux itérations sont archivées par des tags annotés** (fait le 18 décembre 2026, à la demande du propriétaire),
   hors de l'espace `v*` protégé. Commits vérifiés avant la pose :

   | Tag | Commit visé | Contenu vérifié |
   |---|---|---|
   | `archive/v1-csharp` | `edd4616096e929f000d2fd126ffac0904692d9cd` (fusion de la PR #18, 23 nov.) | `src/` ne contient que `Azuria.Shell` (68 fichiers) : dernier état de la V1 avant la réécriture Qt |
   | `archive/v2-qt` | `5f94258c637c74ff41ecfcd7b7832288b42b6099` (fusion de la PR #27, 2 déc.) | `src/core` et `src/shell` (83 fichiers) : dernier état fusionné de la V2 ; V1 en ancêtre |
   | `archive/v2-qt-bar` | `7e104389735cdb590ec62ab6a3d2a9473f2e4f14` (tête de la PR #28, 6 déc.) | barre verticale, jamais fusionnée ; la branche `feature/barre-qt` est conservée |
2. **Rien n'est réécrit ni supprimé** : pas de force-push, branches distantes conservées.
3. La V3 avance **dans `dev`**, par PR, dans un nouvel arbre (§10). Les dossiers V1 et V2 restent en place jusqu'à ce
   que la V3 atteigne M1 ; leur retrait se fera dans une PR dédiée (l'historique et les tags les gardent).
4. La PR #28 est fermée comme remplacée par la V3 (fait), avec un commentaire qui renvoie au tag.
5. Les spikes vivent dans `prototypes/v3-*`, chacun sur sa branche et sa PR.
6. `main` reçoit sa première fusion quand le propriétaire valide un jalon (proposé : fin de M1,
   `v3.0.0-alpha.1`).

## 10. Arbre de projet V3 proposé

Voir `PLAN_M1_M2.md`. Dossier `azuria/`, séparé de la V1 et de la V2, qui restent en place jusqu'à la fin de M1 puis sont
retirées dans une PR dédiée (l'historique et les tags `archive/*` les gardent).

## 11. Session et sécurité (proposé ; S3 en a validé le principe)

- Surcouche utilisateur, **non élevée** ; Explorer et DWM restent en place. Aucun remplacement de shell Winlogon,
  aucun service.
- Barre des tâches masquée par API documentée, avec sauvegarde de l'état et **restauration idempotente** à la sortie,
  au crash (processus de garde ou crochet de fin) et par raccourci de secours distinct.
- Aucune injection, aucun pilote, objectif : aucun crochet bas niveau pendant un jeu protégé (le prototype le retire en environ 1 s) ; rien ne touche à Secure Boot, au TPM,
  à UAC ou à Defender. Règles Vanguard de `CLAUDE.md` inchangées.
- Élévation seulement à la demande, par UAC, pour une opération précise ; pas de broker permanent.
- Journaux locaux, bornés, sans contenu de terminal, de presse-papiers ni de fichier.

## 12. Plan M1 / M2

Voir `Documentation/M0/PLAN_M1_M2.md`.

## 13. Risques

| Risque | Gravité | Parade |
|---|---|---|
| Coût de la boîte à outils native sous-estimé | levé | mesuré en S1-b : motif principal de l'ADR |
| Rythme d'animation multi-écrans à fréquences différentes | moyen | animations DirectComposition ou horloge par sortie (constat S1-a) |
| Fiabilité du glisser maintenu sur applications réelles à confirmer | moyen | spike S4 dédié, alternative par activation au survol |
| Barre des tâches non restaurée après un crash | élevé | garde séparée, raccourci de secours, tests de kill |
| Nouveau PC à 16 Go (contre 32 aujourd'hui) | moyen | budgets mémoire mesurés sur la machine cible |
| Changement de langage sans gain de vitesse | moyen | dit clairement dans l'ADR ; gain attendu : continuité des spikes et cœur testable seul |
| Pont CXX-Qt abandonné ou incompatible | moyen | pont mince, procédure de sortie écrite |
| Désynchronisation cadre DirectComposition / contenu Qt / animation / région de clic | moyen | une seule horloge d'animation, région mise à jour aux transitions, tests de masques |
| Perte du périphérique graphique, changement d'adaptateur, reprise de veille, iGPU/dGPU | moyen | reconstruction des surfaces, tests de veille et d'hybride |
| Double panne (session et chien de garde), raccourci de secours indisponible | élevé | garde minimal, restauration manuelle documentée (`--restore`), tests |
| Détection tardive d'un jeu, crochet clavier retiré trop tard ; Vanguard présent pendant les essais ≠ compatibilité validée | élevé | retrait préventif, essai réel avec League of Legends avant toute release |
| Dérive du rendu et du workflow malgré DS-01 | élevé | validation artistique du lot 1.3 avant M2 (ADR, §5), référence approuvée |
| Maintenance de Qt, conformité LGPL de distribution, licence du dépôt indécise | moyen | versions verrouillées, notices, décision de licence avant toute distribution |

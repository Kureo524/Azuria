# Rapport M0 : audit et fondations d'Azuria V3

> État au **18 décembre 2026**, première passe. Ce rapport est **partiel** : le tableau §1 dit ce qui est prouvé, ce
> qui est commencé et ce qui manque. Aucune décision structurante n'est prise sans l'accord du propriétaire.

## 1. Avancement des livrables M0

| Livrable (START_CLAUDE.md, ROADMAP.md) | État | Où |
|---|---|---|
| Lecture complète du dossier de préproduction | ✅ fait | §2 (ce qui a été compris et les contradictions trouvées) |
| Audit Git : branches, tags, PR, réglages GitHub | ✅ fait | §3 |
| Audit des deux itérations (C#, C++/Qt) | 🟡 sur documents, mesures et taille du code. Pas de relance de la V2 sur cette machine : elle pave les fenêtres ouvertes et réserve les bords, donc il faut l'accord du propriétaire | §4 |
| Relevé machine, Windows, écrans, DPI, pilotes | ✅ fait (portable). Le nouveau PC de Noël sera à relever à son arrivée | §5 |
| Codex CLI validé en local | ✅ fait : 0.179.0, connecté par compte ChatGPT, exécution en lecture seule vérifiée, aucun secret transmis | §6 |
| Spike S1 cadre/UI | 🟡 **S1-a Rust natif fait, mesuré (3 exécutions), un défaut corrigé après revue Codex** ; S1-b Slint et S1-c Qt Quick (re-mesure dans les mêmes conditions) restent à faire | §7, `prototypes/v3-s1-cadre-rust/` (branche `feature/spike-s1-cadre-rust`) |
| Spikes S2 fenêtres, S3 session, S4 Overview + glisser de fichier | ❌ à faire | §10 |
| ADR stack/renderer | ❌ **pas encore décidable** : une seule option est mesurée. Les critères sont posés | §8 |
| Stratégie Git non destructive | ✅ proposée, à valider | §9 |
| Arbre de projet, session et sécurité, backlog M1/M2, critères de passage | ✅ proposés, à valider | §10 à §12 |
| Revue Codex | ✅ spike S1-a : NO GO pour l'ADR, défauts corrigés ; ❌ revue du présent rapport à faire après la validation du propriétaire sur les questions ouvertes | §6 |

## 2. Ce que la préproduction change par rapport au dépôt actuel

Décisions du propriétaire du 18 décembre 2026, appliquées :

| Sujet | Avant | Décision |
|---|---|---|
| Cap | « le feeling exact de Caelestia » | **Abandonné.** Caelestia reste une référence d'ergonomie ; la préproduction V3 est la référence artistique et fonctionnelle. La salle blanche (GPL-3.0) reste. |
| DA | « Material You » (`docs/da.md`) | **Abandonnée** au profit de la charte V3 (DS-01). `docs/da.md` est gardé comme archive de la V2. |
| Barre | barre verticale permanente (PR #28) | **Contraire à la V3.** PR #28 fermée comme remplacée ; sa tête est préservée par le tag `archive/v2-qt-bar`. |
| Stack | C++20 + Qt 6.10 (1er déc.) | Ouverte : décidée par l'ADR-0001, sur une scène commune (§8). Les limites de Qt ne sont **pas** considérées comme démontrées. |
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
- Le check requis « Build Windows » est le build **.NET** de la V1. Le job « Build Qt » n'est pas requis. Une CI Rust
  devra être ajoutée et rendue requise quand la V3 aura du code de production.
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

## 8. ADR-0001 (stack et renderer) : critères, pas encore de décision

Options à mesurer **dans les mêmes conditions** (même machine, mêmes écrans, même scène : cadre + tiroir avec liste de
52 DIP, texte, survol, ouverture au ressort) :

1. **Rust + DirectComposition/Direct2D/DirectWrite**, boîte à outils écrite à la main (S1-a + texte et liste).
2. **Rust + Slint** (licence à vérifier : GPLv3, royalty-free ou commerciale ; rendu Skia ou FemtoVG ; transparence
   et fenêtres sans tampon à prouver).
3. **C++ + Qt Quick** : la V2 existe ; re-mesurer son banc `prototypes/qt-tiroirs` dans les conditions du jour.
4. C# (WinUI 3 / WPF) seulement si une des trois premières échoue ; WebView2 exclu (cause mesurée de l'échec V1).

Critères, pondération à valider avec le propriétaire :

| Critère | Mesure |
|---|---|
| Fluidité | p95/p99 des images à 144 Hz et à 60 Hz (rythme par écran), sur iGPU |
| Repos | CPU sur 60 s, aucune image produite, mémoire privée + vidéo |
| Qualité du texte | DirectWrite/ClearType vs rendu du moteur, sur fond mat et translucide, à 125 % et 300 % |
| Formes organiques | tracé unique, congés concaves animés, sans joint |
| Hit-testing et fenêtres | clics transparents, pas d'activation, z-order, plein écran des jeux |
| Accessibilité | UI Automation, focus clavier, contraste élevé |
| Coût de développement | lignes et temps pour la scène de référence ; ce qu'il faut écrire soi-même |
| Licences | redistribution, projet public, éventuelle vente |
| Maintenabilité | vitalité du projet, versions, contributeurs |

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

## 10. Arbre de projet V3 proposé (si l'ADR retient Rust)

```
Cargo.toml                   workspace (versions verrouillées, Cargo.lock versionné)
crates/
  azuria-core/               logique pure : arbre de pavage, géométrie, règles, commandes, état ; aucun HWND
  azuria-platform-win/       adaptateur Win32/COM/DWM (windows-rs), tout l'unsafe ici, RAII des handles
  azuria-ui/                 rendu, design system (jetons DS-01), composants, animations, hit-test
  azuria-services/           catalogue, images, audio, luminosité, notifications : tâches annulables, caches bornés
  azuria-session/            exe : instance unique, raccourcis, panneaux, sortie et récupération
  azuria-recovery/           si S3 le prouve nécessaire : chien de garde minimal qui rend la barre des tâches
Documentation/               préproduction, ADR (Documentation/ADR/NNNN-*.md), rapports
prototypes/                  spikes jetables
```

Si l'ADR retient Qt, l'arbre V2 (`src/core`, `src/shell`) est conservé et adapté au DS-01.

## 11. Session et sécurité (proposé, à valider en S3)

- Surcouche utilisateur, **non élevée** ; Explorer et DWM restent en place. Aucun remplacement de shell Winlogon,
  aucun service.
- Barre des tâches masquée par API documentée, avec sauvegarde de l'état et **restauration idempotente** à la sortie,
  au crash (processus de garde ou crochet de fin) et par raccourci de secours distinct.
- Aucune injection, aucun pilote, aucun hook bas niveau maintenu pendant un jeu ; rien ne touche à Secure Boot, au TPM,
  à UAC ou à Defender. Règles Vanguard de `CLAUDE.md` inchangées.
- Élévation seulement à la demande, par UAC, pour une opération précise ; pas de broker permanent.
- Journaux locaux, bornés, sans contenu de terminal, de presse-papiers ni de fichier.

## 12. Backlog M1 / M2 et critères de passage

**M1, session réversible** (après accord sur l'ADR) :
1. Workspace, CI Windows (fmt, clippy, tests), jetons DS-01 chargés depuis un seul fichier.
2. Énumération des écrans, identité stable, DPI Per-Monitor V2, `WM_DPICHANGED`, branchement à chaud.
3. Cadre par écran (S1-a durci), rythme par écran.
4. Masquage et restauration de la barre des tâches, sortie propre, raccourci de secours, récupération après kill.
5. Instance unique, configuration versionnée avec écriture atomique.

Passage M1 → M2 : 100 cycles lancer/quitter/tuer sans perte de la barre des tâches ; 1 et 2 écrans, 125 % et 300 % ;
repos < 0,5 % CPU et sous le budget mémoire ; revue Codex GO ; validation du propriétaire sur l'écran physique.

**M2, pavage** : arbre de splits binaire dans `azuria-core` (tests de propriétés), événements `SetWinEventHook`,
placement groupé `DeferWindowPos`, règles flottantes, taille minimale refusée sans boucle, swap et dépôt sur bord,
plein écran et maximisation.

Passage M2 → M3 : 1/2/3/8 fenêtres avec Explorer, Rider, Firefox, Unity, Unreal ; aucune oscillation ; focus jamais
volé ; jeu en plein écran sans cadre ni zone active.

## 13. Risques

| Risque | Gravité | Parade |
|---|---|---|
| Coût de la boîte à outils native sous-estimé | élevé | le mesurer dans S1 (texte + liste) avant l'ADR |
| Rythme d'animation multi-écrans à fréquences différentes | moyen | animations DirectComposition ou horloge par sortie (constat S1-a) |
| Glisser de fichier maintenu + Overview impossible sous Windows | moyen | spike S4 dédié, alternative par activation au survol |
| Barre des tâches non restaurée après un crash | élevé | garde séparée, raccourci de secours, tests de kill |
| Nouveau PC à 16 Go (contre 32 aujourd'hui) | moyen | budgets mémoire mesurés sur la machine cible |
| Changement de stack sans gain prouvé (V2 déjà dans les budgets) | élevé | ADR sur mesures comparables (§8) |

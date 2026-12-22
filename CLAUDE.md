# Azuria

Dépôt public `Kureo524/Azuria`. Langue de travail : français (docs, descriptions de PR) ; pour la V3, commits et titres de PR en anglais.

**Azuria V3** (lancée le 18 décembre 2026) : la préproduction de `Documentation/Azuria_V3_Preproduction/` est la
référence artistique et fonctionnelle principale. Le jalon M0 est terminé : la stack est fixée par l'ADR-0001 (Qt Quick,
cœur Rust, pont CXX-Qt). **M1 est en cours** : le code de production vit dans `azuria/` et suit
`Documentation/M0/PLAN_M1_M2.md`, lot par lot. Avant de commencer, lire, dans cet ordre :
1. `Documentation/Azuria_V3_Preproduction/README.md`, puis les documents qu'il cite ;
2. `Documentation/ADR/0001-stack-interface.md`, `Documentation/M0/PLAN_M1_M2.md` et `Documentation/BACKLOG.md` ;
3. `azuria/README.md` : l'arbre, les versions imposées et les commandes ;
4. `Documentation/M0/RAPPORT_M0.md` et `docs/contexte.md`, `docs/techno.md`, `docs/plan-refonte.md` : l'histoire du M0
   et de la V2 (C++/Qt), utile comme source d'apprentissage, mais ce n'est plus le plan.

Chaque lot passe trois relectures indépendantes avant sa PR : technique (code, tests, Windows), recette (le critère du
lot joué sur la machine) et, s'il touche l'interface, design (charte DS-01, micro-design, ergonomie). Le design est le
critère le plus important du projet. Codex n'est plus utilisé (décision du 22 décembre 2026).

Les anciennes itérations sont archivées par les tags `archive/v1-csharp`, `archive/v2-qt` et `archive/v2-qt-bar`.

## Cap du projet

Azuria est un **environnement de bureau pour Windows 11** qui apporte le plaisir quotidien et la fluidité d'un bureau
façon Arch + Hyprland à une machine qui reste un vrai Windows. Caelestia est une **référence d'ergonomie**, pas une
identité à reproduire (décision du 18 décembre 2026). Il doit être utilisable tous les jours, et **ne jamais faire ramer le
PC** : le budget de `Documentation/Azuria_V3_Preproduction/04_Technical/PERFORMANCE_BUDGET.md` est un critère d’acceptation.

Décision du propriétaire (11 novembre 2026) : **la priorité n° 1 est que Riot Vanguard fonctionne** (League of
Legends). Vanguard n'existe pas sous Linux, donc la base est Windows et Azuria est une surcouche, pas une
distribution Linux.

Ce que cette priorité impose, sans exception :

- Rien dans le noyau : aucun pilote.
- Aucune injection dans un autre processus (ni l'explorateur, ni le gestionnaire de fenêtres de Windows, ni un jeu).
- Ne jamais désactiver ni contourner Secure Boot, le TPM ou les protections de Windows dont Vanguard dépend.
- Rien qui dessine dans un jeu ou lise sa mémoire.

Un changement qui touche à l'un de ces points se discute avec le propriétaire avant d'être écrit. Accord déjà
donné (1er décembre 2026) : la fenêtre de fond d'écran d'Azuria peut être placée dans le `WorkerW` de
l'Explorateur. C'est une fenêtre à nous, reparentée, sans aucun code chargé dans l'Explorateur.

## Salle blanche vis-à-vis de Caelestia

Caelestia (`caelestia-dots`) est sous **GPL-3.0**. Le propriétaire a choisi une **réécriture sans reprise de
code** : Azuria garde le choix de sa licence.

- **Autorisé** : les README et la doc de configuration de Caelestia (des faits : modules, options, raccourcis),
  les vidéos et les captures, la spécification Material 3, la doc Qt et la doc Microsoft.
- **Interdit** : ouvrir, copier ou paraphraser les fichiers `.qml`, `.js`, `.cpp`, `.hpp`, les shaders ou les
  ressources de Caelestia ou de ses forks, pour « voir comment il fait ». Azuria est aussi en QML : la vigilance
  est de mise.
- **Aucun média de Caelestia dans le dépôt** : les références sont dans `References/`, ignoré par git.

## Git et pull requests

Les règles complètes sont dans `docs/git.md`, importées ci-dessous. Elles s'appliquent dès le premier commit.
**Pour la V3, les messages de commit et les titres de PR sont simples et en anglais** (`Add monitor-aware frame`,
`Fix launcher focus`), sans mention d'agent ni co-auteur ; les descriptions de PR restent en français.

@docs/git.md

Les réglages de la section 5 de `docs/git.md` sont appliqués sur GitHub, sauf les checks CI requis : à ajouter aux
protections de `dev` et `main` dès que la première CI existe. Si le mode auto refuse un réglage (protection de
branche, ruleset), donner la commande `gh` au propriétaire au lieu de contourner.

## Direction artistique

Toute interface suit la charte V3 : `Documentation/Azuria_V3_Preproduction/02_ArtDirection/` (`ART_DIRECTION.md`,
`DESIGN_SYSTEM.md`, `DESIGN_TOKENS.json`) et l'index des références. La DA « Material You » (`docs/da.md`) est
abandonnée : elle ne sert plus que d'archive de la V2. Pour le flou, `docs/flou-windows.md` reste une source utile.

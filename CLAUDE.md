# Azuria

Dépôt public `Kureo524/Azuria`. Langue de travail : français (commits, PR, docs).

**Refonte en cours** (décidée le 1er décembre 2026) : Azuria est réécrit en C++/Qt pour retrouver le feeling de
Caelestia. Avant de commencer, lire, dans cet ordre :
1. `docs/contexte.md` : les décisions et l'état actuel ;
2. `docs/plan-refonte.md` : le plan par phases, à suivre ;
3. `docs/techno.md` et `docs/da.md`, selon la tâche.

## Cap du projet

Azuria est un **environnement de bureau pour Windows 11** qui donne **le feeling de Caelestia** (Arch + Hyprland)
à une machine qui reste un vrai Windows. Il doit être utilisable tous les jours, et **ne jamais faire ramer le
PC** : le budget de performance du plan (§0.3) est un critère d'acceptation.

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

@docs/git.md

Les réglages de la section 5 de `docs/git.md` sont appliqués sur GitHub, sauf les checks CI requis : à ajouter aux
protections de `dev` et `main` dès que la première CI existe. Si le mode auto refuse un réglage (protection de
branche, ruleset), donner la commande `gh` au propriétaire au lieu de contourner.

## Direction artistique

Toute interface suit `docs/da.md` (DA « Material You ») : la lire avant de toucher à l'UI et passer sa checklist
(§11) avant de livrer. Le §10 liste ce qui reste à prouver sur Windows. Pour le flou (mode transparent, en
option), partir de `docs/flou-windows.md`.

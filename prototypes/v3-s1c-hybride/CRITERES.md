# S1-c : critères de réussite, fixés avant l'essai

> Question posée : un cœur **Rust** (windows-rs) relié à **Qt Quick** par **CXX-Qt** est-il un choix raisonnable pour
> Azuria V3, ou faut-il un cœur C++ ? Référence : la scène Qt Quick C++ de S1-b (`../v3-s1b-scene/qt`).
> Ce fichier est commité **avant** le code. Il a été relu par Codex avant l'essai (premier avis : NO GO, 12
> corrections ; second avis : un seul point restant, M8 ; tous repris ici). Toute modification ultérieure est datée au §6, avec sa raison.
>
> Fenêtre du spike : du 19 au 22 décembre 2026 au plus tard.

## 1. Ce qui est construit

- `core/` : crate Rust pur (catalogue, filtre, sélection, état, commandes). Aucune dépendance à Qt ni à Windows.
- `platform/` : crate Rust windows-rs (écrans, cadre DirectComposition, raccourci, mesures). Aucune dépendance à Qt.
- `app/` : le pont CXX-Qt (QObject et modèle de liste) et le démarrage. Seul endroit où Qt et Rust se rencontrent.
- Interface : **les fichiers QML de S1-b**. Tout écart est listé dans le README.

## 2. Critères éliminatoires

| # | Critère et preuve exigée |
|---|---|
| E1 | **Deux sens.** Un test dans un moteur QML réel déclenche une commande métier, vérifie la mutation du cœur Rust, la notification des propriétés concernées et la mise à jour observable du QML. Une mutation initiée par Rust actualise aussi le QML, sans interrogation périodique ni boucle de notification. |
| E2 | **Liste dynamique.** Sur le catalogue partagé de 240 entrées, vérifier après chaque modification les identifiants, rôles, valeurs, ordre et sélection attendus, notamment pour les accents, la casse, les résultats vides et la suppression de la ligne sélectionnée. Insertions, retraits et modifications **ciblés**. Toute erreur de `QAbstractItemModelTester` fait échouer le test. |
| E3 | **Asynchrone.** Terminaisons dans le désordre sur 100 requêtes rapprochées ; chaque publication est journalisée ; aucun résultat périmé n'est appliqué, même temporairement. Annulation effective et borne de concurrence déclarée vérifiées. Pendant une tâche de 500 ms, une animation et une saisie sont rejouées : aucun trou > 50 ms (≈ 7 images à 144 Hz, seuil d'un à-coup visible) dans un battement du fil UI, aucune attente synchrone du fil UI. |
| E4 | **Cycle de vie.** 1 000 cycles après 100 de chauffe : détruire les objets avant, pendant et après la mise en file des résultats. Affinité Qt de chaque mutation et destruction, aucun rappel sur objet détruit, aucun blocage, aucune tâche orpheline, aucune double libération. Arrêt pendant une tâche. Objets et tâches créés et détruits comptés. Handles, objets GDI/USER et mémoire privée relevés par lots de 100 cycles. Toute croissance persistante inexpliquée est un échec. |
| E5 | **Erreurs.** Erreur métier, panique dans une tâche, panique dans un appel venu du QML, avec le profil de livraison. Aucune panique ni exception ne traverse une frontière FFI. Aucun cas ne provoque d'arrêt brutal, de blocage ou de poursuite avec un état incohérent. Chaque frontière est documentée et relue. |
| E6 | **Cœur seul.** Sur une machine sans Qt, exécuter les tests du cœur (catalogue, filtrage, sélection, transitions d'état, commandes, erreurs). Aucune dépendance directe ou transitive à Qt, CXX-Qt ou aux API Windows dans le graphe du cœur. |
| E7 | **Autre machine.** Depuis un clone propre, produire le paquet Release par une procédure versionnée, sans étape manuelle. Sur une seconde machine Windows propre, sans SDK Qt, Rust ni Visual Studio dans le chemin, vérifier démarrage, affichage, saisie, filtrage, commande, résultat asynchrone, raccourci global et arrêt. Prérequis redistribuables documentés, journaux conservés. |
| E8 | **Licences.** Inventaire des dépendances directes et transitives, DLL, plugins et ressources distribués : version, licence retenue, mode de liaison, obligations. Toute incompatibilité ou licence non résolue est bloquante. |
| E9 | **Parité fonctionnelle** avec la scène C++ de S1-b : mêmes données, ressources, jetons et comportements. Cadre DirectComposition, placement, raccourci, clics traversants, focus, animations interrompues, satellite et patterns UI Automation. Captures, arbres UIA et résultats comparés. Toute régression reproductible est éliminatoire ; les limites communes déjà documentées restent hors décision. |
| E10 | **Chaîne de compilation** verrouillée : Qt 6.10.3, CXX-Qt 0.10.0, Rust 1.100.1 MSVC, windows-rs, MSVC et Windows SDK ; fichiers de verrouillage et commandes versionnés. Compilation propre Debug **et** Release, génération du pont, compilation QML et packaging, sans fork ni correctif local de dépendance. |

## 3. Budgets mesurés

Protocole : les deux candidats recompilés en Release sur la même machine, mêmes Qt, moteur graphique, boucle de rendu,
écrans, ressources et scénario S1-b. **Dix exécutions par candidat** au moins, en ordre alterné et équilibré. Données
brutes, médianes, extrêmes et écarts appariés publiés. Percentiles calculés par exécution avant agrégation. Toute
exclusion est motivée et conservée. Une dispersion qui empêche de conclure donne « non vérifié ».

| # | Mesure | Budget (et part de la référence S1-b) | Pourquoi cette marge |
|---|---|---|---|
| M1 | Mémoire privée, repos fermé et fin | ≤ réf. + 10 Mio (≈ +17 %) | ≈ 6 % du budget de session (180 Mio) |
| M2 | Images au repos fermé, 120 s | 0 à **chaque** exécution valide | règle du projet |
| M3 | CPU au repos fermé, 120 s | médiane ≤ 0,5 % d'un cœur et ≤ médiane de réf. + 300 ms | bruit de Qt mesuré en S1-b (15 à 2 000 ms) |
| M4 | Intervalles internes d'animation, p95 et p99 | ≤ réf. + 10 % | < 1 ms ; cadence **interne**, pas la fluidité affichée |
| M5 | Latence interne action → première image, p95 | ≤ réf. + 3 ms (≈ +33 %) ; aucune action sans image en 1 s | moins d'une demi-image à 144 Hz |
| M6 | Taille livrée, périmètre identique, redistribuables compris | ≤ réf. + 10 Mio (≈ +24 %) | une crate windows-rs + serde liées |
| M7 | Recompilation après une modification équivalente : cœur, puis QML ; médiane de 5 | cœur ≤ 30 s, QML ≤ 15 s ; écarts au C++ publiés | au-delà, l'itération artistique en souffre |
| M8 | Démarrage à chaud ; CPU, images au repos ouvert | démarrage ≤ réf. + 100 ms ; images ouvertes ≤ réf. + 5 % | sous le seuil perceptible |

Déclaré d'avance : le CPU **pendant les animations** est publié mais n'est pas un budget, S1-b ayant montré une
dispersion ×13 sur le même binaire. Le démarrage à froid (après redémarrage) est publié s'il est mesurable.

Le CPU au repos ouvert est mesuré et publié à titre informatif, sans budget éliminatoire.

**Origine des marges** : le propriétaire a demandé de définir les critères avec Codex ; il n'a pas validé chaque
marge une à une. Elles lui sont présentées telles quelles dans l'ADR, et aucune ne change après la première mesure.

## 4. Maintenabilité

**Éliminatoires** : un `unsafe` sans invariant de sûreté écrit ; un correctif local indispensable d'une dépendance ;
l'impossibilité de déboguer Rust et C++ dans la même session ; une incompatibilité de version non résolue ; aucune
procédure de sortie du pont.

**Évolution témoin**, faite à l'identique sur les deux candidats : ajouter un rôle de liste, une commande et un état
d'erreur visible en QML. Surcoût maximal accepté pour Rust : **2 × les fichiers** modifiés et **1,75 × les lignes**.

**Indicateurs publiés, non décisifs seuls** (hors code généré, lignes vides et commentaires) : lignes de C++ à la main,
blocs `unsafe` dans `app/`, contournements, lignes de pont contre lignes C++ équivalentes, difficultés rencontrées,
compatibilité annoncée et observée de CXX-Qt, rythme de publication, mainteneurs, problèmes ouverts pertinents.

## 5. Règle de décision

- **Rust recommandé** si E1 à E10, tous les budgets M et toutes les exigences du §4 sont satisfaits **et vérifiés**.
- **C++ recommandé** dès qu'une exigence obligatoire échoue de façon confirmée, quelle que soit la couche responsable :
  l'architecture hybride est jugée dans son ensemble.
- **Décision suspendue** si une preuve obligatoire manque ou si une mesure ne conclut pas. Si cela dure à la clôture du
  spike : **C++ par défaut**, en disant ce qui n'est pas démontré.
- Corrections permises pendant la fenêtre du spike ; les contrôles touchés sont rejoués, et la série comparative
  entière si les performances peuvent avoir changé.
- Aucun seuil changé après observation ne transforme un échec en réussite sans accord explicite du propriétaire.
- La préférence de langage n'est ni un critère ni un facteur de départage.

## 6. Modifications après le premier commit

Aucune.

# ADR-0001 : stack et architecture d'Azuria V3

| | |
|---|---|
| **Statut** | **Accepté et définitif** — décidé par le propriétaire le 19 décembre 2026 |
| **Interface** | **Qt Quick/QML** |
| **Cœur** | **Rust**, pour la logique et le système |
| **Pont** | **CXX-Qt**, isolé dans une seule crate (§4) |
| **Pièces** | S1-a (PR #29), S1-b et S1-c (PR #31), S2 à S4 (PR #32 à #34), scène DS-01 (`prototypes/v3-ds01/`), `Documentation/M0/` |

Ce document sépare les **faits mesurés**, les **hypothèses**, les **limites ouvertes** et les **décisions**.

## 1. Contexte et exigences

Azuria V3 est une surcouche de bureau pour Windows 11, sans pilote ni injection (règles Vanguard). Le propriétaire préfère
Rust, mais demande de ne pas le garder par préférence. La V2 (C++/Qt) l'a déçu par son rendu et par un workflow imprécis,
pas par ses performances.

Ce qui décide : transparence et formes organiques ; saisie, IME et accessibilité ; rien qui tourne au repos, moins de
180 Mio pour toute la session ; retouche artistique rapide et précise ; licence compatible avec un dépôt public.

## 2. Décision 1 : Qt Quick pour l'interface

**Faits mesurés** (S1-b, 35 exécutions, portable) :

| | Qt Quick | Rust natif | Slint |
|---|---|---|---|
| Saisie, IME, défilement, focus | fournis | à écrire | fournis |
| Accessibilité UI Automation | la plus fournie | partielle après ≈ 290 lignes de COM | partielle |
| Transparence avec le GPU | oui | oui | aucune configuration satisfaisante testée |
| Mémoire de la scène | ≈ 60 Mio | ≈ 25 Mio | 19,8 Mio (logiciel, CPU élevé) à 676,8 Mio (Skia-D3D) |

Le propriétaire a retenu Qt Quick : coût raisonnable, boîte à outils utile au développement et à la maintenance.

**Précision du 23 décembre 2026 (lot 1.4)** : le cadre des écrans, une image fixe sans texte ni interaction, est posé par
Rust dans des fenêtres Windows natives. En Qt Quick, il prenait à lui seul 250 à 400 Mio, au-delà du budget de toute la
session ; mesures dans `azuria/README.md`, « Cadre ». Tout ce qui s'anime, s'écrit ou se clique reste en Qt Quick. Approuvé par le
propriétaire le 24 décembre 2026, comme la solution la plus légère.

## 3. Décision 2 : le cœur

Question du spike S1-c : un cœur Rust relié à Qt Quick est-il raisonnable, ou faut-il du C++ ? Les critères ont été relus
par Codex et commités **avant** le code, avec cette règle : une preuve
obligatoire manquante suspend la décision, et donne C++ si elle manque encore à la clôture du spike.

### Faits mesurés

La même scène, avec les mêmes fichiers QML, derrière un cœur C++ et derrière un cœur Rust. Dix exécutions de chaque, en
ordre alterné, sur le portable.

| Critère | Résultat |
|---|---|
| E1 à E5 : deux sens, liste dynamique, asynchrone, cycle de vie, erreurs | 55 contrôles, 3 passages sur 3, et sur une autre machine ; arrêt complet pendant une recherche : 10 sur 10 |
| E6 : cœur testé sans Qt | oui, en CI sur une machine sans Qt |
| E7 : autre machine Windows | oui : construit par une machine, lancé par une autre sans outils dans le chemin |
| E8 : licences | crates MIT, Apache-2.0, Zlib, Unicode ; police Inter OFL-1.1 ; runtime Microsoft redistribuable ; Qt LGPL-3.0, liaison dynamique. Aucun composant sous GPL seule identifié. Notices à compléter avant toute distribution |
| E9 : parité avec le C++ | 8 captures sans un pixel d'écart, arbres UI Automation identiques |
| E10 : chaîne de compilation | versions imposées, Debug et Release, aucun correctif de dépendance |
| Débogage | arrêts et pas à pas dans les deux langages, dans la même session |

| Budget | C++ | Rust | Plafond |
|---|---|---|---|
| M1 Mémoire au repos | 58,8 Mio | 59,3 Mio | + 10 Mio |
| M2 Images au repos fermé | 0 | 0 | 0 |
| M3 CPU au repos, 120 s, médiane | 16 ms | 16 ms | 600 ms et réf. + 300 ms |
| M4 Intervalle interne p95 / p99 | 7,1 / 7,4 ms | 7,1 / 7,4 ms | + 10 % |
| M5 Latence interne p95 | 8,7 ms | 7,7 ms | + 3 ms |
| M6 Taille livrée | 43,4 Mio | 44,7 Mio | + 10 Mio |
| **M7 Recompilation, cœur / QML** | **6,2 / 6,2 s** | **14,3 / 14,2 s** | 30 / 15 s |
| M8 Démarrage à chaud, dont 400 ms de délai fixe commun | 613 ms | 614 ms | + 100 ms |
| Évolution témoin | 43 lignes | 62 lignes (× 1,44) | × 1,75 |

Les deux respectent les budgets. **Rust ne rend pas Azuria plus rapide.** Réserve : les médianes de CPU au repos sont
identiques, mais deux exécutions Rust sur dix montent à 1,1 et 3,6 s sur 120 s, contre 0,4 s au pire en C++. La cause n'est
pas connue. Le budget porte sur la médiane, il est donc tenu ; le maximum prévu en M1 (0,5 % d'un cœur) ne le serait pas.

### Ce que Rust coûte

- **Recompiler prend 2,3 fois plus de temps**, et le QML passe tout juste sous son plafond (14,2 s pour 15 s). Les jetons
  s'actualisent en direct sans recompiler : c'est ce qui protège la retouche artistique, pas la compilation.
- Le pont demande **deux contournements** (accents sous MSVC, QML dans la crate) et un peu de C++ (environ 60 lignes).
- Deux disciplines que le compilateur ne vérifie pas : enfermer chaque entrée contre les paniques, et changer l'état avant
  d'émettre un signal.
- CXX-Qt dépend beaucoup d'**une personne**, et son README la dit encore en développement précoce.
- **Le premier jet était défectueux** : plusieurs relectures de Codex ont révélé des défauts malgré des tests au vert.
  Ils étaient dans la logique du modèle, que le C++ peut avoir aussi, mais ce coût de mise au point est réel et n'a
  pas été mesuré côté C++.

### Ce que Rust apporte

- La logique pure et les tests des spikes S1-a à S4, déjà en Rust, peuvent être repris ; le reste sera réécrit pour la
  production. Le gain par rapport à un portage en C++ n'est pas mesuré.
- Le cœur se teste sans Qt ni Windows, et le compilateur a refusé une erreur de fil (`HMONITOR`) que C++ aurait acceptée.
- La sortie est écrite : le cœur et le QML restent, seul le pont se réécrit (`prototypes/v3-s1c-hybride/README.md`).

### Décision

**Cœur Rust, pont CXX-Qt mince, interface Qt Quick.** Tous les critères éliminatoires, tous les budgets et les exigences de
maintenabilité sont satisfaits ; c'est ce que prévoyait la règle fixée d'avance. L'avantage est la continuité et les
garanties du cœur, pas la vitesse.

Le propriétaire a jugé les surcoûts acceptables : **la recompilation plus longue ne justifie pas de renoncer à Rust**.

## 4. Règles d'architecture qui en découlent

1. `core` ne connaît ni Qt ni Windows ; `platform` ne connaît pas Qt.
2. Toute entrée appelée par Qt passe par `guard`. L'état d'abord, les signaux ensuite.
3. Qt 6.10.x en liaison dynamique (LGPL-3.0), versions verrouillées. Pas de Qt 6.8 LTS : correctifs réservés au commercial.
4. Un seul fichier de jetons pour toute l'interface, contrôlé à chaque rendu.

### La frontière CXX-Qt

CXX-Qt dépend beaucoup d'une personne : on doit pouvoir le remplacer sans toucher au reste.

- **Une seule crate, `azuria-bridge`, dépend de `cxx` et de `cxx-qt`**, et contient tout le C++ et tout l'`unsafe` du pont.
  La CI refuse ces dépendances ailleurs.
- Le pont ne décide rien : il traduit. Un appel QML devient une commande du cœur, un état du cœur devient des propriétés.
- Le cœur expose des types Rust ordinaires, jamais un type Qt (`QString`, `QVariant`…). Ses tests tournent sans Qt.
- Le QML ne voit que quelques objets nommés, décrits dans `azuria/bridge/README.md`. C'est ce contrat qu'un autre pont
  (C++ à la main, par une interface C) devrait remplir.
- Les contrôles du pont passent par ce contrat, pas par les types de CXX-Qt : ils serviraient tels quels au remplaçant.

## 5. Le workflow artistique

**Faits** : sur la scène DS-01, un changement de jetons est visible en 167 ms. Une retouche demandée par Codex, 7 fichiers et
une vingtaine de valeurs, est compilée, rendue en 48 images et recontrôlée en 22 s, sans régression. Les contrôles ont
attrapé un écart à la grille et un contraste insuffisant dans les jetons d'origine.

**Limite** : ces temps sont ceux de l'outillage, pas d'une personne. Les contrôles vérifient des règles écrites, pas le goût.
Le problème de la V2 est donc **outillé, pas encore déclaré résolu** : il le sera quand le propriétaire aura jugé la scène et
demandé sa propre retouche.

## 6. Limites ouvertes

- **Fluidité affichée : non mesurée.** Nos cadences sont prises dans l'application. Elles ne prouvent pas ce que l'écran
  montre. Le propriétaire a autorisé une mesure réelle avec
  PresentMon, par élévation ponctuelle ; elle reste à faire.
- « Autre machine » veut dire un Windows Server 2025 sans carte graphique, pas un second PC sous Windows 11.
- CPU **pendant** les animations : non concluant, dispersion de 1 à 24 sur un même programme.
- Non couverts : écran physique à 300 %, flou, IME, lecteur d'écran, nouveau PC à 16 Go.
- Vanguard : aucun essai avec un jeu réel.

## 7. À rouvrir si

- une version de Qt nécessaire n'est pas prise en charge par CXX-Qt, ou le projet s'arrête ;
- la recompilation dépasse 30 s (cœur) ou 15 s (QML) sur le vrai code : le spike est petit, elle risque de monter
  avec le volume du code ;
- la session dépasse 180 Mio, ou le propriétaire refuse le rendu de la scène DS-01.

# ADR-0001 : stack et architecture de l'interface d'Azuria V3

- **Statut** : proposé le 18 décembre 2026, **deux décisions du propriétaire attendues** (§5).
- **Pièces** : `prototypes/v3-s1-cadre-rust/` (PR #29), `prototypes/v3-s1b-scene/` et son `RAPPORT.md` (PR #31),
  spikes S2 à S4 (PR #32 à #34), `Documentation/M0/RAPPORT_M0.md` ; revues Codex résumées au §6 du rapport M0
  (revue finale : « NO GO en l'état, GO après corrections documentaires », corrections appliquées ici).

## 1. Contexte

Azuria V3 est une surcouche de bureau pour Windows 11 : cadre organique par écran, panneaux qui émergent du cadre,
launcher avec satellite, Overview, pavage dynamique ; sans pilote ni injection (règles Vanguard). La préproduction
proposait « Rust-first » sans l'avoir mesuré, et demandait de ne pas condamner Qt ni C# sans preuve. Le propriétaire
préfère Rust. La V2 (C++/Qt) l'a déçu par son **rendu artistique et ergonomique** et par un **workflow imprécis**, pas
par ses performances.

## 2. Exigences qui décident

1. Transparence par pixel, formes organiques précises, animations interruptibles à la fréquence de chaque écran.
2. Saisie de texte (IME compris), focus, défilement, navigation clavier, **accessibilité UI Automation**.
3. Rien qui tourne au repos ; budget mémoire V3 < 180 Mio pour **toute la session** (tous processus).
4. Itération rapide et précise sur le design system (DS-01), contributeurs possibles plus tard.
5. Licence compatible avec un dépôt public et une distribution éventuelle.

## 3. Ce que les mesures ont établi, et leurs limites

- **Le cadre, le masque de clics, le placement en pixels physiques, le raccourci global, le flou, la gestion des
  fenêtres (S2), la session (S3) et l'Overview (S4) sont du code natif Windows dans tous les cas.** Aucune boîte à
  outils ne les fournit : il y a deux choix distincts, la couche d'interface et le langage du cœur.
- **Slint, parmi les configurations testées et pour ces exigences** : transparence noire avec ses moteurs OpenGL ;
  Skia-D3D à ≈ 677 Mio (2 exécutions) ; Skia logiciel à ≈ 75 % d'un cœur sur toute la durée des cycles
  d'animation (10 exécutions) ; images non observables hors OpenGL (limite d'instrumentation) ; licence gratuite avec
  attribution et interdiction d'exposer ses API.
- **Qt Quick et Rust natif** : intervalles internes médians ≈ 6,9 ms (p99 7,4 et 7,6 ms) sur l'écran à 144 Hz,
  avec des maxima de 63 ms (Qt) et 77 ms (natif) ; ces horodatages internes **ne prouvent pas** les présentations
  effectives (pas de trace ETW). Aucune image au repos launcher fermé ; CPU au repos fermé faible mais non nul pour
  Qt (médiane 0,27 s sur 120 s, jusqu'à 2 s), quasi nul en natif (≤ 31 ms). Mémoire stable : ≈ 58–60 Mio contre
  ≈ 25 Mio, **pour la scène seule** (un processus, matière opaque, sans flou, catalogue réel ni Overview) ; l'écart
  de ≈ 35 Mio pèse près de 20 % du budget de session.
- **La boîte à outils** : Qt fournit saisie, IME, défilement, focus ; son arbre UIA est le plus fourni (sans preuve
  au lecteur d'écran). En natif, tout a été écrit à la main, et l'accessibilité reste partielle après ≈ 290 lignes
  de COM. C'est l'argument le plus solide de M0.

## 4. Décision 1 : la couche d'interface

| | Qt Quick | Rust natif (Direct2D/DirectWrite, boîte à outils maison) | Slint |
|---|---|---|---|
| Saisie, IME, défilement, focus | fournis | à écrire (IME absent du prototype) | fournis |
| Accessibilité UIA | la plus fournie observée | partielle, coûteuse | partielle (boutons sans `Invoke`) |
| Transparence + GPU sous Windows | oui | oui | pas de configuration satisfaisante testée |
| Mémoire (scène) | ≈ 60 Mio | ≈ 25 Mio | 19 Mio (logiciel, CPU élevé) à 677 Mio (Skia-D3D) |

**Proposition : Qt Quick.** C'est la seule couche mesurée qui réunit transparence GPU, saisie complète et
accessibilité, avec un rendu des formes fidèle aux maquettes. Le natif reste un repli si Qt rencontrait un problème
bloquant, pas une voie par défaut.

## 5. Décision 2 : le langage du cœur

S1-b ne départage pas ces deux options, qui partageraient la même interface Qt Quick :

| | A. Cœur C++20 | B. Cœur Rust, interface Qt Quick via un pont (cxx-qt) |
|---|---|---|
| Pour | expérience V2 et sa plomberie (`archive/v2-qt`) ; pas de pont ; une chaîne de build (CMake) | préférence du propriétaire ; spikes S1-a à S4 déjà en Rust ; sûreté mémoire du cœur |
| Contre | portage des spikes Rust (coût et risques de régression : durée de vie COM, rappels, ré-entrance) | deux chaînes de build (CMake + Cargo) ; pont, frontières de responsabilité, débogage mixte, déploiement : **non mesurés** |
| Langages | C++ + QML | Rust + C++ (pont) + QML |

**Proposition** : ne pas trancher sans preuve. Deux voies, au choix du propriétaire :

1. **Faire le spike S1-c** (2 à 3 jours) : la scène S1-b avec un cœur Rust et l'interface Qt Quick via cxx-qt, comparée
   à la même scène en C++. **Critères d'acceptation fixés avant l'essai** : modèle dynamique (catalogue, filtre,
   sélection) exposé au QML ; événements Win32 (WinEvent, raccourci) remontés vers l'interface ; échanges entre fils ;
   destruction propre des objets ; erreurs propagées ; temps de compilation incrémentale après une modification du
   cœur et du QML ; débogage pas à pas des deux côtés ; déploiement (taille, DLL) ; mémoire et repos dans les mêmes
   conditions que S1-b. B est retenu s'il passe tous les critères sans contournement lourd ; sinon A.
2. **Renoncer explicitement au Rust pour le cœur** et partir sur A.

## 6. Le « workflow imprécis » de la V2

Le choix de stack ne suffit pas à le régler. M0 a mis en place des garde-fous (jetons DS-01 en une seule source,
scènes de référence, captures sur fond neutre, comparaison aux maquettes, revues Codex des captures), mais leur effet
n'est pas prouvé. **Proposition** : avant M2, faire valider au propriétaire une scène DS-01 en Qt Quick, puis
chronométrer une modification artistique demandée par lui (rayon, espacement, animation, jonction, texte, deux DPI),
et juger la précision obtenue et la facilité de correction.

## 7. Conséquences (si Qt Quick est accepté)

- Qt 6.10.x en liaison dynamique (LGPL-3.0), versions verrouillées dans la CI ; jamais Qt 6.8 LTS (correctifs
  réservés au commercial). Licence du dépôt toujours à décider.
- Le budget de performance (défini par métrique, état, durée et ensemble des processus), la règle « aucune image au
  repos » et le rythme par écran restent des critères d'acceptation de chaque PR.
- À rouvrir si : un besoin Windows ne passe pas par Qt sans contournement lourd ; la mémoire de session dépasse le
  budget sur le nouveau PC (16 Go) ; la validation artistique du §6 échoue.

## 8. Réserves (revue Codex, reprises telles quelles)

> Série recevable pour documenter la faisabilité, les coûts d'intégration Windows, l'accessibilité observée et les
> ressources mesurées. Les métriques temporelles internes sont descriptives et propres à chaque moteur. Elles ne
> permettent aucun classement inter-stack de la latence affichée ou de la fluidité. Les configurations Slint
> d'appoint restent exploratoires.

Non couverts : écran à 300 %, variante translucide et flou, lecteur d'écran, IME, nouveau PC. Le CPU des cycles
d'animation est non concluant (voir le rapport S1-b).

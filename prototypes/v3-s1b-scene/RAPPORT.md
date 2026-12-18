# S1-b : comparaison Rust natif, Slint et Qt Quick sur une scène commune

> Jalon M0 d'Azuria V3, 18 décembre 2026. Scène et protocole : `README.md`. Code : `qt/`, `slint/`, `native/`,
> `common/` (Rust partagé par Slint et natif). Sorties brutes : `resultats/bench/*.json` (horodatages compris),
> synthèse : `resultats/synthese.md`, arbres d'accessibilité : `resultats/uia/*.txt`, captures : `captures/`.

## 1. Ce qui a été construit

La même scène trois fois : cadre fin par écran, launcher qui émerge du cadre par des congés concaves d'un seul tracé,
recherche éditable, liste filtrée (240 entrées, Inter embarquée, 24 icônes), survol, sélection clavier, satellite
qui naît des trois points, ressort critique identique (raideur 700), masque de clics, raccourci global, mode banc.

| | Qt Quick 6.10.3 (C++) | Slint 1.19.1 (Rust) | Rust natif (windows-rs 0.101) |
|---|---|---|---|
| Interface | QML (`Shape`, `ListView`, `TextInput`, `FrameAnimation`) | `.slint` (`Path`, `Flickable`, `TextInput`) | Direct2D + DirectWrite + WIC, tout à la main |
| Plomberie Windows | C++ : cadre DComp, placement, masque, raccourci | Rust (`common/`) + sous-classement du HWND | Rust (`common/`) + boucle de messages propre |
| Jetons DS-01 | lus tels quels depuis le JSON (`Ds` en contexte) | **générés** en global Slint par `build.rs` | lus depuis le JSON, couleurs en struct |
| Moteur retenu | RHI Direct3D 11, boucle `threaded` | **Skia logiciel** (voir §4) | DirectComposition |

**Constat transversal** : dans les trois cas, le cadre, le masque de clics, le placement en pixels physiques, le
raccourci global et (à venir) le flou sont du **code natif Windows**. Aucune boîte à outils ne les fournit. Le choix
de stack porte donc sur la couche « contenu interactif » (texte, liste, saisie, focus, accessibilité, animations), et
une architecture hybride (cœur et cadre natifs + boîte à outils pour le contenu) est la forme réelle des trois
candidats.

## 2. Coût d'implémentation et maintenabilité

Lignes non vides et hors commentaires, au commit du banc :

| | Qt | Slint | Natif |
|---|---|---|---|
| Interface (QML / .slint / rendu à la main) | 511 | 320 | ≈ 700 (rendu, mise en page, saisie, survol) |
| Plomberie, catalogue, banc | 609 (C++) | 450 (Rust) + 487 partagés | ≈ 360 + 487 partagés |
| Accessibilité | 0 ligne dédiée (propriétés `Accessible.*` dans le QML) | 0 ligne dédiée (`accessible-*`) | **≈ 290 lignes de COM** (`uia.rs`) |
| Ce qu'il a fallu écrire soi-même | rien de plus | ressorts cadencés, sous-classement pour la perte d'activation | **tout** : saisie (curseur, Ctrl+A, paires UTF-16), mise en page, défilement, survol, fondus, couches d'opacité, cache DirectWrite, UIA |

Pièges rencontrés pendant l'écriture (temps perdu, et ce qu'un contributeur retrouverait) :

- **Qt** : noms réservés en QML (`H`, `top`, `right`, `escape`) ; ordre de mise à jour d'un ressort fait maison
  (le launcher ne se cachait jamais : bug trouvé par le banc, corrigé) ; placement natif obligatoire avec des écrans
  à échelles différentes (connu depuis la V2). Outillage mûr : compilation QML, `qmllint`, messages clairs.
- **Slint** : trois pièges coûteux et **silencieux** :
  1. le moteur par défaut (femtovg, OpenGL) et Skia-OpenGL rendent la **transparence en noir** sous Windows ;
  2. Skia-D3D rend bien la transparence mais coûte **279 Mio** en pose statique et **684 Mio** après un banc ;
  3. `set_rendering_notifier` renvoie `Ok` mais **n'est jamais appelé** avec Skia-D3D et le moteur logiciel :
     les images y sont **inobservables** par l'API publique.
  S'y ajoutent : fenêtre winit créée seulement au premier affichage (DPI par écran à déclarer avant tout code
  natif), noms réservés (`row`, `accept`), absence d'événement de perte d'activation (sous-classement du HWND),
  ressorts à cadencer par minuteur (le chaînage sur le rendu perd des images avec Skia).
- **Natif** : erreurs de compilation fréquentes mais localisées (API windows-rs qui évoluent) ; un bug classique
  de `match` (constante non importée traitée comme variable attrape-tout), vu grâce aux avertissements ; ré-entrance
  du `wndproc` pendant les appels Win32 ; **l'accessibilité est un chantier à part entière**.

## 3. Dépendances, tailles, licences

| | Qt | Slint | Natif |
|---|---|---|---|
| Livré | 42 Mio (exe 0,4 Mio + DLL et plugins Qt, `windeployqt`) + runtime MSVC | 27 Mio, un seul exe (Skia lié) | 0,6 Mio, un seul exe |
| Dépendances | Qt (Core, Gui, Qml, Quick, QuickShapes…) | 391 crates (dont Skia) | 34 crates (windows-rs, serde_json, unicode-normalization) |
| Licence de la boîte à outils | LGPL-3.0 (liaison dynamique, déjà le cas en V2) ; Qt 6.8 LTS réservée au commercial après 6.8.3 | GPL-3.0 **ou** Royalty-free 2.0 (gratuit pour une appli de bureau, **attribution obligatoire** : `AboutSlint` ou badge sur la page de téléchargement ; **interdit de distribuer une appli qui expose les API de Slint**) ou commerciale | MIT/Apache-2.0 |
| Vitalité | très mûre, sociétés et communauté larges | active (1.x régulières), éditeur unique (SixtyFPS) | Microsoft (windows-rs) |

## 4. Limitations Windows constatées et parades

| Limite | Qt | Slint | Natif | Parade |
|---|---|---|---|---|
| Fenêtre plein écran transparente coûteuse | oui (2 tampons écran, V2) | oui (même modèle) | non (DComp sans tampon) | cadre natif DComp pour tous |
| Transparence par pixel | ✅ D3D11 | ⚠️ seulement Skia-D3D (lourd) et logiciel ; noire en OpenGL | ✅ | Slint : Skia logiciel |
| Clic traversant hors des surfaces | région de fenêtre (`setMask`) | région Win32 sur le HWND winit | région Win32 | identique pour tous ; la région découpe aussi le rendu |
| Flou d'arrière-plan | aucun accès direct | aucun accès direct | aucun accès direct dans DComp | `Windows.UI.Composition` (HostBackdrop) en natif, prouvé en V2 (`docs/flou-windows.md`) : **non refait dans S1-b**, fallback opaque/translucide documenté |
| Rythme par écran (144 + 59 Hz) | géré par Qt (fil de rendu par fenêtre) | non observable | `WaitForVBlank` de la sortie de l'écran (S1-a) | — |
| Perte d'activation (clic extérieur) | `onActiveChanged` | à reconstruire (sous-classement) | `WM_ACTIVATE` | — |
| Accessibilité UIA | pont Qt complet | AccessKit, partiel (voir §6) | tout à écrire | — |

## 5. Mesures : 35 exécutions, ordre tournant (18 décembre 2026, 16:07 → 18:51)

Machine : portable Ryzen 7 5800H, Radeon intégrée, Windows 11 26H2 build 26300 ; launcher sur l'écran 1
(1920 × 1080, 144 Hz, 125 %), cadre sur les deux écrans ; matière opaque. Commit `e4eb12c`. 10 exécutions par
candidat principal, en ordre tournant ; Slint femtovg (3) et Skia-D3D (2) en appoint. Scénario : 30 cycles
(ouvrir, taper, ↓↓↓, satellite interrompu puis rouvert, Échap, effacer, fermer, avec une fermeture interrompue un cycle
sur deux), puis 120 s de repos launcher fermé et 60 s ouvert. Mémoire et CPU par les compteurs du processus
(`GetProcessMemoryInfo`, `GetProcessTimes`), identiques pour les trois.

| Mesure | native | qt | slint-femtovg | slint-skia | slint-skia-software |
|---|---|---|---|---|---|
| Exécutions | 10 | 10 | 3 | 2 | 10 |
| Images observables | oui | oui | oui | non | non |
| Mémoire privée, repos fermé (Mio) | 24.9 (24.2–25.3) | 60.3 (59.8–61.4) | 161.9 (160.1–163.1) | 676.8 (675.0–678.7) | 19.8 (19.0–20.4) |
| Mémoire privée, fin (Mio) | 24.9 (24.1–25.3) | 58.2 (57.7–59.2) | 161.9 (160.0–163.0) | 676.9 (675.2–678.6) | 19.3 (18.8–19.5) |
| Working set, fin (Mio) | 38.5 (38.1–41.5) | 75.9 (74.3–76.6) | 164.5 (163.8–165.6) | 608.9 (600.5–617.3) | 45.1 (44.8–45.4) |
| CPU des 30 cycles (ms) | 20546.9 (4593.8–22468.8) | 10140.6 (2093.8–27562.5) | 32593.8 (23843.8–37140.6) | 19890.6 (19078.1–20703.1) | 64421.9 (63515.6–66234.4) |
| CPU des cycles, % d'un cœur | 23.6 (5.3–25.9) | 12.1 (2.5–32.8) | 38.7 (28.1–44.1) | 23.6 (22.7–24.6) | 75.0 (74.1–76.4) |
| CPU repos fermé, 120 s (ms) | 7.8 (0.0–31.2) | 265.6 (15.6–2000.0) | 15.6 | 23.4 (15.6–31.2) | 0.0 (0.0–93.8) |
| Images, repos fermé | 0.0 | 0.0 | 0.0 | n/m | n/m |
| CPU repos ouvert, 60 s (ms) | 257.8 (156.2–437.5) | 289.1 (31.2–671.9) | 656.2 (625.0–734.4) | 203.1 (187.5–218.8) | 367.2 (343.8–437.5) |
| Images, repos ouvert | 112.0 (112.0–267.0) | 112.0 (112.0–113.0) | 113.0 | n/m | n/m |
| Intervalles d'animation, p50 (ms) | 6.9 (6.9–6.9) | 6.9 (6.9–6.9) | 6.9 (6.9–6.9) | n/m | n/m |
| Intervalles d'animation, p95 (ms) | 7.3 (7.3–7.3) | 7.2 (7.2–7.2) | 7.3 (7.3–7.4) | n/m | n/m |
| Intervalles d'animation, p99 (ms) | 7.6 (7.5–7.6) | 7.4 (7.3–7.5) | 14.1 (8.2–14.2) | n/m | n/m |
| Intervalles d'animation, max (ms) | 65.7 (37.4–77.0) | 59.4 (41.7–63.3) | 55.4 (49.4–65.2) | n/m | n/m |
| Intervalles > 1,5 × budget (%) | 0.1 (0.1–0.2) | 0.0 (0.0–0.1) | 1.1 (1.0–1.2) | n/m | n/m |
| Latence action → image, p50 (ms) | 1.7 (1.6–1.7) | 4.7 (4.6–5.0) | 1.0 (0.9–1.0) | n/m | n/m |
| Latence action → image, p95 (ms) | 2.4 (2.3–2.5) | 9.2 (8.9–9.5) | 5.2 (5.0–5.2) | n/m | n/m |
| Actions sans image en 1 s | 0.0 | 0.0 | 0.0 | n/m | n/m |

Médiane des exécutions, (min–max) entre parenthèses ; « n/m » : non mesurable avec cette configuration.

### Comment lire ces chiffres (réserves de la revue Codex, reprises telles quelles)

- **Les intervalles et latences sont descriptifs, propres à chaque moteur** : Qt horodate `frameSwapped`, Slint
  `AfterRendering` (avant la présentation), le natif le retour de `Commit()`. Ils montrent que chaque stack tient la
  cadence de l'écran à 144 Hz, mais **ne classent pas** la fluidité ni la latence affichées. Il faudrait une trace
  de présentation commune (ETW/PresentMon), qui demande des droits administrateur ou l'appartenance au groupe
  « Performance Log Users ».
- **Slint Skia logiciel et Skia-D3D : images non observables** (le notificateur de rendu n'est jamais appelé),
  d'où « n/m ». Ce n'est pas un défaut de rendu constaté, c'est une mesure impossible. Les chiffres femtovg ne se transposent pas aux autres moteurs.
- **CPU des 30 cycles : non concluant.** Pour un nombre d'images voisin (Qt 11 560–11 574, natif 11 946–12 111), il
  varie fortement d'une exécution à l'autre : Qt en deux groupes (cinq entre 2,1 et 5,8 s, cinq entre 14,5 et
  27,6 s), le natif surtout entre 19,7 et 22,5 s avec deux valeurs isolées et consécutives (11,5 et 4,6 s, exécutions
  7 et 8). Hypothèse non vérifiée : l'attente de synchronisation du pilote (active ou bloquante) imputée au
  processus ; alimentation, fréquences et charge concurrente n'ont pas été relevées. Seul Slint Skia logiciel se distingue nettement et de façon stable (≈ 75 % d'un cœur
  pendant les animations : tout le rendu est fait par le processeur).
- **Anomalie** : l'exécution native n° 4 compte 267 images au repos ouvert (≈ 112 ailleurs) : une seule rafale
  d'≈ 1 s d'animation 55 s après le début du repos, non reproduite ; cause externe probable (souris ou activation),
  non établie.
- **Repos** : aucune stack ne produit d'image launcher fermé ; launcher ouvert, ≈ 112 images par minute : le
  clignotement du curseur (attendu). Qt garde un peu d'activité launcher fermé (médiane 0,27 s de CPU sur 120 s,
  jusqu'à 2 s), le natif presque rien (≤ 31 ms) : écart réel mais minuscule (≤ 1,7 % d'un cœur au pire).
- **Chiffres Slint préliminaires** (279 Mio en pose statique, 684 Mio après un banc, Skia-D3D) : mesurés avant la
  série, hors JSON versionnés ; la valeur de référence est celle de la série (≈ 677 Mio, 2 exécutions).
- **Mémoire** : mesure fiable et stable entre exécutions, **pour la scène seule**. Natif ≈ 25 Mio, Qt ≈ 58–60 Mio, Slint Skia logiciel
  ≈ 19–20 Mio, Slint femtovg ≈ 162 Mio, **Slint Skia-D3D ≈ 677 Mio** (au-delà du budget V3 de 180 Mio).
- La 300 %, la variante translucide, le flou, le satellite au clavier seul et le lecteur d'écran ne sont pas couverts
  par cette série.

## 6. Accessibilité, vérifiée avec l'arbre UI Automation réel

`resultats/uia/*.txt`, même pose (recherche « ne », deuxième entrée sélectionnée, satellite ouvert) :

- **Qt** : `List` avec `Selection`, `ListItem` avec `SelectionItem` (sélection exacte), `Edit` avec `Value` +
  `Text`, satellite en `Menu`/`MenuItem` avec `Invoke`, boutons « Actions pour … ». Défaut : `Invoke` et `Value`
  exposés sur presque tous les nœuds (bruit pour un lecteur d'écran).
- **Slint** : `List` avec `Selection`, entrées `SelectionItem`, `Edit` avec `Value` + `Text`. Défauts : boutons
  **sans `Invoke`**, satellite exposé comme une liste, nœuds `Text`/`Image` redondants sous chaque entrée.
- **Natif** : après correction, `SelectionItem`, `Value` et `Invoke` ; il manque `Selection` sur la liste, le
  pattern `Text`, les boutons « trois points », les événements UIA (changement de sélection, de focus).

Aucune stack n'a été validée au lecteur d'écran (Narrateur) ni au clavier seul sur le satellite : à faire avant M3.

## 7. Synthèse

| Critère (poids proposé) | Qt Quick | Slint | Rust natif |
|---|---|---|---|
| Rendu des formes organiques, précision visuelle (élevé) | ✅ `Shape` à courbes, fidèle aux maquettes | ✅ fidèle (Skia) | ✅ contrôle total (Direct2D) |
| Transparence + GPU sous Windows (bloquant) | ✅ D3D11, 58–60 Mio | ❌ aucune configuration satisfaisante : OpenGL = transparence noire, Skia-D3D = 677 Mio, logiciel = 75 % d'un cœur en animation | ✅ DComp, ≈ 25 Mio |
| Saisie de texte, focus, défilement, IME (élevé) | ✅ fournis | ✅ fournis | ❌ tout à écrire (IME absent) |
| Accessibilité UIA (élevé) | ✅ la plus complète | ⚠️ partielle | ❌ ≈ 290 lignes COM pour une couverture partielle |
| Coût et vitesse d'itération sur l'UI (élevé) | ✅ déclaratif, outillage mûr | ✅ le plus concis | ❌ le plus lent : chaque composant à la main |
| Design system partagé | ✅ JSON lu tel quel | ✅ jetons générés | ⚠️ à construire |
| Mémoire, taille livrée (moyen) | ⚠️ 60 Mio, 42 Mio livrés | ✅/❌ selon le moteur | ✅ 25 Mio, 0,6 Mio |
| Licences, pérennité (moyen) | ✅ LGPL dynamique, très mûr | ⚠️ attribution, éditeur unique, API non exposables | ✅ |
| Langage souhaité par le propriétaire | ❌ C++ (ou pont Rust ↔ Qt à prouver) | ✅ Rust | ✅ Rust |

**Conclusion du spike** : parmi les configurations testées, Slint n'en a aucune qui satisfasse ensemble
transparence, coût CPU et mémoire pour ce shell sous Windows. Entre Qt Quick et le natif, les ressources séparent peu (≈ 35 Mio d'écart, les deux très sous
le budget) ; ce qui les sépare, c'est le coût de la boîte à outils : le natif exige d'écrire et de maintenir saisie,
IME, mise en page, défilement et accessibilité. L'ADR en tire la recommandation.

# Contrat du pont (`azuria-bridge`)

Ce que le QML voit du reste d'Azuria. Un autre pont (C++ à la main, par une interface C) devrait remplir exactement ce
contrat pour remplacer CXX-Qt sans toucher au cœur ni au QML (ADR-0001, §4).

## Module QML `Azuria`

| Type | Membre | Sorte | Contrat |
|---|---|---|---|
| `AppBridge` | `version` | propriété `string`, constante | version du produit, celle de `azuria_core::version()` |
| `AppBridge` | `ready(seenVersion)` | méthode | appelée par `Main.qml` une fois chargé, avec la version qu'il lit ; sert à l'autotest |

| `DesignSystem` (singleton) | `tokens` | propriété `string`, notifiée | texte JSON des jetons, déjà validé par `azuria_core::tokens` ; lu seulement par `Theme.qml` |
| `DesignSystem` | `error` | propriété `string`, notifiée | en retouche, raison du refus du dernier fichier enregistré ; vide sinon |
| `DesignSystem` | `mode` | propriété `string`, constante | `window`, `fullscreen` ou `render` |
| `DesignSystem` | `outDir`, `renderWidth`, `renderHeight` | propriétés, constantes | planche : dossier des images et taille de la scène en DIP |
| `DesignSystem` | `probe(image, request)` | méthode | taille de l'image et part des pixels de la couleur attendue dans chaque zone ; rend des contrôles en JSON |
| `DesignSystem` | `finish(checks)` | méthode | fin de la planche : les contrôles de chaque pose, en JSON |
| `DesignSystem` | `loaded()` | méthode | appelée par `Scene.qml` dès sa création ; sans elle, Rust ne lance pas la boucle d'événements |
| `LauncherModel` | modèle de liste | `QAbstractListModel` | rôles `name`, `description`, `icon`, `kind`, `favorite` ; lignes changées par insertions et retraits ciblés, jamais par remise à zéro |
| `LauncherModel` | `query` | propriété `string`, lecture et écriture, notifiée | filtre immédiat ; une recherche en cours est annulée, même si la requête ne change pas |
| `LauncherModel` | `count`, `selectedRow`, `busy` | propriétés notifiées | nombre de lignes ; ligne sélectionnée (-1 si vide) ; une recherche de fond est en cours |
| `LauncherModel` | `errorText` | propriété `string`, notifiée | dernière erreur (métier ou panique rattrapée) ; effacée dès que `query`, `search` ou `toggleFavorite` aboutit ; « aucun catalogue installé » tant qu'il en manque un |
| `LauncherModel` | `search(query)` | méthode | recherche de fond ; la dernière demande gagne ; rend sa génération |
| `LauncherModel` | `published(generation)` | signal | un résultat de recherche vient d'être appliqué |
| `LauncherModel` | `select(row)`, `toggleFavorite(row)`, `get(row)` | méthodes | sélection ; favori ajouté en fin ou retiré ; rôles d'une ligne par nom |
| `BridgeProbe` | (version de test) | objet | sonde de l'autotest : ressources, compteurs, pannes, cycles de vie ; absente du produit |

Entrées de l'interface : `qrc:/qt/qml/Azuria/qml/Main.qml` (le socle) et `qrc:/qt/qml/Azuria/qml/Scene.qml` (scène et
planche du design system) ; dans la version de test, `qrc:/qt/qml/Azuria/selftest/BridgeTest.qml` (autotest du pont). Polices : `qrc:/qt/qml/Azuria/qml/fonts/`.

## Règles

- Le pont traduit, il ne décide rien : un appel QML devient une commande du cœur, un état du cœur devient des propriétés.
- Toute méthode invocable (`#[qinvokable]`), toute écriture de propriété, toute méthode de modèle (`data`,
  `rowCount`, `roleNames`), tout constructeur qui calcule et toute fermeture mise dans la file de Qt passent par
  `guard::guard`, corps entier compris : une panique y est rattrapée, comptée (`guard::caught`) et notée sur la sortie
  d'erreur. N'y passent pas : les accesseurs générés par CXX-Qt, les constructeurs qui ne font que remplir des champs
  (`AppBridge`, `DesignSystem`) et les méthodes triviales de la sonde de test. Ils doivent rester sans panique possible :
  une panique là arrêterait le processus.
- **L'état d'abord, les signaux ensuite** : un appel calcule tout ce qui peut échouer, modifie l'objet par des
  affectations qui ne paniquent pas, puis émet ses signaux. Entre un `begin…Rows` et son `end…Rows`, une seule
  affectation. Une panique laisse donc les lignes et la requête d'avant l'appel (une recherche en
  cours peut avoir été annulée), et l'erreur s'affiche dans `errorText`.
- Un signal peut rendre la main à un gestionnaire QML qui rappelle le modèle : pendant un changement de lignes, la
  commande est remise dans la file de Qt (`postpone`) avec le rang et l'élément choisis à sa réception ; après chaque
  signal d'une réception, le jeton est revérifié.
- Un résultat de fond est revérifié dans le fil de Qt juste avant d'être appliqué : périmé, ou destiné à un objet
  détruit (la mise en file échoue), il est jeté. Détruire un modèle n'attend jamais ses tâches.
- Ne jamais détruire un modèle de façon synchrone depuis un de ses gestionnaires : CXX-Qt tient un verrou pendant
  l'exécution d'une fermeture mise en file, et le fil de Qt se bloquerait. Le `destroy()` du QML est différé, donc sûr.
- Les favoris modifiés appartiennent à leur `LauncherModel` : ils ne sont ni partagés entre deux modèles, ni enregistrés.
- Le cœur n'expose jamais de type Qt (`QString`, `QVariant`…).
- Tout le C++ et tout l'`unsafe` du pont restent dans ce crate.

## Contournements de CXX-Qt 0.10

1. **QML dans le crate** : CXX-Qt refuse un fichier QML hors du crate. `build.rs` recopie `azuria/ui/qml/*.qml` et
   `azuria/ui/fonts/*.ttf` dans `bridge/qml/` (ignoré par git), seulement s'ils ont changé.
2. **`/utf-8`** : le C++ produit par `qmlcachegen` est compilé sans ce drapeau sous MSVC. Il est passé à tout le C++ par
   `azuria/.cargo/config.toml`.
3. **Initialisation** : `start` appelle `cxx_qt::init_crate!` pour `cxx_qt_lib` et `azuria_bridge`, comme CXX-Qt le
   documente pour un crate lié en bibliothèque. Sans ces appels, l'autotest passe aussi aujourd'hui : c'est une
   précaution, pas un correctif prouvé.
4. **Anticrénelage** : Qt ne laisse régler le multiéchantillonnage des fenêtres qu'en C++ (`QSurfaceFormat`). Une
   fonction de quatre lignes, `include/azuria/surface.h`, le fait avant la première fenêtre.
5. **Testeur de modèle** (version de test) : `QAbstractItemModelTester` n'existe qu'en C++ et dans Qt Test.
   `include/azuria/selftest.h` l'attache au modèle ; le module Qt Test n'est lié qu'avec la fonctionnalité `selftest`.
6. **Méthodes héritées** : `beginInsertRows` et consorts sont déclarés `unsafe` (`#[inherit]`) ; leur seul appelant,
   `LauncherModel::apply`, garantit qu'un `begin` est toujours suivi de son `end` dans le fil de Qt.

## Retouche en direct

`azuria.exe --scene --tokens fichier.json` : un fil lit la date du fichier toutes les 150 ms et, à chaque changement,
le relit, le valide par le cœur et pousse le texte dans le fil de Qt (`qt_thread().queue`). Le fil n'existe qu'avec
`--tokens` : la scène livrée et le produit n'ont rien qui tourne au repos.

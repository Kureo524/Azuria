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

Entrées de l'interface : `qrc:/qt/qml/Azuria/qml/Main.qml` (le socle) et `qrc:/qt/qml/Azuria/qml/Scene.qml` (scène et
planche du design system). Polices : `qrc:/qt/qml/Azuria/qml/fonts/`.

## Règles

- Le pont traduit, il ne décide rien : un appel QML devient une commande du cœur, un état du cœur devient des propriétés.
- Toute méthode invocable (`#[qinvokable]`) et tout rappel appelé par Qt passent par `guard::guard`, corps entier
  compris : une panique y est rattrapée. Le constructeur (`Default`) et les accesseurs de propriétés générés par CXX-Qt
  n'y passent pas : ils doivent rester sans panique possible. Une panique là arrêterait le processus (cxx), sans
  comportement indéfini.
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

## Retouche en direct

`azuria.exe --scene --tokens fichier.json` : un fil lit la date du fichier toutes les 150 ms et, à chaque changement,
le relit, le valide par le cœur et pousse le texte dans le fil de Qt (`qt_thread().queue`). Le fil n'existe qu'avec
`--tokens` : la scène livrée et le produit n'ont rien qui tourne au repos.

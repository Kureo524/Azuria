# Contrat du pont (`azuria-bridge`)

Ce que le QML voit du reste d'Azuria. Un autre pont (C++ à la main, par une interface C) devrait remplir exactement ce
contrat pour remplacer CXX-Qt sans toucher au cœur ni au QML (ADR-0001, §4).

## Module QML `Azuria`

| Type | Membre | Sorte | Contrat |
|---|---|---|---|
| `AppBridge` | `version` | propriété `string`, constante | version du produit, celle de `azuria_core::version()` |
| `AppBridge` | `ready(seenVersion)` | méthode | appelée par `Main.qml` une fois chargé, avec la version qu'il lit ; sert à l'autotest |

Entrée de l'interface : `qrc:/qt/qml/Azuria/qml/Main.qml`.

## Règles

- Le pont traduit, il ne décide rien : un appel QML devient une commande du cœur, un état du cœur devient des propriétés.
- Toute méthode invocable (`#[qinvokable]`) et tout rappel appelé par Qt passent par `guard::guard`, corps entier
  compris : une panique y est rattrapée. Le constructeur (`Default`) et les accesseurs de propriétés générés par CXX-Qt
  n'y passent pas : ils doivent rester sans panique possible. Une panique là arrêterait le processus (cxx), sans
  comportement indéfini.
- Le cœur n'expose jamais de type Qt (`QString`, `QVariant`…).
- Tout le C++ et tout l'`unsafe` du pont restent dans ce crate.

## Contournements de CXX-Qt 0.10

1. **QML dans le crate** : CXX-Qt refuse un fichier QML hors du crate. `build.rs` recopie `azuria/ui/qml/*.qml` dans
   `bridge/qml/` (ignoré par git), seulement s'ils ont changé.
2. **`/utf-8`** : le C++ produit par `qmlcachegen` est compilé sans ce drapeau sous MSVC. Il est passé à tout le C++ par
   `azuria/.cargo/config.toml`.
3. **Initialisation** : `run` appelle `cxx_qt::init_crate!` pour `cxx_qt_lib` et `azuria_bridge`, comme CXX-Qt le
   documente pour un crate lié en bibliothèque. Sans ces appels, l'autotest passe aussi aujourd'hui : c'est une
   précaution, pas un correctif prouvé.

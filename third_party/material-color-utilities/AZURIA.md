# material-color-utilities (copie vendorisée)

- Source : https://github.com/material-foundation/material-color-utilities, dossier `cpp/`, commit `fac5217ed82f`.
- Licence : Apache-2.0 (`LICENSE`).
- Usage dans Azuria : schémas de couleur Material You (`src/core/scheme.*`).

## Modifications apportées (Apache-2.0, §4b)

La bibliothèque dépend d'Abseil pour trois détails ; Azuria n'embarque pas Abseil :

- `cpp/quantize/celebi.cc` : `absl::flat_hash_set` → `std::unordered_set`.
- `cpp/quantize/wsmeans.cc` : `absl::flat_hash_map` → `std::unordered_map`.
- `cpp/utils/utils.cc` : `absl::StrCat(absl::Hex(argb))` → `std::snprintf("%x")`.

Pour MSVC :

- `cpp/score/score.h` : `0xff4285f4` converti explicitement en `int` (conversion restrictive refusée par MSVC).
- Options propres à cette bibliothèque (`third_party/CMakeLists.txt`) : mode permissif, `_USE_MATH_DEFINES` et
  quelques en-têtes standard inclus d'office, que Clang et GCC incluent par transitivité.

Les fichiers de tests (`*_test.cc`) et de construction Bazel (`BUILD`) ont été retirés.

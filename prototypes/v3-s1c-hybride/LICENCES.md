# Licences du paquet hybride (E8)

Produit par `licences.py` à partir de `Cargo.lock` et du dossier livré. Une licence inconnue fait échouer le script.

## Crates liées dans l'exécutable (liaison statique)

| Crate | Version | Licence déclarée | Retenue |
|---|---|---|---|
| cxx | 1.0.206 | MIT OR Apache-2.0 | MIT |
| cxx-qt | 0.10.0 | MIT OR Apache-2.0 | MIT |
| cxx-qt-lib | 0.10.0 | MIT OR Apache-2.0 | MIT |
| foldhash | 0.2.0 | Zlib | Zlib |
| itoa | 1.0.19 | MIT OR Apache-2.0 | MIT |
| link-cplusplus | 1.0.12 | MIT OR Apache-2.0 | MIT |
| memchr | 2.8.4 | Unlicense OR MIT | MIT |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | MIT |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | MIT |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 | MIT |
| thiserror | 1.0.69 | MIT OR Apache-2.0 | MIT |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT | MIT |
| unicode-normalization | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 | MIT et Unicode-3.0 |
| windows | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-collections | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-core | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-future | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-link | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-numerics | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-reference | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-result | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-strings | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-threading | 0.101.0 | MIT OR Apache-2.0 | MIT |
| windows-time | 0.101.0 | MIT OR Apache-2.0 | MIT |
| zmij | 1.0.23 | MIT | MIT |

Obligation : joindre les textes et mentions de copyright (MIT, Apache-2.0, Zlib, Unicode) dans les notices.

## Fichiers livrés

| Composant | Fichiers | Licence | Liaison | Obligations |
|---|---|---|---|---|
| Inter | 3 | OFL-1.1 | fichier de police | joindre la licence (fait : `Inter-LICENSE.txt`), ne pas vendre la police seule |
| Ressources d'Azuria (jetons, catalogue, icônes provisoires) | 26 | propre au projet | fichiers | aucune |
| Runtime Microsoft Visual C++ 14.44 | 3 | redistribuable Microsoft (REDIST) | DLL | fichiers inchangés, à côté de l'application |
| Runtime Microsoft Visual C++ 14.44 | 2 | redistribuable Microsoft (REDIST) | DLL | fichiers inchangés, à côté de l'application |
| ICU (copie par windeployqt) | 1 | Unicode-3.0 | DLL | notice |
| Azuria (ce spike) | 1 | propre au projet | exécutable | voir les crates ci-dessus |
| Versions de construction | 1 | propre au projet | fichier | aucune |
| Ce fichier | 1 | propre au projet | fichier | aucune |
| Qt 6.10.3 (modules et plugins Essentials) | 54 | LGPL-3.0 | DLL et plugins, **liaison dynamique** | licence et avis joints, source de Qt 6.10.3 proposée, DLL remplaçables par l'utilisateur, pas d'interdiction de rétro-ingénierie pour le débogage de Qt |

DLL et plugins Qt (42) : Qt6Core.dll, Qt6Gui.dll, Qt6Network.dll, Qt6OpenGL.dll, Qt6Qml.dll, Qt6QmlMeta.dll, Qt6QmlModels.dll, Qt6QmlWorkerScript.dll, Qt6Quick.dll, Qt6QuickShapes.dll, Qt6Svg.dll, modelsplugin.dll, qcertonlybackend.dll, qgif.dll, qicns.dll, qico.dll, qjpeg.dll, qmldbg_debugger.dll, qmldbg_inspector.dll, qmldbg_local.dll, qmldbg_messages.dll, qmldbg_native.dll, qmldbg_nativedebugger.dll, qmldbg_preview.dll, qmldbg_profiler.dll, qmldbg_quickprofiler.dll, qmldbg_server.dll, qmldbg_tcp.dll, qmlplugin.dll, qmlshapesplugin.dll, qnetworklistmanager.dll, qschannelbackend.dll, qsvg.dll, qsvgicon.dll, qtga.dll, qtiff.dll, qtquick2plugin.dll, qtuiotouchplugin.dll, qwbmp.dll, qwebp.dll, qwindows.dll, workerscriptplugin.dll.

Aucun module Qt réservé à la GPL ou à la licence commerciale (Qt Charts, Data Visualization, Virtual Keyboard…) n'est présent.
**Conclusion** : compatible avec une distribution d'Azuria sous la licence de son choix, propriétaire comprise, tant que Qt
reste en DLL séparées. Reste à faire avant toute release : le dossier de notices complet. La licence du dépôt est à décider.

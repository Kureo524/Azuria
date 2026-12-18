# Spike S2 : gestion des fenêtres (M0)

Banc jetable d'Azuria V3 (`SOURCES_AND_SPIKES.md`, S2). Il ne touche qu'aux fenêtres qu'il ouvre lui-même : un
processus client (le même exe, `--client`) qui crée une fenêtre de chaque catégorie, plus la Table des caractères
(`charmap.exe`, Win32 classique). Il découvre, classe, pave, vérifie, remet en place, puis ferme tout.

Tout passe par des API documentées : `EnumWindows`, `SetWinEventHook` **hors contexte** (aucune DLL chargée dans les
autres processus), `DwmGetWindowAttribute`, `BeginDeferWindowPos`/`DeferWindowPos`/`EndDeferWindowPos`,
`DwmSetWindowAttribute`, `Get`/`SetWindowPlacement`.

```sh
cargo build --release
./target/release/s2-windows.exe > resultats/run.json
```

## Résultats (18 décembre 2026, portable, écran principal 1920 × 1080 à 125 %) : `resultats/s2-run1.json`

| Point | Résultat |
|---|---|
| Classification (spec WINDOW_MANAGEMENT) | ✅ Normal A et B pavées ; dialogue possédé, fenêtre d'outil et Table des caractères (taille fixe) laissés flottants ; fenêtres IME invisibles ignorées |
| Événement d'apparition (`EVENT_OBJECT_SHOW`, hors contexte) | 30 à 43 ms après le lancement pour le client, 357 ms pour charmap (démarrage du processus compris) |
| Pavage : arbre binaire, cadre 6 DIP + écart 8 DIP | ✅ placement **exact au pixel** des fenêtres normales, bordures invisibles de DWM compensées (`DWMWA_EXTENDED_FRAME_BOUNDS`) |
| Coût du placement en lot | 3,6 à 4,2 ms pour 3 fenêtres, une transaction `DeferWindowPos` ; 3 événements de déplacement en retour |
| Taille minimale refusée | ⚠️ la fenêtre « 900 × 700 DIP minimum » prend 1109 × 867 px au lieu de 937 × 517 et **déborde de l'écran** (bord droit à 2074 > 1920). Le refus est détecté en relisant le rectangle réel : il faudra réagir (ratio ajusté, débordement visible ou passage en flottant), sans boucle de replacement |
| Préférence d'arrondi DWM sur une fenêtre d'un autre processus | « accepté » (S_OK) partout, **même sur des fenêtres invisibles** : le code retour ne prouve pas l'effet ; vérification visuelle à faire |
| Remise en état (`SetWindowPlacement`) | ✅ fenêtres normales revenues exactement ; la fenêtre à taille minimale revient à sa taille minimale, pas à sa taille d'origine (elle avait été créée sous son minimum) : comportement de Windows, pas un défaut du banc |

## Pas encore testé

- Fenêtres élevées (administrateur) : sans élévation, Windows (UIPI) refuse de les déplacer. À tester avec une
  fenêtre élevée réelle ; la règle sera de les laisser flottantes et de le signaler.
- Glisser-déposer entre cases, échange, redimensionnement du ratio, plusieurs écrans, branchement à chaud.
- Applications réelles de la matrice (Explorer, Rider, Firefox, Unity, Unreal, jeux fenêtrés) : à faire sur la
  session du propriétaire, avec son accord, car cela déplace ses fenêtres.
- Plein écran, maximisation explicite, réduction.

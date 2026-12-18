# Spike S3 : session réversible (M0)

Banc jetable d'Azuria V3 (`SOURCES_AND_SPIKES.md`, S3 ; `TECHNICAL_REQUIREMENTS.md`, cycle de vie). Azuria reste une
surcouche : l'Explorateur et DWM restent en place, **aucun réglage persistant n'est modifié** (pas de masquage
automatique de la barre, pas de registre, pas de remplacement du shell). Les barres des tâches sont seulement
masquées (`ShowWindow(SW_HIDE)`), puis rendues.

```sh
cargo build --release
./target/release/s3-session.exe > resultats/run.json   # masque les barres environ 4 s au total
./target/release/s3-session.exe --restore              # secours manuel, sans effet si elles sont visibles
```

Le banc joue « Azuria » dans un processus enfant (`--shell`), qui lance un **chien de garde** séparé (`--watchdog`)
avant de toucher à quoi que ce soit. Le chien de garde attend la fin du processus Azuria, quelle qu'elle soit, puis
rend les barres. Le banc rend aussi les barres à la fin, dans tous les cas.

## Résultats (18 décembre 2026, portable, deux écrans) : `resultats/s3-run1.json`

| Point | Résultat |
|---|---|
| Barres trouvées | 2 (`Shell_TrayWnd` + `Shell_SecondaryTrayWnd`), toutes deux masquées |
| L'Explorateur les réaffiche-t-il seul ? | non, pendant 3 s de maintien (sondage à 100 ms : à remplacer par un événement dans le vrai produit) |
| Sortie normale | ✅ barres rendues |
| **Azuria tué brutalement** (`TerminateProcess`) | ✅ **barres rendues par le chien de garde 11 ms après le kill** |
| Zone de travail | inchangée (0, 0, 1920, 1080) : sur cette machine la barre est déjà en masquage automatique. Avec une barre fixe, la zone de travail garderait la réserve de la barre : le pavage devra utiliser le rectangle de l'écran, pas `rcWork` |
| Touche Windows seule par `RegisterHotKey` | ❌ refusée, comme attendu |

## Ce qu'il reste à décider ou à tester

- **La touche Windows seule** (ouvrir le launcher, spec LAUNCHER) n'est possible qu'avec un crochet clavier bas
  niveau (`WH_KEYBOARD_LL`). Ce n'est pas une injection (le crochet reste dans le processus d'Azuria), mais c'est un
  crochet global : à **retirer devant un jeu** (règle déjà appliquée par la V2) et à valider par le propriétaire au
  titre des règles Vanguard. Alternative sans crochet : un raccourci à combinaison (Ctrl+Espace, Win+Espace…).
- Le bouton Démarrer et `Win+X` restent ceux de Windows tant que la barre est masquée : à vérifier.
- Redémarrage de l'Explorateur (`TaskbarCreated`) : la barre revient visible ; Azuria devra la re-masquer. Non testé
  ici pour ne pas tuer l'Explorateur de la session de travail.
- Verrouillage, UAC, veille, déconnexion, plusieurs sessions : non testés.
- Le chien de garde est un deuxième processus (≈ quelques Mio, 0 CPU, il dort dans `WaitForSingleObject`) : à
  mesurer dans le budget.

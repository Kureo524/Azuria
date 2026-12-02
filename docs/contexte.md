# Contexte et décisions

> Passage de relais : ce qui a été décidé, pourquoi, et par où reprendre. À lire après `CLAUDE.md`. On le met à
> jour quand une décision change.
> État au 2 décembre 2026.

## 1. D'où vient le projet

L'idée de départ du propriétaire : un OS avec le feeling et les performances d'Arch Linux + Caelestia, et la
simplicité de Windows (jouer à League of Legends, lancer un `.exe`, ne pas vivre dans un terminal).

## 2. Décisions en vigueur

1. **Pas une distribution Linux** (11 novembre 2026). League of Legends exige Riot Vanguard, qui n'existe que
   sous Windows : **Vanguard est la priorité n° 1**, la base est Windows 11, et Azuria est une surcouche, un
   « environnement de bureau pour Windows 11 ».
2. **Le feeling exact de Caelestia** (1er décembre 2026). Le propriétaire jugeait le premier Azuria « à moitié
   cuit » : peu de fonctions utiles au quotidien, et un PC qui rame (le changement de fond d'écran saccade). Le
   cap devient un équivalent de Caelestia pour Windows ; Azuria s'en écartera plus tard. Inventaire dans
   `docs/caelestia-veille.md`.
3. **Réécriture sans reprise de code** (1er décembre 2026). Caelestia est sous GPL-3.0. Le propriétaire a
   préféré refaire d'après les vidéos, la doc et l'usage, plutôt que de passer Azuria sous GPL. La règle de salle
   blanche est dans `CLAUDE.md`.
4. **DA « Material You »** (1er décembre 2026), qui remplace la DA « Encre » : couleurs tirées du fond, surfaces
   opaques par défaut, **verre flouté en option** (`docs/da.md`).
5. **Fond d'écran dessiné par Azuria** dans le `WorkerW` de l'Explorateur (1er décembre 2026). C'est accordé au
   titre des règles Vanguard : ce n'est ni de l'injection ni un pilote.
6. **Technologie : C++20 + Qt 6.10 (QML)** (1er décembre 2026 ; 6.10 et non 6.8, faute de correctifs open source). Elle remplace C# .NET 8 + WebView2, après un
   audit qui a trouvé la cause des ralentissements : 8 WebView2, des minuteurs permanents, des animations par
   `SetWindowPos`. Le choix entre Qt, Avalonia et une solution sans boîte à outils a été tranché par le
   propriétaire, au critère « le plus léger possible sans y passer des années ». Détails dans `docs/techno.md`.
7. **Dépôt public**, montré sur un CV : historique propre, règles de `docs/git.md`.

## 3. Ce qui n'est pas décidé

- **La licence** du dépôt, et le README. C'est à trancher avant la release `v0.2.0` (plan, phase 11). Qt est lié
  dynamiquement (LGPL), donc le choix reste libre.
- **Les bannières de notification de Windows** : peut-on les masquer proprement au profit de celles d'Azuria ?
  C'est à essayer en phase 7, puis à trancher avec le propriétaire.
- **Les règles anti-triche de `CLAUDE.md`** sont une déduction prudente de Claude, pas une liste publiée par Riot.
  Le propriétaire ne les a pas contestées. L'essai réel avec Vanguard est prévu en phase 11, et plus tôt si
  possible.

## 4. Où on en est

- **Le premier Azuria** (C# + WebView2, `src/Azuria.Shell`, PR #2 à #18) fonctionne : cadre, barre, popouts,
  tableau de bord, panneau droit, lanceur, pavage, zone de notification, terminal, réglages. Il reste la
  **référence fonctionnelle** : son dossier `Native/` sert de spécification au cœur C++. Il sera supprimé en
  phase 7 du plan.
- **La phase 0 est validée** (PR #20, 2 décembre 2026). Le banc d'essai `prototypes/qt-tiroirs` prouve le
  modèle de fenêtres, le tiroir en ressort M3 à 144 i/s, le fond posé pour tous les bureaux et le flou optionnel,
  pour 43 à 55 Mo sur deux écrans. Ses leçons sont reportées dans `docs/techno.md` et dans le plan.
- **La phase 1 est fusionnée** (PR #21 et #22, 2 décembre 2026) : socle C++/Qt, thème, config, CLI, galerie,
  services son, alimentation, bureaux virtuels et garde des jeux.
- **Phase 2** : le cadre, les tiroirs vides sur les quatre bords, la réservation des bords et l'effacement devant
  un jeu sont fusionnés (PR #23), le pavage aussi (PR #24).
- **Phase 3** fusionnée (PR #25, #26) : changement de fond, horloge et visualiseur du bureau en option, reprise après
  un redémarrage de l'Explorateur.
- **Phase 4 en cours** : la barre (`feature/barre-qt`), puis la zone de notification avec le masquage de la barre
  des tâches de Windows (sans notre zone de notification, ses icônes disparaîtraient), puis les popouts.
- **Les références visuelles** sont dans `References/caelestia-references.zip`, hors git : elles voyagent par
  l'instantané privé. Le propriétaire peut y ajouter ses propres vidéos de Caelestia, qui sont les meilleures
  références.

## 5. Conditions de travail

- **Deux machines.**
  - Le PC fixe Windows 11 (build 26300, RX 6600) a un **affichage virtuel Parsec**, qui empêche le flou des
    fenêtres d'autres applis : on n'y juge pas le flou.
  - Le portable (iGPU Radeon + RTX 3060, sans Parsec) sert à juger le flou et la fluidité sur iGPU.
- **Le jugement final** sur le rendu et la fluidité se fait devant l'écran physique, pas à travers Parsec.
- **Le propriétaire a encore Caelestia sur son PC Arch** : il peut filmer un comportement précis à la demande.
- Les commits du dépôt utilisent l'adresse « noreply » GitHub du propriétaire. Sur une nouvelle machine :
  `git config user.email` avec cette même adresse (visible dans `git log`).
- **Le push échoue en mode auto** (Git Credential Manager demande un terminal) : donner la commande au
  propriétaire.

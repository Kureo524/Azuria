# Spike S3 : session réversible et touche Windows (M0)

Banc jetable d'Azuria V3. Azuria reste une surcouche : l'Explorateur et DWM restent en place, **aucun réglage persistant
n'est modifié**. Les barres des tâches sont masquées (`SW_HIDE`), puis rendues dans leur état d'avant.

| Commande | Effet |
|---|---|
| `recovery.exe --auto 100` | banc de récupération ; masque les barres par moments, environ une minute |
| `recovery.exe --auto 40 --explorer` | idem, et **tue l'Explorateur** : réservé à une machine jetable (CI) |
| `recovery.exe --restore` | secours manuel ; une session active est d'abord fermée proprement |
| `winkey.exe --watch` | touche Windows, à essayer à la main : écrit ce qui se passe, n'ouvre rien |
| `winkey.exe --auto` | banc de la touche ; envoie de vraies touches |

Les deux bancs `--auto` prennent le clavier ou le bureau : session inoccupée seulement.

## 1. Récupération de la session

Trois protections, de la plus rapide à la plus lente :

1. Azuria rend les barres en sortant ;
2. un **gardien**, processus séparé, les rend si Azuria meurt et tient le raccourci de secours
   **Ctrl+Alt+Maj+Retour arrière** si elle se bloque. Azuria ne masque rien tant qu'il n'a pas confirmé être prêt,
   raccourci compris ;
3. l'état d'avant est sur le disque, avec son propriétaire : le lancement suivant répare.

Dans le doute, Azuria renonce à masquer : verrou occupé, réparation impossible, raccourci de secours déjà pris.

| Essai (19 décembre 2026) | Résultat |
|---|---|
| 50 sorties normales | état rendu, médiane 3 ms, max 5 ms |
| 50 arrêts brutaux | rendu par le gardien, médiane 5 ms, max 7 ms |
| Crash puis relancement immédiat, 20 fois | l'ancien gardien ne défait pas la nouvelle session |
| Gardien tué | un autre le remplace, barres toujours masquées |
| Azuria bloquée | le raccourci de secours, tapé au clavier, rend la main |
| Seconde Azuria, verrou occupé, raccourci pris | refus, rien n'est touché |
| Barre déjà masquée avant Azuria | elle le reste après |
| **Explorateur redémarré** (CI, Windows Server 2025) | nouvelles barres masquées, puis rendues |

**Limite assumée** : si Azuria et son gardien meurent ensemble, les barres restent masquées jusqu'au lancement suivant ou
`--restore`. Rien ne répare tout seul dans ce cas.

## 2. Touche Windows seule

`RegisterHotKey` refuse la touche Windows seule. Le seul moyen documenté est un crochet clavier bas niveau
(`WH_KEYBOARD_LL`). Microsoft précise qu'il **n'est pas injecté** dans les autres processus.

**Ce que fait le crochet** : il ne lit que le code de la touche et ne retient qu'un événement, le relâchement de Windows
**seule**. Il envoie alors une touche sans effet, puis ce relâchement, pour que le menu Démarrer ne s'ouvre pas.
Win+E, Win+R, Win+Maj+S passent sans être touchés.

**Sans crochet** : Ctrl+Alt+Espace, par `RegisterHotKey`, marche toujours.

**Exclusions** (`regles-touches.json`), par application et par jeu, avec trois modes :

| Mode | Crochet | Ctrl+Alt+Espace |
|---|---|---|
| `full` | oui | oui |
| `shortcut_only` | non | oui |
| `off` | non | non |

Le plus discret l'emporte. Une règle `while_running` vaut tant que le processus existe, même en arrière-plan. Si la liste
des processus est incomplète, aucun crochet. Une faute de frappe dans le fichier est une erreur, pas une règle ignorée.

| Essai | Résultat |
|---|---|
| Windows seule, 20 fois | launcher demandé 20 fois, menu Démarrer jamais ouvert |
| Win+R | reste celui de Windows |
| Touche laissée enfoncée, vérifiée après chaque appui | jamais |
| Jeu protégé simulé, lancé en arrière-plan | crochet retiré en environ 1 s, puis remis à sa fermeture |
| Durée dans le crochet | max 0,4 ms (Windows tolère 1 s) |

### Vanguard et autres anti-triche : ce qu'on sait

- **Fait** : aucun texte public de Riot trouvé le 19 décembre 2026 n'autorise ni n'interdit un crochet clavier. La page
  « What is Vanguard? » n'en parle pas.
- **Fait** : Azuria n'ouvre jamais le processus d'un jeu ou d'un anti-triche ; elle lit la liste publique des processus.
- **Hypothèse** : un crochet de ce type est courant et devrait être toléré. **Ce n'est pas une preuve.**
- **Choix prudent** : les règles retirent le crochet dès que le client Riot tourne, donc avant le jeu.
- **Limite** : Vanguard démarre avec Windows. Le crochet existera donc en même temps que lui, hors jeu. Une exclusion
  réactive réduit l'exposition, elle ne la supprime pas.
- **Avant toute release** : essai réel avec League of Legends. **Le propriétaire décide** si le crochet est actif par
  défaut ou sur option.

Aucun contournement, aucune modification d'une protection.

## Ouvert pour M1

- **Coût de la surveillance** : une évaluation des règles par seconde, environ 5 ms chacune, soit jusqu'à 0,5 % d'un
  cœur. C'est plus que le budget de repos proposé (0,1 %).
- Un gardien vivant mais bloqué n'est pas détecté.
- Verrouillage, UAC, veille, déconnexion, vraie fin de session (seul le message est simulé) : non testés.
- Le plein écran exclusif et les jeux réels n'ont pas été essayés.

Revue Codex : deux NO GO, puis **GO sous réserves**. Les deux défauts signalés ensuite (secours pendant une session
active, reprise du crochet) sont corrigés après cette revue.

Le banc du 18 décembre (`s3-session.exe`, deux écrans) reste dans `resultats/s3-run1.json`.

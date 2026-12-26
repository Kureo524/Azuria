# Backlog des réserves

Ce qui reste à prouver ou à corriger, avec le jalon où c'est dû. Une réserve n'arrête pas les travaux qui n'en dépendent
pas. Elle se ferme avec une preuve archivée, citée ici.

| N° | Réserve | Dû en | Fermée quand |
|---|---|---|---|
| R1 | Pointes de CPU au repos côté Rust (1,1 et 3,6 s sur 120 s, deux exécutions sur dix), sans cause connue | M1 | la cause est nommée, preuve à l'appui, et le budget de repos est tenu |
| R2 | Azuria et son gardien tués ensemble : le bureau Windows n'est rendu qu'au lancement suivant | M1 | un moyen indépendant des deux rend la barre sans lancer Azuria, y compris à l'ouverture de session. **Lot 1.5** : second gardien détaché, secours manuel, et un nouvel Explorateur revient avec les barres d'avant (`azuria/session_check.py`). Reste, avec R7 : fermer et rouvrir vraiment la session Windows |
| R3 | Fluidité réellement affichée : cadence, régularité, écrans de fréquences différentes | M1 | PresentMon lancé ponctuellement en administrateur, scénarios et seuils écrits avant la mesure |
| R4 | Animation du satellite : origine figée pendant la fermeture, changement de ligne à mi-course, mouvement réduit en cours d'animation, découpe dans les coins arrondis, durées des jetons sans effet | M1, panneaux | corrigé dans les composants de production, un contrôle par point, relu |
| R5 | Scène DS-01 jugée par le propriétaire, avec une retouche demandée par lui | M1 | **fermée le 22 décembre 2026** : scène validée en l'état, sans retouche demandée (PR #41 ; `ownerDecisions` de `azuria/ui/tokens.json`) |
| R6 | Touche Windows seule : option, désactivée par défaut | M1 | League of Legends et Valorant joués avec Vanguard actif ; le défaut reste une décision du propriétaire |
| R7 | Essais de session : verrouillage, UAC, veille, deux écrans | M1 | journaux archivés |
| R8 | Nouveau PC à 16 Go, Windows 11 | fin de M1 | mesures refaites dessus |
| R9 | Surveillance des règles de touches : jusqu'à 0,5 % d'un cœur, cinq fois le budget | M1 | **fermée au lot 1.6** : 0,05 % d'un cœur en moyenne sur 30 s au calme (`azuria/keys_check.py`, `idle`), 0,006 % sans crochet ni règle de jeu ; la mesure du passage M1 vers M2 (5 × 120 s) reste à faire sur la session complète ; les noms des programmes ne sont lus que si leur liste change |
| R10 | Glisser depuis l'Explorateur **à la main** : critère de validation de l'Overview | M4, rejoué en M2 | `explorateur-main-reelle.json` archivé, quatre contrôles verts |
| R11 | Fenêtres : bouton « Fermer » atteignable, mesure après la dernière convergence, fenêtre immobile bien classée | M2 | trois tests |
| R12 | Licence du dépôt et notices des composants livrés | avant toute release | décision du propriétaire |
| R13 | Configuration illisible signalée sur la sortie d'erreur seulement : rien à l'écran au lancement normal | M1, lot 1.7 | l'interface montre l'avertissement, relu en design ; `Store` sait recharger un fichier modifié à la main |

## Confidentialité

Audit du 19 décembre 2026, sur toutes les branches publiées : fichiers, historique, messages, textes des PR, métadonnées des
images. Aucun secret trouvé, et les fichiers actuels ne contiennent plus de donnée personnelle. L'historique n'a pas été
réécrit ; il contient encore :

- un nom de session Windows, dans un commit de la PR #31 et un de la PR #34. Les fusionner telles quelles les ferait entrer
  dans `dev` : des branches neuves, au même contenu final, les remplacent ;
- une adresse mail réelle et un nom complet, comme auteur de commits antérieurs à la V3.

Suite, le 22 décembre 2026 :

- la #31 et la #34 ont été fermées et leurs branches supprimées ; les PR #37 et #38, propres, les remplacent ;
- **décision du propriétaire** : son nom complet et son adresse mail comme auteur de commits, de pushs et de PR ne posent
  pas de problème. `tools/privacy/check.py` ne contrôle plus l'identité des auteurs ; il refuse toujours les secrets, les
  chemins de dossier personnel et les termes personnels dans les fichiers et les messages.

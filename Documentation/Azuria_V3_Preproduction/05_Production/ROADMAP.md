# Roadmap — livraisons progressives

Ordre proposé. La preuve du noyau et de sa stabilité prime sur la multiplication des modules. Ne pas imposer de date de sortie non validée. Le changement de PC approche (Noël), viser d'abord une base testable et portable, sans promettre une version complète en une semaine.

| Jalon | But | Livraison |
|---|---|---|
| M0 audit et choix | Lire docs, préserver historique, repérer échecs des versions, spikes S0–S4, baseline et stack | Rapport d'audit, ADR, arbre de repo, risques, feuille de tickets, démo isolée |
| M1 session réversible | Boot user, cadre par écran, composants core, exit/recovery | Build local portable, taskbar/focus recover, 1/2 moniteurs |
| M2 tiling | Split tree, événements, drag/drop, float rules, focus, fullscreen | Tiling réel fiable, tests géométrie, apps de dev, vidéo |
| M3 navigation | Catalogue, launcher, favoris, commandes et satellite | Comparaison menu Démarrer, jeu Steam, search responsive, composants UI polish |
| M4 overview et interaction | Overview, drag fichier test, cacher/réintroduire fenêtres | Démo réelle, captures, exceptions documentées |
| M5 modules du quotidien | QuickControls, Wallpaper, Display, terminal (réutilisation d'abord) | Modules indépendants testés, palette DS et veille peaufinées, rollback |
| M6 usage long / gaming | Règles fullscreen, performance, notifications/clipboard essentiels, options de session et par écran | Daily driver personnel, runs jeu et 4–8 h soak |
| M7 distribution | Installer/uninstaller propres, migration config, doc install, release | Version stable versionnée et testée sur environnement cible et VM |
| M8 évolution | Workspaces/onglets, overlays jeu, apps intégrées, nouveaux presets, optimisations Windows | Lots distincts selon utilité et qualité |

Les jalons ne sont pas un verrou entre modules indépendants : des spikes anticipés sont utiles (Display, Terminal ou drag file). Les implémentations de production ne s'étendent pas tant que le socle est instable.

## Début de travail (M0)
1. Lire README et toutes les specs, montrer que les intentions sont comprises.
2. Examiner status git, historique exact, branches/tags, dépendances, CI, dossiers et builds existants. Identifier les deux itérations, capturer leurs défauts. Ne pas écraser leurs fichiers.
3. Proposer stratégie d'archivage non destructive (tag ou branche existant), V3 sur branche de feature depuis base appropriée. Documenter les sources récupérables et les licences.
4. Mettre en place cadre des expériences et baseline matériel/OS. Tests S1/S2/S3/S4 mesurables. Comparer les stacks pertinentes, tester le rendu le plus risqué avant d'écrire beaucoup de code.
5. Avec Codex, décider du renderer/architecture et prioriser tickets. Délivrer rapport M0 avec preuves, pas une simple opinion.
6. Sur accord de l'utilisateur du choix fondamental, implémenter M1 comme une tranche verticale réversible. Puis M2. Le reste est séquencé en petites features.

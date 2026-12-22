# Git et gestion des releases

Dépôt : https://github.com/Kureo524/Azuria. Workflow validé par Kureo524, familier du développement jeu vidéo.

- `main` stable versionné et montrable, pas de dev direct.
- `dev` branche d'intégration.
- `feature/<nom>` / `fix/<nom>` depuis la base d'intégration pertinente.
- Préserver V1/V2 (tags/branches de sauvegarde après inventaire). Pas de réécriture/destruction de l'historique, pas de force push, pas de suppression de branches existantes sans accord.
- Pour V3, repartir sur un socle sain dans une branche dédiée et prévoir intégration via PR vers dev. Conserver ce qui est justifié, pas recopier le code historique à l'aveugle. Si dev doit être restructurée, faire approuver la stratégie après audit.
- Commits courts, découpés par sous-tâche cohérente et testable. Message simple `Add monitor-aware frame`, `Fix launcher focus`. Ne pas mettre de mention Claude/Codex dans commits, push, PR. Pas de co-auteurs agents ni marqueur d'auteur dans le message.
- PR courtes : objectif, changement, tests et référence du ticket. Les rapports complets sont des fichiers dédiés. Revue Codex et critères de qualité, correction avant intégration.
- Dev → main quand version stable, tests et changelog. Tags SemVer, par exemple prérelease v3.0.0-alpha.1 puis release stable v3.0.0 quand pertinente. Ne pas écraser les tags.
- Git ignore builds, caches, données personnelles et credentials. Git LFS seulement pour asset volumineux utile, avec règles documentées. Les références internes peuvent être sous Documentation/ ou References/ ; ne pas publier les captures qui contiennent des données personnelles/tokens.
- CI Windows : toolchain verrouillée, fmt/clippy/tests si Rust, tests logique et validation config, builds reproductibles. Ne pas présenter tests CI comme preuve de comportement GPU/OS interactif. Les tests matériels restent indispensables.

M0 est l'occasion de vérifier branches, settings CI et droits du dépôt. L'utilisateur garde le contrôle des changements de branches protégées, des releases publiques et des actions destructives. Ce dossier ne modifie aucunement le dépôt historique.

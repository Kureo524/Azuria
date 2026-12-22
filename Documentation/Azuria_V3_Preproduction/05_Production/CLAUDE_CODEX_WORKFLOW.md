# Organisation Claude Code × Codex

> **Mise à jour du 22 décembre 2026** : le propriétaire a abandonné Codex. La revue indépendante est faite par trois
> relectures séparées de l'implémentation : technique (code, tests, Windows, performance), recette (le critère du lot
> joué sur la machine, mesures, captures) et design (charte DS-01, micro-design, motion, ergonomie), ce dernier étant le
> critère le plus important. Partout où ce document dit « Codex », lire « ces trois relectures ». Le reste de la méthode
> (preuves, sévérités, GO / NO GO, aucune complaisance) est inchangé.

## Responsabilités
Kureo524 décide du produit et de la DA. Claude Code est lead d'implémentation, organise le code, effectue recherche, prototypes, tests, mesures et documentation. Codex intervient en revue indépendante (architecture, compatibilité Windows, revues de code, critique artistique, évaluation perf et qualité). Les avis sont argumentés avec des preuves. La connaissance d'une autre IA ne remplace jamais un test réel. Ne pas approuver une feature par complaisance.

## Démarrage
Claude vérifie que Codex CLI est bien accessible/authentifié et qu'il peut lancer une revue dans l'environnement local avec les permissions nécessaires. Ne pas demander de fournir des clés API dans les prompts, ne pas divulguer d'identifiants. Si l'accès est absent, signaler le blocker de revue et poursuivre l'inventaire/tests indépendants. Pas de modifications simultanées du même working tree par deux agents. Codex analyse le diff en lecture seule ou worktree isolé selon besoin. Vérifier la commande CLI réelle et ses possibilités avant automatisation.

## Boucle de travail
1. Définir ticket, résultat observable, références et tests d'acceptation. Distinguer validé/proposé/à vérifier.
2. Claude recherche docs officielles et projets autorisés, implémente une tranche, crée tests, mesures, captures/vidéos.
3. Claude fait sa propre revue : lisibilité, réversibilité, cas limites, micro-design, performances.
4. Codex reçoit spécification, commit/diff exact, captures avant-après, résultats, reproduction. Revue indépendante, critique même face au choix initial de Claude. Codex identifie sévérité et evidence, recommande GO ou NO GO et corrections.
5. Claude corrige, montre diff et nouvelles preuves. Le GO technique ne remplace pas l'avis de Kureo524 sur les changements de vision. Intégrer dans dev selon le workflow Git.
6. Documenter la décision, notamment les limitations qui restent acceptées par Kureo524.

## Forme du bilan de feature
- Feature / branche / commit(s) / build exact et environnement.
- Intention, changements, fichiers, choix et alternatives.
- Preuves fonctionnelles (tests passés/échoués, reproduction).
- Captures ou vidéos : états repos/hover/pressed/focus, dark/light wallpapers, multi-DPI, pas uniquement screenshot d'une scène.
- Mesures avant/après, méthodologie et limites ; aucune donnée fabriquée.
- Risques, bugs, régressions, décisions restant ouvertes, retour arrière.
- Revue Codex : GO/NO GO, notes de sévérité, tests complémentaires et résultat des fixes.
- Éléments à vérifier par Kureo524 uniquement quand ils demandent son matériel/son goût/son consentement.

## ADR
Créer ADR numéroté pour choix stack, session, moteur tiling, renderer, intégration terminal, capture Overview et privilèges. Contexte, exigences, options, évaluation comparable, sources, tests, décision, conséquences, migration/retour. Éviter les ADR pour chaque détail mineur. Garder la documentation à jour et l'architecture modulaire accessible aux contributeurs.

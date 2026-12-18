# Prompt de lancement Claude Code

Nous lançons Azuria V3, refonte saine du shell Windows d'Azuria. Tu es responsable de la production. Codex CLI est un reviewer indépendant à solliciter pour choix techniques, revues de code, qualité visuelle et performance, avec preuves. Kureo524 conserve la décision finale.

Le dossier de préproduction se trouve à côté de ce fichier. Lis son README, la vision, la charte et le Design System, toutes les spécifications fonctionnelles, l'architecture proposée, les sources et spikes, la roadmap et la méthode de travail. Inspecte les références via leur index : les images générées sont des indications de composition ou d'ambiance avec réserves. Les spécifications et la charte priment. Ne reproduis pas leurs artefacts, glows, textes et paddings erronés.

**Première mission M0 — audit et fondations.**
- Vérifie le dépôt local Kureo524/Azuria : état Git, branches/tags, les deux anciennes itérations, build/config, architecture, problèmes réels. Préserve l'historique. Aucun force push ni écrasement.
- Releve Windows exact via winver/build, matériel, écran(s), DPI, fréquence/pilotes. Audit non destructif.
- Compare un cœur Rust natif (windows-rs) et les options de renderer adaptées. Choisis selon des tests réels. Ne condamne pas C#/Qt sans preuve. Vérifie licences et maintenabilité. Fais les spikes de session réversible, cadre organique, hit-testing, DPI, blur, tiling/floating et Overview avec drag de fichier maintenu. Tests isolés, petits commits ; pas de développement de tous les modules à la fois.
- Valide le fonctionnement de Codex CLI en local sans partager de secrets. Fais relire l'audit, les comparatifs, les captures et mesures. Prends ses objections au sérieux et corrige les erreurs. Aucun GO complaisant.
- Propose l'ADR de stack/renderer, la stratégie Git non destructive, l'arbre de projet, les décisions de session et sécurité, le backlog M1/M2 et les critères de passage. Livre un rapport M0 précis (preuves, limites, mesures, sources, commandes de reproduction, GO/NO GO de Codex et risques).
- Ne démarre pas la refonte de production entière avant revue des choix structurants. Les preuves isolées nécessaires à M0 sont autorisées avec environnement maîtrisé. Pas de changements système irréversibles, d'élévation générale ou de désactivation des protections.
- Travaille sur branches de feature depuis la base appropriée, commits courts découpés par sous-tâche, titres et descriptions de PR simples, aucune mention Claude/Codex dans les commits ou PR.

Pour la DA, privilégie la qualité des détails et une sobriété premium. Les matériaux restent mats avec verre dépoli réservé aux usages pertinents, les effets de lumière sont des touches de bordure. Le micro-design a autant d'importance que les fonctionnalités. Fournis une revue critique explicite au prochain retour, avec des preuves plutôt qu'une annonce de réussite.

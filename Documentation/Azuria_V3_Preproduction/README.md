# Azuria V3 — Dossier de préproduction
**Version 1.0 · 18 décembre 2026 · Préproduction validée par Kureo524**

Azuria est un environnement de bureau Windows centré sur l'ergonomie, le tiling dynamique, les panneaux contextuels et la qualité des interactions. Le présent dossier transmet les décisions issues des échanges de conception. Il ne contient pas de code du shell ni de modifications du dépôt existant.

## Commencer ici

1. Lire [PROJECT_VISION](01_Vision/PROJECT_VISION.md) et [PRODUCT_SCOPE](01_Vision/PRODUCT_SCOPE.md).
2. Lire [ART_DIRECTION](02_ArtDirection/ART_DIRECTION.md), [DESIGN_SYSTEM](02_ArtDirection/DESIGN_SYSTEM.md) et les [tokens provisoires](02_ArtDirection/DESIGN_TOKENS.json).
3. Lire les spécifications de chaque module dans [03_FunctionalSpecs](03_FunctionalSpecs/).
4. Étudier [ARCHITECTURE_GUIDELINES](04_Technical/ARCHITECTURE_GUIDELINES.md), [TECHNICAL_REQUIREMENTS](04_Technical/TECHNICAL_REQUIREMENTS.md), [PERFORMANCE_BUDGET](04_Technical/PERFORMANCE_BUDGET.md) et [SOURCES_AND_SPIKES](04_Technical/SOURCES_AND_SPIKES.md).
5. Suivre la [ROADMAP](05_Production/ROADMAP.md), le [workflow Claude/Codex](05_Production/CLAUDE_CODEX_WORKFLOW.md), les [conventions Git](05_Production/GIT_CONVENTIONS.md) et les [critères qualité](05_Production/QUALITY_GATES.md).
6. Examiner l'[index des références](06_References/REFERENCE_INDEX.md). Il indique ce qui est validé, provisoire ou à écarter dans chaque image.
7. Utiliser [START_CLAUDE.md](START_CLAUDE.md) comme prompt de lancement depuis le dépôt.

## Lecture des statuts

- **VALIDÉ** — intention ou comportement explicitement approuvé par le propriétaire.
- **PROPOSÉ** — point de départ concret, ajustable après mesure, veille ou test utilisateur.
- **À VÉRIFIER** — faisabilité ou décision technique ouverte. Un prototype isolé et un ADR permettront de décider.
- **DIFFÉRÉ** — vision conservée, hors du premier noyau fonctionnel.

Pour les choix artistiques, la charte et les spécifications priment sur les images. Pour les choix techniques, les tests réels et les contraintes de Windows priment sur les hypothèses. Les modifications d'intention produit sont soumises à Kureo524.

## Intégration dans le dépôt

Dépôt historique : https://github.com/Kureo524/Azuria. Le dépôt n'a pas pu être inspecté depuis cette session, et aucun historique n'a été modifié. Les itérations C# puis C++/Qt signalées par Kureo524 sont des sources d'apprentissage à auditer localement.

Extraire le dossier dans le dépôt, par exemple sous `Documentation/Azuria_V3_Preproduction/`. Le dossier `06_References/` peut y rester ou être déplacé dans le dossier `References/` du projet en conservant son index et les liens adaptés. Ne pas écraser les documents existants sans inventaire. Les PNG fournis sont des références internes de conception, à distinguer des futurs assets livrables.

# Exécution CI de la version figée (E6, E7, E10)

Commit `7d2c9bf`, workflow « V3 S1-c », exécution 50511874520, 19 décembre 2026 : succès.

| Tâche | Machine | Preuve |
|---|---|---|
| Cœur sans Qt (E6) | windows-2025 | 7 tests, graphe sans Qt ni Windows, clippy |
| Paquet (E10) | windows-2022 | clone propre, Debug puis Release ; MSVC 14.44.35207, SDK 10.0.26100.0, Qt 6.10.3, Rust 1.100.1 |
| Exécution (E7) | windows-2025, sans clone ni outils dans le chemin | `ci-selftest.json` (55 contrôles), `ci-smoke.json` (21), `--async-check` |

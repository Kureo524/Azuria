| # | Mesure (10 exécutions chacun) | C++ : médiane (min – max) | Hybride : médiane (min – max) | Écart apparié : médiane (min ; max) | Budget | |
|---|---|---|---|---|---|---|
| M1 | Mémoire privée, repos fermé (Mio) | 58.8 (58.4 – 60.1) | 59.3 (58.8 – 59.9) | +0.34 (-0.66 ; +1.08) | ≤ réf. + 10 | ✅ |
| M1 | Mémoire privée, fin (Mio) | 56.7 (56.2 – 58.0) | 57.2 (56.7 – 57.8) | +0.33 (-0.66 ; +1.06) | ≤ réf. + 10 | ✅ |
| M3 | CPU repos fermé, 120 s (ms) | 15.6 (0.0 – 421.9) | 15.6 (0.0 – 3609.4) | +15.62 (-312.50 ; +3437.50) | ≤ 600 et ≤ réf. + 300 | ✅ |
| M4 | Intervalle d'animation p95 (ms) | 7.1 (7.1 – 7.2) | 7.1 (7.1 – 7.2) | -0.01 (-0.02 ; +0.01) | ≤ réf. + 10 % | ✅ |
| M4 | Intervalle d'animation p99 (ms) | 7.4 (7.4 – 7.4) | 7.4 (7.3 – 7.4) | -0.03 (-0.04 ; +0.01) | ≤ réf. + 10 % | ✅ |
| M5 | Latence interne p95 (ms) | 8.7 (8.6 – 8.8) | 7.7 (7.6 – 7.9) | -0.97 (-1.03 ; -0.79) | ≤ réf. + 3 | ✅ |
| M8 | Images, repos ouvert 60 s | 113.0 (112.0 – 113.0) | 113.0 (112.0 – 113.0) | +0.00 (-1.00 ; +1.00) | ≤ réf. + 5 % | ✅ |
| info | CPU des 30 cycles (ms) | 9382.8 (1515.6 – 25890.6) | 3062.5 (1218.8 – 29093.8) | -156.25 (-6968.75 ; +5343.75) | publié, sans budget | — |
| info | CPU repos ouvert, 60 s (ms) | 156.2 (62.5 – 234.4) | 179.7 (15.6 – 1296.9) | +54.69 (-140.62 ; +1218.75) | publié, sans budget | — |
| M2 | Images au repos fermé, 120 s | 0 au pire | 0 au pire | | 0 à chaque exécution | ✅ |
| M5 | Actions sans image en 1 s | 0 au pire | 0 au pire | | 0 | ✅ |
| M6 | Taille livrée (Mio) | 43.4 | 44.7 | +1.2 | ≤ réf. + 10 | ✅ |
| M7 | Recompilation, cœur (s, médiane de 5) | 6.17 | 14.33 | +8.16 | ≤ 30 | ✅ |
| M7 | Recompilation, QML (s, médiane de 5) | 6.21 | 14.15 | +7.94 | ≤ 15 | ✅ |
| M8 | Démarrage à chaud (ms, médiane de 10) | 612.5 | 614 | +1.5 | ≤ réf. + 100 | ✅ |

**Tous les budgets sont tenus.**

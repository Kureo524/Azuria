#pragma once

#include <QList>
#include <QRect>
#include <QSize>

// Logique pure du pavage (docs/plan-refonte.md, phase 2), sans Windows : testée par tst_tiling.
// Idée du « dwindle » de Hyprland, réécrite pour le premier Azuria (src/Azuria.Shell/Native/Tiler.cs) et portée ici.
namespace azuria::tiling {

// Chaque fenêtre prend la moitié de la place restante, coupée dans le sens le plus long (spirale) ; la dernière
// prend tout ce qui reste. Une appli qui a une taille minimale (`floors`, QSize() si aucune) obtient au moins
// celle-ci, prise sur la part des suivantes tant que leurs propres minimums le permettent.
QList<QRect> dwindle(const QRect &area, const QList<QSize> &floors, int gap);

// Part de la première fenêtre d'une longueur coupée en deux : la moitié, agrandie jusqu'à son minimum `first`,
// réduite si les suivantes ont besoin de `rest`. Jamais moins d'un quart ni plus de trois quarts.
int share(int length, int gap, int first, int rest);

// L'appli refuse d'être plus petite que `min` : elle garde cette taille, décalée pour rester dans `area` (quitte à
// chevaucher sa voisine), plutôt que de sortir de l'écran.
QRect fit(const QRect &tile, const QSize &min, const QRect &area);

// Fenêtres qui ne tiennent pas dans leur case (choix du propriétaire, 2 décembre 2026, d'après Battle.net qui
// refuse moins de 1250 × 800) : elles deviennent flottantes, hors du pavage, et les autres se partagent toute la
// zone. Une à la fois, dans l'ordre : la retirer agrandit les cases des autres, qui peuvent alors tenir. Seule sur
// son écran, une fenêtre n'est jamais flottante. Renvoie un drapeau par fenêtre.
QList<bool> floating(const QRect &area, const QList<QSize> &floors, int gap);

// Place d'une fenêtre flottante : à sa taille minimale (ramenée à la zone), centrée.
QRect centered(const QRect &area, const QSize &min);

} // namespace azuria::tiling

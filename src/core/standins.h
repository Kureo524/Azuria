#pragma once

#include <QHash>
#include <QRect>
#include <optional>

// Doublures du pavage (idée des animations de Hyprland, réécrite pour le premier Azuria et portée ici).
// Redimensionner une fenêtre à chaque image force l'appli à se redessiner à chaque fois : la plupart n'y arrivent
// pas à la fréquence de l'écran, et l'animation saccade. Pendant l'animation, c'est donc une miniature DWM de la
// fenêtre qui glisse et s'étire, composée par DWM sur une fenêtre transparente d'Azuria (la « scène » de l'écran) ;
// la vraie fenêtre ne prend sa taille qu'une fois.
//
// Garde-fous (CLAUDE.md) : la miniature est l'API documentée de DWM (celle de l'aperçu de la barre des tâches) ;
// rien n'est lu ni injecté dans l'appli. Jamais pour un jeu : le pavage n'en touche pas.
namespace azuria {

class StandIns
{
public:
    StandIns() = default;
    ~StandIns();
    StandIns(const StandIns &) = delete;
    StandIns &operator=(const StandIns &) = delete;

    // Pose une doublure de `window` (HWND) à `at` (partie visible, pixels physiques), sur l'écran `monitor`.
    // Faux si DWM refuse : la fenêtre s'anime alors elle-même.
    bool hold(quintptr window, const QRect &monitor, const QRect &at);
    // Déplace la doublure.
    void show(quintptr window, const QRect &r);
    // Retire la doublure : la vraie fenêtre se montre de nouveau seule.
    void release(quintptr window);
    void releaseAll();

    bool holds(quintptr window) const { return m_held.contains(window); }
    // Ce que la doublure montre (pour enchaîner une animation sur la précédente).
    std::optional<QRect> shown(quintptr window) const;

private:
    struct Stage { void *hwnd = nullptr; QPoint origin; int users = 0; };
    struct Held { quintptr stage = 0; void *thumb = nullptr; QRect shown; };
    Stage &stageFor(const QRect &monitor);

    QHash<quintptr, Stage> m_stages;   // une scène par écran, par position de l'écran
    QHash<quintptr, Held> m_held;
};

} // namespace azuria

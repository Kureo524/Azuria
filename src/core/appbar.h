#pragma once

#include <QRect>
#include <functional>

// Barre d'application de Windows (SHAppBarMessage, API documentée du shell) : réserve une bande le long d'un bord
// d'écran, que les fenêtres agrandies n'occupent plus, comme la barre des tâches. Sert au cadre d'Azuria
// (docs/plan-refonte.md, phase 2). Chaque barre a sa propre fenêtre, invisible : Windows identifie une barre par sa
// fenêtre et la prévient par message (barre des tâches déplacée, etc.).
namespace azuria {

enum class Edge { Left, Top, Right, Bottom };

namespace appbar {

// Bande d'épaisseur `thickness` (pixels physiques) collée au bord `edge` du rectangle `monitor`.
QRect band(const QRect &monitor, Edge edge, int thickness);

} // namespace appbar

class AppBar
{
public:
    // `onMoved` : Windows a déplacé les barres (une autre barre, la barre des tâches) ; il faut réserver à nouveau.
    explicit AppBar(std::function<void()> onMoved = {});
    ~AppBar();
    AppBar(const AppBar &) = delete;
    AppBar &operator=(const AppBar &) = delete;

    // Réserve la bande (pixels physiques, coordonnées du bureau virtuel). Une épaisseur nulle lève la réservation.
    void reserve(const QRect &monitor, Edge edge, int thickness);
    // Lève la réservation (devant un jeu, à la sortie).
    void release();
    bool isReserved() const { return m_registered; }

private:
    void *m_hwnd = nullptr;
    bool m_registered = false;
    QRect m_band;                  // dernière bande demandée à Windows
    std::function<void()> m_onMoved;
};

} // namespace azuria

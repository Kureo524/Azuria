#pragma once

#include <QColor>
#include <QRect>
#include <memory>

// Le cadre d'un écran, dessiné par le compositeur de Windows (Windows.UI.Composition) sur une fenêtre à nous,
// plein écran, sans tampon d'image (WS_EX_NOREDIRECTIONBITMAP) et transparente aux clics. Une forme dessinée par
// le compositeur ne coûte presque rien en mémoire, alors qu'une fenêtre Qt plein écran porte deux tampons de la
// taille de l'écran (16 Mo en 1920×1080, 32 Mo en 2560×1600 : mesuré le 1er déc. 2026, prototypes/qt-tiroirs).
class FrameSurface
{
public:
    // `monitor` : rectangle physique de l'écran ; `scale` : pixels physiques par pixel logique. `frame`, `frameLeft` et
    // `frameRadius` sont en pixels logiques.
    // `frameLeft` : épaisseur du bord gauche (la barre permanente) ; négative = `frame`.
    FrameSurface(const QRect &monitor, double scale, const QColor &color, double frame, double frameRadius,
                 double frameLeft = -1);
    ~FrameSurface();

    bool isValid() const;
    // Couleur du cadre (rôle `surface` du schéma) : suit la transition animée du thème.
    void setColor(const QColor &color);
    // Masqué devant un jeu (docs/plan-refonte.md §0.2).
    void setVisible(bool visible);

private:
    struct Impl;
    std::unique_ptr<Impl> d;
};

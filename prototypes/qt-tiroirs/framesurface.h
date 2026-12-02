#pragma once

#include <QColor>
#include <memory>

#include "frameshape.h"

class QQuickWindow;
class QScreen;

// Le cadre d'un écran, dessiné par le compositeur de Windows (Windows.UI.Composition) sur une fenêtre à nous,
// plein écran, sans tampon d'image (WS_EX_NOREDIRECTIONBITMAP) et transparente aux clics. Une forme dessinée par
// le compositeur ne coûte presque rien en mémoire, alors qu'une fenêtre Qt plein écran porte deux tampons de la
// taille de l'écran (16 Mo en 1920×1080, 32 Mo en 2560×1600 : mesuré le 1er déc. 2026).
//
// En mode transparent, le cadre est teinté à 85 % sur le flou de Windows (HostBackdropBrush), et le flou couvre
// aussi le tiroir (dont la teinte est dessinée par sa fenêtre Qt, au-dessus).
class FrameSurface
{
public:
    FrameSurface(QScreen *screen, const QColor &color, bool blur, double frame, double frameRadius);
    ~FrameSurface();

    bool isValid() const;
    // Place la surface juste sous `above` (les fenêtres de tiroir), sinon tout en haut des fenêtres « topmost ».
    void placeBelow(QQuickWindow *above);
    // Forme du flou : cadre + tiroir (pixels logiques de l'écran). Sans effet hors mode transparent.
    void setBlurDrawer(double drawerX, double drawerWidth, double drawerShown, double drawerRadius);

private:
    struct Impl;
    std::unique_ptr<Impl> d;
};

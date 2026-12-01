#pragma once

#include <memory>

#include "frameshape.h"

class QQuickWindow;

// Flou optionnel (mode « transparence » de docs/da.md §9) : une fenêtre à nous, placée juste sous la fenêtre
// de cadre Qt, qui porte le pinceau HostBackdrop de Windows.UI.Composition (le flou de ce qu'il y a derrière),
// découpé exactement à la forme du cadre et du tiroir. Clics transparents. Aucune injection : tout se passe
// sur nos propres fenêtres, avec des API documentées.
class BlurSurface
{
public:
    explicit BlurSurface(QQuickWindow *frameWindow);
    ~BlurSurface();

    // Forme en pixels logiques (ceux du QML) ; convertie en pixels physiques ici.
    void setShape(const FrameShape &shape);
    // Forme à appliquer à la prochaine image présentée par la fenêtre de cadre (applyPendingShape).
    void setPendingShape(const FrameShape &shape);
    void applyPendingShape();
    void setVisible(bool visible);
    bool isValid() const;

private:
    struct Impl;
    std::unique_ptr<Impl> d;
};

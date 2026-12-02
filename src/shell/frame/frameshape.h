#pragma once

#include <QString>

// Forme du cadre d'un écran avec un tiroir sorti du bord haut : rectangle de l'écran moins un trou arrondi, le
// trou ayant une encoche là où le tiroir descend (congés concaves vers le cadre, coins arrondis en bas).
// Remplie en pair-impair, elle donne le cadre et le tiroir d'un seul tenant.
//
// Une seule définition sert au dessin Qt (chemin SVG) et au découpage du flou (géométrie Direct2D) : les deux
// ne peuvent pas diverger.
struct FrameShape
{
    double width = 0, height = 0;   // écran
    double frame = 10;              // épaisseur du cadre
    double frameRadius = 25;        // rayon intérieur du cadre (et des congés concaves)
    double drawerX = 0;             // bord gauche du tiroir
    double drawerWidth = 0;
    double drawerShown = 0;         // hauteur sortie (0 = rangé)
    double drawerRadius = 28;       // coins bas du tiroir
    double frameLeft = -1;          // épaisseur du bord gauche (barre permanente) ; négative = celle du cadre

    FrameShape scaled(double factor) const;

    // Parcourt la forme : moveTo / lineTo / arcTo(x, y, rayon, sens horaire) / close.
    template <typename Sink>
    void walk(Sink &&s) const;

    QString toSvg() const;
};

template <typename Sink>
void FrameShape::walk(Sink &&s) const
{
    const double w = width, h = height, t = frame, R = frameRadius;
    const double tl = frameLeft >= 0 ? frameLeft : frame; // bord gauche : la barre, s'il y en a une
    const double xl = drawerX, xr = drawerX + drawerWidth, e = drawerShown > 0 ? drawerShown : 0;
    const double f = e / 2 < R ? e / 2 : R;                                   // congé concave
    double rr = drawerRadius;
    if (e / 2 < rr) rr = e / 2;
    if (drawerWidth / 2 < rr) rr = drawerWidth / 2;

    // Contour de l'écran.
    s.moveTo(0, 0);
    s.lineTo(w, 0);
    s.lineTo(w, h);
    s.lineTo(0, h);
    s.close();

    // Trou intérieur, dans le sens horaire, avec l'encoche du tiroir.
    s.moveTo(tl + R, t);
    if (e > 0.5) {
        s.lineTo(xl - f, t);
        s.arcTo(xl, t + f, f, true);
        s.lineTo(xl, t + e - rr);
        s.arcTo(xl + rr, t + e, rr, false);
        s.lineTo(xr - rr, t + e);
        s.arcTo(xr, t + e - rr, rr, false);
        s.lineTo(xr, t + f);
        s.arcTo(xr + f, t, f, true);
    }
    s.lineTo(w - t - R, t);
    s.arcTo(w - t, t + R, R, true);
    s.lineTo(w - t, h - t - R);
    s.arcTo(w - t - R, h - t, R, true);
    s.lineTo(tl + R, h - t);
    s.arcTo(tl, h - t - R, R, true);
    s.lineTo(tl, t + R);
    s.arcTo(tl + R, t, R, true);
    s.close();
}

#include "frameshape.h"

FrameShape FrameShape::scaled(double k) const
{
    FrameShape s = *this;
    s.width *= k;
    s.height *= k;
    s.frame *= k;
    s.frameRadius *= k;
    s.drawerX *= k;
    s.drawerWidth *= k;
    s.drawerShown *= k;
    s.drawerRadius *= k;
    if (s.frameLeft >= 0)
        s.frameLeft *= k;
    return s;
}

QString FrameShape::toSvg() const
{
    struct Svg
    {
        QString out;
        void moveTo(double x, double y) { out += QStringLiteral("M%1 %2 ").arg(x).arg(y); }
        void lineTo(double x, double y) { out += QStringLiteral("L%1 %2 ").arg(x).arg(y); }
        void arcTo(double x, double y, double r, bool clockwise)
        {
            out += QStringLiteral("A%1 %1 0 0 %2 %3 %4 ").arg(r).arg(clockwise ? 1 : 0).arg(x).arg(y);
        }
        void close() { out += QStringLiteral("Z "); }
    } svg;
    walk(svg);
    return svg.out;
}

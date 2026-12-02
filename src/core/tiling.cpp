#include "tiling.h"

#include <algorithm>

namespace azuria::tiling {

int share(int length, int gap, int first, int rest)
{
    const int room = length - gap;
    int x = std::min(std::max(room / 2, first), room - rest);
    x = std::max(x, std::min(first, room));
    // Au-delà, fit() fait chevaucher plutôt qu'écraser.
    return std::clamp(x, room / 4, room - room / 4);
}

QList<QRect> dwindle(const QRect &area, const QList<QSize> &floors, int gap)
{
    const qsizetype n = floors.size();
    QList<QRect> result;
    result.reserve(n);
    QRect r = area;
    for (qsizetype i = 0; i < n; ++i) {
        if (i == n - 1) {
            result.append(r);
            break;
        }
        int restW = 0, restH = 0;
        for (qsizetype j = i + 1; j < n; ++j) {
            restW = std::max(restW, floors[j].width());
            restH = std::max(restH, floors[j].height());
        }
        if (r.width() >= r.height()) {
            const int w = share(r.width(), gap, std::max(0, floors[i].width()), restW);
            result.append(QRect(r.x(), r.y(), w, r.height()));
            r = QRect(r.x() + w + gap, r.y(), r.width() - w - gap, r.height());
        } else {
            const int h = share(r.height(), gap, std::max(0, floors[i].height()), restH);
            result.append(QRect(r.x(), r.y(), r.width(), h));
            r = QRect(r.x(), r.y() + h + gap, r.width(), r.height() - h - gap);
        }
    }
    return result;
}

QRect fit(const QRect &tile, const QSize &min, const QRect &area)
{
    const int w = std::max(tile.width(), std::min(min.width(), area.width()));
    const int h = std::max(tile.height(), std::min(min.height(), area.height()));
    const int x = std::clamp(tile.x(), area.left(), area.left() + area.width() - w);
    const int y = std::clamp(tile.y(), area.top(), area.top() + area.height() - h);
    return QRect(x, y, w, h);
}

QList<bool> floating(const QRect &area, const QList<QSize> &floors, int gap)
{
    QList<bool> out(floors.size(), false);
    for (;;) {
        QList<qsizetype> tiled;
        for (qsizetype i = 0; i < floors.size(); ++i)
            if (!out[i])
                tiled.append(i);
        if (tiled.size() <= 1)
            return out;
        // Cases sans tenir compte des minimums : la part normale de chacune.
        const QList<QRect> plain = dwindle(area, QList<QSize>(tiled.size()), gap);
        bool changed = false;
        for (qsizetype k = 0; k < tiled.size(); ++k) {
            const QSize f = floors[tiled[k]];
            if (f.width() > plain[k].width() || f.height() > plain[k].height()) {
                out[tiled[k]] = true;
                changed = true;
                break;
            }
        }
        if (!changed)
            return out;
    }
}

QRect centered(const QRect &area, const QSize &min)
{
    const int w = std::min(std::max(min.width(), 0), area.width());
    const int h = std::min(std::max(min.height(), 0), area.height());
    return QRect(area.x() + (area.width() - w) / 2, area.y() + (area.height() - h) / 2, w, h);
}

} // namespace azuria::tiling

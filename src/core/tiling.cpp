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

} // namespace azuria::tiling

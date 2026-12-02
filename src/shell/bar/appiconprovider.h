#pragma once

#include <QQuickImageProvider>

#include "windowlist.h"

// Icônes des fenêtres pour le QML : « image://appicon/<identifiant> » (WindowList::activeId). Lues à la demande,
// jamais pour un jeu (WindowList::iconOf).
class AppIconProvider : public QQuickImageProvider
{
public:
    AppIconProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}

    QImage requestImage(const QString &id, QSize *size, const QSize &requestedSize) override
    {
        const int want = requestedSize.isValid() ? qMax(requestedSize.width(), requestedSize.height()) : 64;
        QImage image = azuria::WindowList::iconOf(id, want);
        if (size)
            *size = image.size();
        return image;
    }
};

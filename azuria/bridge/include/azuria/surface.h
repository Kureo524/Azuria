// Ce que CXX-Qt n'expose pas : la surface des fenêtres, à régler avant la première, et l'arrêt depuis un autre fil.
#pragma once

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtGui/QSurfaceFormat>

namespace azuria {

// Anticrénelage multiéchantillon de toutes les fenêtres Qt Quick : les courbes du cadre restent lisses sans le moteur
// CurveRenderer, qui laisse une marche d'un pixel à côté des droites (constaté sur la scène DS-01 à 300 %).
inline void set_default_samples(int samples)
{
    QSurfaceFormat format = QSurfaceFormat::defaultFormat();
    format.setSamples(samples);
    QSurfaceFormat::setDefaultFormat(format);
}

// Arrête la boucle d'événements depuis n'importe quel fil. L'ordre passe par la file de Qt : donné avant `exec`, il
// attend son démarrage. L'application doit être vivante.
inline void request_quit()
{
    if (auto *app = QCoreApplication::instance())
        QMetaObject::invokeMethod(app, &QCoreApplication::quit, Qt::QueuedConnection);
}

} // namespace azuria

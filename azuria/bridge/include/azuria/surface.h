// Réglages de surface que Qt ne laisse poser qu'en C++, avant la création de la première fenêtre.
#pragma once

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

} // namespace azuria

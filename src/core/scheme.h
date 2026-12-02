#pragma once

#include <QColor>
#include <QImage>
#include <QList>
#include <QPair>
#include <QString>
#include <QStringList>

// Schémas de couleur Material You (docs/da.md §3), calculés par material-color-utilities (Google, Apache-2.0).
namespace azuria::scheme {

// Variantes M3 : tonalSpot (défaut), vibrant, expressive, fidelity, content, monochrome, neutral, rainbow,
// fruitSalad.
QStringList variants();
bool isVariant(const QString &name);

// Rôles M3, en camelCase (primary, onPrimary, surfaceContainerHigh…), dans un ordre stable.
QStringList roleNames();

// Les rôles du schéma pour une couleur source. Une variante inconnue donne tonalSpot.
QList<QPair<QString, QColor>> generate(QRgb source, const QString &variant, bool dark);

// Couleur source d'une image (fond d'écran) : quantification Celebi puis classement (Score) de la bibliothèque.
// L'image est réduite avant l'analyse ; à appeler hors du fil principal.
QRgb sourceFromImage(const QImage &image);

// Ton HCT d'une couleur (0 = noir, 100 = blanc), pour les tests et les contrôles de contraste.
double toneOf(QRgb color);

} // namespace azuria::scheme

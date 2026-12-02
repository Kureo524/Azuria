#pragma once

#include <QEasingCurve>
#include <QString>
#include <QStringList>

// Ressorts M3 Expressive (spécification publique Material 3), le mouvement de Caelestia (docs/da.md §7).
// Un ressort amorti de masse 1, lâché à 0 et tiré vers 1, est exposé comme courbe d'easing Qt sur sa durée de
// stabilisation (moins de 0,1 % de la cible).
namespace azuria::springs {

struct Spec
{
    const char *name;
    double stiffness;  // raideur
    double damping;    // amortissement relatif (1 = critique)
};

// spatialFast, spatialDefault, spatialSlow, effectsFast, effectsDefault, effectsSlow.
QStringList names();
bool contains(const QString &name);

// Position du ressort au temps t (secondes).
double positionAt(double stiffness, double damping, double seconds);
// Durée de stabilisation (secondes) : à partir de là, le ressort reste à moins de 0,1 % de sa cible.
double settleSeconds(double stiffness, double damping);

// Courbe d'easing et durée en millisecondes du ressort nommé (spatialDefault si le nom est inconnu).
QEasingCurve curve(const QString &name);
int durationMs(const QString &name);

} // namespace azuria::springs

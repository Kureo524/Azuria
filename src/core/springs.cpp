#include "springs.h"

#include <algorithm>
#include <cmath>

namespace azuria::springs {

namespace {

constexpr Spec kSpecs[] = {
    {"spatialFast", 1400, 0.9},  {"spatialDefault", 700, 0.9}, {"spatialSlow", 300, 0.9},
    {"effectsFast", 3800, 1.0},  {"effectsDefault", 1600, 1.0}, {"effectsSlow", 800, 1.0},
};
constexpr int kCount = int(std::size(kSpecs));

int indexOf(const QString &name)
{
    for (int i = 0; i < kCount; ++i)
        if (name == QLatin1StringView(kSpecs[i].name))
            return i;
    return 1; // spatialDefault
}

// QEasingCurve n'accepte qu'un pointeur de fonction : une fonction par ressort.
template <int I>
qreal easing(qreal progress)
{
    const Spec &s = kSpecs[I];
    if (progress >= 1.0)
        return 1.0;
    return positionAt(s.stiffness, s.damping, progress * settleSeconds(s.stiffness, s.damping));
}

constexpr QEasingCurve::EasingFunction kEasings[kCount] = {
    easing<0>, easing<1>, easing<2>, easing<3>, easing<4>, easing<5>,
};

} // namespace

QStringList names()
{
    QStringList out;
    for (const Spec &s : kSpecs)
        out << QString::fromLatin1(s.name);
    return out;
}

bool contains(const QString &name)
{
    return std::any_of(std::begin(kSpecs), std::end(kSpecs),
                       [&](const Spec &s) { return name == QLatin1StringView(s.name); });
}

double positionAt(double stiffness, double damping, double t)
{
    const double w = std::sqrt(stiffness);
    if (damping >= 1.0)
        return 1.0 - std::exp(-w * t) * (1.0 + w * t);
    const double root = std::sqrt(1.0 - damping * damping);
    const double wd = w * root;
    return 1.0 - std::exp(-damping * w * t) * (std::cos(wd * t) + damping / root * std::sin(wd * t));
}

double settleSeconds(double stiffness, double damping)
{
    const double w = std::sqrt(stiffness);
    // Amortissement critique : e^(-x)·(1 + x) passe sous 0,1 % à x ≈ 9,23 (le facteur 1 + x retarde l'arrivée).
    if (damping >= 1.0)
        return 9.24 / w * 1.05;
    // Sous-amorti : enveloppe e^(-ζωt) sous 0,1 %, plus une marge de 15 % pour la petite oscillation.
    return std::log(1000.0) / (damping * w) * 1.15;
}

QEasingCurve curve(const QString &name)
{
    QEasingCurve c;
    c.setCustomType(kEasings[indexOf(name)]);
    return c;
}

int durationMs(const QString &name)
{
    const Spec &s = kSpecs[indexOf(name)];
    return int(std::lround(settleSeconds(s.stiffness, s.damping) * 1000.0));
}

} // namespace azuria::springs

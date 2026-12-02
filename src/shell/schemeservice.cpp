#include "schemeservice.h"

#include <QFileInfo>
#include <QGuiApplication>
#include <QStyleHints>
#include <QImageReader>
#include <QtConcurrent/QtConcurrentRun>

#include "desktop.h"
#include "scheme.h"

namespace {

QColor mix(const QColor &a, const QColor &b, qreal t)
{
    return QColor::fromRgbF(float(a.redF() + (b.redF() - a.redF()) * t),
                            float(a.greenF() + (b.greenF() - a.greenF()) * t),
                            float(a.blueF() + (b.blueF() - a.blueF()) * t),
                            float(a.alphaF() + (b.alphaF() - a.alphaF()) * t));
}

} // namespace

SchemeService::SchemeService(azuria::Config *config, QObject *parent) : QObject(parent), m_config(config)
{
    // Valeurs de départ (avant le premier calcul) : schéma sombre neutre, pour ne jamais afficher du noir sur noir.
    for (const auto &[name, color] : azuria::scheme::generate(0xFF6750A4, QStringLiteral("tonalSpot"), true)) {
        m_palette.insert(name, color);
        m_to.insert(name, color);
    }

    // Transition de schéma : 400 ms, courbe M3 « standard » (docs/da.md §3).
    m_animation.setDuration(400);
    QEasingCurve standard(QEasingCurve::BezierSpline);
    standard.addCubicBezierSegment({0.2, 0.0}, {0.0, 1.0}, {1.0, 1.0});
    m_animation.setEasingCurve(standard);
    m_animation.setStartValue(0.0);
    m_animation.setEndValue(1.0);
    connect(&m_animation, &QVariantAnimation::valueChanged, this, [this](const QVariant &v) { step(v.toReal()); });

    connect(&m_dynamic, &QFutureWatcher<QPair<QRgb, QString>>::finished, this, [this] {
        const auto [source, origin] = m_dynamic.result();
        apply(source, origin);
    });
    connect(m_config, &azuria::Config::changed, this, &SchemeService::reconfigure);
    reconfigure();
}

void SchemeService::reconfigure()
{
    m_variant = m_config->value(QStringLiteral("appearance.variant")).toString();
    if (!azuria::scheme::isVariant(m_variant))
        m_variant = QStringLiteral("tonalSpot");
    m_dark = m_config->value(QStringLiteral("appearance.mode")).toString() != QLatin1StringView("light");
    // Barres de titre et contrôles natifs de Windows dans le même mode que le schéma.
    QGuiApplication::styleHints()->setColorScheme(m_dark ? Qt::ColorScheme::Dark : Qt::ColorScheme::Light);
    const QString scheme = m_config->value(QStringLiteral("appearance.scheme")).toString();

    if (scheme.startsWith(u'#') && QColor::isValidColorName(scheme)) {
        apply(QColor(scheme).rgb(), QStringLiteral("couleur choisie %1").arg(scheme));
        return;
    }
    // « dynamic » : couleur source du fond de Windows, analysée hors du fil principal (et une seule fois par image).
    const QString last = m_lastWallpaperKey;
    const QRgb lastSource = m_lastWallpaperSource;
    m_dynamic.setFuture(QtConcurrent::run([last, lastSource]() -> QPair<QRgb, QString> {
        const QString path = azuria::desktop::currentWallpaper();
        const QFileInfo info(path);
        const QString key = path + u'|' + QString::number(info.lastModified().toMSecsSinceEpoch());
        if (key == last && lastSource != 0)
            return {lastSource, path};
        QImageReader reader(path);
        // Décodage réduit quand le format le permet (JPEG) : seuls ~128 px servent.
        if (reader.supportsOption(QImageIOHandler::ScaledSize) && reader.size().isValid())
            reader.setScaledSize(reader.size().scaled(256, 256, Qt::KeepAspectRatio));
        return {azuria::scheme::sourceFromImage(reader.read()), path};
    }));
}

void SchemeService::apply(QRgb source, const QString &origin)
{
    if (origin != QLatin1StringView("couleur choisie") && QFileInfo::exists(origin)) {
        m_lastWallpaperKey = origin + u'|'
                             + QString::number(QFileInfo(origin).lastModified().toMSecsSinceEpoch());
        m_lastWallpaperSource = source;
    }
    m_source = QColor::fromRgb(source);
    m_origin = origin;

    m_from.clear();
    for (const QString &name : m_palette.keys())
        m_from.insert(name, m_palette.value(name).value<QColor>());
    m_to.clear();
    for (const auto &[name, color] : azuria::scheme::generate(source, m_variant, m_dark))
        m_to.insert(name, color);

    m_animation.stop();
    m_animation.start();
    emit changed();
}

void SchemeService::step(qreal t)
{
    for (auto it = m_to.cbegin(); it != m_to.cend(); ++it)
        m_palette.insert(it.key(), mix(m_from.value(it.key(), it.value()), it.value(), t));
    emit paletteStepped();
}

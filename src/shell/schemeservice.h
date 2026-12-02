#pragma once

#include <QColor>
#include <QFutureWatcher>
#include <QHash>
#include <QObject>
#include <QQmlPropertyMap>
#include <QVariantAnimation>

#include "config.h"

// Schéma de couleurs du shell (docs/da.md §3). Lit appearance.scheme / variant / mode dans la config, calcule les
// rôles M3 (couleur source tirée du fond de Windows en mode « dynamic », hors du fil principal) et les publie dans
// `palette`, exposé au QML sous le nom Theme. Un changement de schéma est animé (400 ms, courbe M3 standard).
class SchemeService : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QColor source READ source NOTIFY changed)
    Q_PROPERTY(QString variant READ variant NOTIFY changed)
    Q_PROPERTY(bool dark READ dark NOTIFY changed)
    Q_PROPERTY(QString origin READ origin NOTIFY changed)

public:
    explicit SchemeService(azuria::Config *config, QObject *parent = nullptr);

    QQmlPropertyMap *palette() { return &m_palette; }
    QColor source() const { return m_source; }
    QString variant() const { return m_variant; }
    bool dark() const { return m_dark; }
    // D'où vient la couleur source : chemin du fond d'écran, ou « couleur choisie ».
    QString origin() const { return m_origin; }
    // Le fond de Windows vient de changer : en mode « dynamic », la couleur source est recalculée (transition).
    void refresh() { reconfigure(); }

signals:
    void changed();
    // Les couleurs de `palette` viennent de changer (à chaque pas de la transition). QQmlPropertyMap ne le signale
    // pas pour des valeurs écrites depuis le C++ : ce signal sert au C++ (le cadre).
    void paletteStepped();

private:
    void reconfigure();
    void apply(QRgb source, const QString &origin);
    void step(qreal progress);

    azuria::Config *m_config;
    QQmlPropertyMap m_palette;
    QHash<QString, QColor> m_from;
    QHash<QString, QColor> m_to;
    QVariantAnimation m_animation;
    QFutureWatcher<QPair<QRgb, QString>> m_dynamic;
    QColor m_source;
    QString m_variant;
    bool m_dark = true;
    QString m_origin;
    QString m_lastWallpaperKey;   // chemin + date : on ne réanalyse pas une image inchangée
    QRgb m_lastWallpaperSource = 0;
};

#pragma once

#include "nativeframe.h"

#include <QAbstractNativeEventFilter>
#include <QElapsedTimer>
#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QVariantList>

#include <mutex>
#include <vector>

// Plomberie Windows de la scène Qt : placement natif, masque de clics, raccourci global, et mode banc.
class Shell : public QObject, public QAbstractNativeEventFilter
{
    Q_OBJECT
    Q_PROPERTY(bool translucent READ translucent CONSTANT)
    Q_PROPERTY(QString iconBase READ iconBase CONSTANT)
    Q_PROPERTY(bool benchRunning READ benchRunning NOTIFY benchRunningChanged)

public:
    Shell(const std::vector<MonitorInfo> &monitors, bool translucent, QObject *parent = nullptr);
    ~Shell() override;

    bool translucent() const { return m_translucent; }
    QString iconBase() const;
    bool benchRunning() const { return m_benchRunning; }

    void attach(QQuickWindow *launcher);
    void startBench(const QString &outputPath);
    // Amène la scène dans un état figé, pour les captures : favorites, search, commands, satellite.
    void startPose(const QString &pose);

    // Rectangles en DIP, dans le repère de la fenêtre. Liste vide = la fenêtre ne capte plus rien.
    Q_INVOKABLE void setMask(QWindow *window, const QVariantList &rects);
    // Place la fenêtre en bas, centrée, sur l'écran du curseur (ou l'écran principal pendant le banc).
    // `anchorX` : abscisse (DIP, repère de la fenêtre) qui doit tomber au centre de l'écran : celle du panneau.
    Q_INVOKABLE void placeLauncher(QWindow *window, qreal anchorX);
    Q_INVOKABLE void activate(QWindow *window);
    // Remet les lignes d'une liste dans l'ordre de leur propriété « index » (ordre lu par UI Automation).
    Q_INVOKABLE void orderByIndex(QQuickItem *rows);

    bool nativeEventFilter(const QByteArray &type, void *message, qintptr *result) override;

signals:
    void toggleRequested();
    void benchAction(const QString &action);
    void benchRunningChanged();

private:
    void runStep(int i);
    void finishBench();
    double nowMs() const { return m_clock.nsecsElapsed() / 1e6; }

    std::vector<MonitorInfo> m_monitors;
    bool m_translucent;
    QPointer<QQuickWindow> m_launcher;
    QElapsedTimer m_clock;

    struct Step { int delayMs; QString action; };
    std::vector<Step> m_steps;
    struct Action { QString name; double t; };
    std::vector<Action> m_actions;
    std::mutex m_frameMutex;
    std::vector<double> m_frames;
    QString m_benchPath;
    bool m_benchRunning = false;
    double m_refreshHz = 60;
};

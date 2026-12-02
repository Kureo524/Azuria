#pragma once

#include <QEasingCurve>
#include <QObject>
#include <QPointer>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <memory>

#include "audio.h"
#include "config.h"
#include "desktops.h"
#include "frames.h"
#include "gameguard.h"
#include "power.h"
#include "ipc.h"
#include "schemeservice.h"
#include "tiler.h"
#include "desktopview.h"
#include "explorer.h"
#include "hotkeys.h"
#include "keyboard.h"
#include "network.h"
#include "windowlist.h"
#include "spectrum.h"
#include "wallpaper.h"
#include "wallpaper/background.h"
#include "wallpaper/wallpapercache.h"

// Mouvement pour le QML (singleton Motion) : les ressorts M3, avec l'échelle d'animation de la config
// (appearance.anim.scale ; 0 = sans animation).
class Motion : public QObject
{
    Q_OBJECT
    Q_PROPERTY(qreal scale READ scale NOTIFY scaleChanged)

public:
    explicit Motion(azuria::Config *config, QObject *parent = nullptr);

    qreal scale() const { return m_scale; }
    Q_INVOKABLE QEasingCurve spring(const QString &name) const;
    Q_INVOKABLE int duration(const QString &name) const;

signals:
    void scaleChanged();

private:
    azuria::Config *m_config;
    qreal m_scale = 1.0;
};

// Le shell : config, thème, commandes reçues par IPC, fenêtres. Exposé au QML sous le nom Shell.
class Shell : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString version READ version CONSTANT)
    Q_PROPERTY(QStringList variants READ variants CONSTANT)
    Q_PROPERTY(QStringList roles READ roles CONSTANT)
    Q_PROPERTY(QStringList configWarnings READ configWarnings NOTIFY configChanged)
    // Fenêtre de bureau (horloge, visualiseur) : options background.*, jamais pendant un jeu.
    Q_PROPERTY(bool desktopActive READ desktopActive NOTIFY desktopChanged)
    Q_PROPERTY(bool desktopClock READ desktopClock NOTIFY desktopChanged)
    Q_PROPERTY(bool desktopVisualiser READ desktopVisualiser NOTIFY desktopChanged)

public:
    Shell();
    ~Shell() override;

    // Faux si un autre shell tient déjà le canal IPC.
    bool start();

    QString version() const;
    QStringList variants() const;
    QStringList roles() const;
    QStringList configWarnings() const { return m_config.warnings(); }
    bool desktopActive() const { return m_desktopActive; }
    bool desktopClock() const { return m_desktopClock; }
    bool desktopVisualiser() const { return m_desktopVisualiser; }

    Q_INVOKABLE void openGallery();
    Q_INVOKABLE void quit();
    // Règle le schéma dans la config ; une chaîne vide laisse la valeur actuelle.
    Q_INVOKABLE void setScheme(const QString &name, const QString &variant, const QString &mode);

signals:
    void configChanged();
    void desktopChanged();

private:
    azuria::ipc::Reply handle(const azuria::cli::Command &command);
    // Options du bureau, jeu, Explorateur : crée ou détruit la fenêtre de bureau.
    void updateDesktop();
    // Le visualiseur ne capture le son que si sa bande est visible sur au moins un écran.
    void updateSpectrum();
    void explorerRestarted();
    void recreateDesktop();
    QList<QRect> desktopBands() const;

    azuria::Config m_config;
    SchemeService m_scheme;
    Motion m_motion;
    // Services du cœur (phase 1), créés au démarrage du shell.
    std::unique_ptr<azuria::AudioService> m_audio;
    std::unique_ptr<azuria::PowerService> m_power;
    std::unique_ptr<azuria::DesktopsService> m_desktops;
    std::unique_ptr<azuria::GameGuard> m_game;
    std::unique_ptr<FrameService> m_frames;
    std::unique_ptr<azuria::Tiler> m_tiler;
    std::unique_ptr<azuria::WallpaperService> m_wallpapers;
    // Barre (phase 4).
    std::unique_ptr<azuria::WindowList> m_windows;
    std::unique_ptr<azuria::KeyboardService> m_keyboard;
    std::unique_ptr<azuria::NetworkService> m_network;
    std::unique_ptr<azuria::Hotkeys> m_hotkeys;   // crochet clavier, retiré devant un jeu
    BackgroundService m_background;
    WallpaperCache m_wallpaperCache;
    azuria::AudioSpectrum m_spectrum;
    azuria::DesktopView m_desktopView;
    azuria::ExplorerWatch m_explorer;
    bool m_desktopActive = false;
    bool m_desktopClock = false;
    bool m_desktopVisualiser = false;
    QList<QRect> m_desktopBands;   // bande du bas de chaque écran, pour savoir si elle a bougé
    azuria::ipc::Server m_ipc;
    QQmlApplicationEngine m_engine;
    QPointer<QQuickWindow> m_gallery;
    std::unique_ptr<QObject> m_wallpaperFades; // wallpaper/WallpaperRoot.qml : un fondu par écran
    std::unique_ptr<QObject> m_desktopLayers;  // wallpaper/DesktopRoot.qml : horloge et visualiseur
    std::unique_ptr<QObject> m_bar;            // bar/BarRoot.qml : la barre verticale
    std::unique_ptr<QObject> m_drawers;   // Frame/Drawers.qml : les tiroirs de chaque écran
};

#include "shell.h"

#include <QCoreApplication>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QQmlComponent>
#include <QQmlContext>
#include <QtQml>

#include "scheme.h"
#include "springs.h"
#include "bar/appiconprovider.h"
#include "wallpaper/spectrumbars.h"
#include "wallpaper/wallpaperlayer.h"

#include <QScreen>

Motion::Motion(azuria::Config *config, QObject *parent) : QObject(parent), m_config(config)
{
    auto read = [this] {
        const qreal s = qBound(0.0, m_config->value(QStringLiteral("appearance.anim.scale")).toReal(), 4.0);
        if (!qFuzzyCompare(s + 1.0, m_scale + 1.0)) {
            m_scale = s;
            emit scaleChanged();
        }
    };
    connect(m_config, &azuria::Config::changed, this, read);
    read();
}

QEasingCurve Motion::spring(const QString &name) const
{
    return azuria::springs::curve(name);
}

int Motion::duration(const QString &name) const
{
    return int(azuria::springs::durationMs(name) * m_scale);
}

Shell::Shell()
    : m_scheme(&m_config), m_motion(&m_config),
      m_ipc([this](const azuria::cli::Command &c) { return handle(c); })
{
    connect(&m_config, &azuria::Config::changed, this, &Shell::configChanged);
}

Shell::~Shell() = default;

bool Shell::start()
{
    if (!m_ipc.listen())
        return false;
    m_config.load();
    for (const QString &w : m_config.warnings())
        qWarning().noquote() << "Config :" << w;

    // Polices embarquées (réduites par tools/fonts/subset-fonts.py).
    const QByteArray only = qgetenv("AZURIA_POLICES"); // diagnostic : ne charger que certaines polices
    for (const char *font : {"GoogleSansFlex.ttf", "Rubik.ttf", "MaterialSymbolsRounded.ttf"}) {
        if (!only.isNull() && !only.contains(font))
            continue;
        const QString path = QStringLiteral(":/qt/qml/Azuria/assets/fonts/%1").arg(QLatin1StringView(font));
        if (QFontDatabase::addApplicationFont(path) < 0)
            qWarning().noquote() << "Police introuvable :" << path;
    }

    m_audio = std::make_unique<azuria::AudioService>();
    m_power = std::make_unique<azuria::PowerService>();
    m_desktops = std::make_unique<azuria::DesktopsService>();
    m_game = std::make_unique<azuria::GameGuard>();
    m_frames = std::make_unique<FrameService>(&m_config, &m_scheme, m_game.get());
    // Pavage : contour de la fenêtre active à la couleur `primary` ; recalage quand les bords réservés changent.
    m_tiler = std::make_unique<azuria::Tiler>(&m_config, m_game.get());
    auto border = [this] { m_tiler->setBorderColor(m_scheme.palette()->value(QStringLiteral("primary")).value<QColor>()); };
    border();
    connect(&m_scheme, &SchemeService::paletteStepped, m_tiler.get(), border);
    connect(m_frames.get(), &FrameService::workAreaChanged, m_tiler.get(), &azuria::Tiler::relayout);
    // Fonds : une fois le fond posé chez Windows, le schéma « dynamic » en tire sa couleur (transition 400 ms).
    m_wallpapers = std::make_unique<azuria::WallpaperService>(&m_config);
    connect(m_wallpapers.get(), &azuria::WallpaperService::applied, this, [this] { m_scheme.refresh(); });

    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Audio", m_audio.get());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Power", m_power.get());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Desktops", m_desktops.get());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Game", m_game.get());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Theme", m_scheme.palette());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Scheme", &m_scheme);
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Motion", &m_motion);
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Shell", this);
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Frames", m_frames.get());

    // Barre : fenêtre active et bureaux occupés, disposition clavier, réseau ; tout s'arrête devant un jeu.
    m_windows = std::make_unique<azuria::WindowList>(m_desktops.get());
    m_keyboard = std::make_unique<azuria::KeyboardService>();
    m_network = std::make_unique<azuria::NetworkService>();
    connect(m_game.get(), &azuria::GameGuard::changed, m_windows.get(), [this] {
        m_windows->setSuspended(m_game->gameActive() || m_game->fullscreen());
    });
    m_windows->setSuspended(m_game->gameActive() || m_game->fullscreen());

    // Ctrl+Win+→ sur le dernier bureau en crée un, jusqu'au nombre affiché dans la barre (bar.workspaces).
    m_hotkeys = std::make_unique<azuria::Hotkeys>([this] {
        const int count = m_desktops->count();
        return m_desktops->current() == count - 1 && count < m_frames->workspaces();
    });
    auto hotkeysForGame = [this] { m_hotkeys->setEnabled(!m_game->gameActive() && !m_game->fullscreen()); };
    connect(m_game.get(), &azuria::GameGuard::changed, m_hotkeys.get(), hotkeysForGame);
    hotkeysForGame();
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Windows", m_windows.get());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Keyboard", m_keyboard.get());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Network", m_network.get());
    m_engine.addImageProvider(QStringLiteral("appicon"), new AppIconProvider); // le moteur le possède
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Wallpapers", m_wallpapers.get());
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Background", &m_background);
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "WallpaperCache", &m_wallpaperCache);
    qmlRegisterType<WallpaperLayer>("Azuria.Native", 1, 0, "WallpaperLayer");
    qmlRegisterType<SpectrumBars>("Azuria.Native", 1, 0, "SpectrumBars");
    qmlRegisterSingletonInstance("Azuria.Native", 1, 0, "Spectrum", &m_spectrum);

    // Fenêtre de bureau (horloge, visualiseur), selon les options background.* ; redémarrage de l'Explorateur.
    connect(&m_config, &azuria::Config::changed, this, &Shell::updateDesktop);
    connect(m_game.get(), &azuria::GameGuard::changed, this, &Shell::updateDesktop);
    connect(&m_desktopView, &azuria::DesktopView::changed, this, &Shell::updateSpectrum);
    connect(&m_explorer, &azuria::ExplorerWatch::restarted, this, &Shell::explorerRestarted);
    // La bande du bas suit la zone utile (barre des tâches, épaisseur du cadre) : si elle change, la fenêtre de
    // bureau est recréée à sa nouvelle place (on ne déplace jamais une fenêtre rattachée à l'Explorateur).
    m_desktopBands = desktopBands();
    connect(m_frames.get(), &FrameService::workAreaChanged, this, [this] {
        const QList<QRect> bands = desktopBands();
        if (bands == m_desktopBands)
            return;
        m_desktopBands = bands;
        recreateDesktop();
    });
    connect(qGuiApp, &QGuiApplication::screenAdded, this, &Shell::updateSpectrum);
    connect(qGuiApp, &QGuiApplication::screenRemoved, this, &Shell::updateSpectrum);
    updateDesktop();
    QQmlComponent desktop(&m_engine, QStringLiteral("Azuria"), QStringLiteral("DesktopRoot"));
    m_desktopLayers.reset(desktop.create());
    if (!m_desktopLayers)
        qWarning().noquote() << desktop.errorString();

    // Un fondu par écran pour les changements de fond (au repos, c'est Windows qui affiche le fond).
    QQmlComponent fades(&m_engine, QStringLiteral("Azuria"), QStringLiteral("WallpaperRoot"));
    m_wallpaperFades.reset(fades.create());
    if (!m_wallpaperFades)
        qWarning().noquote() << fades.errorString();

    // La barre verticale, sur l'écran principal.
    QQmlComponent bar(&m_engine, QStringLiteral("Azuria"), QStringLiteral("BarRoot"));
    m_bar.reset(bar.create());
    if (!m_bar)
        qWarning().noquote() << bar.errorString();

    // Les tiroirs de chaque écran (le cadre, lui, est déjà dessiné par FrameService).
    QQmlComponent drawers(&m_engine, QStringLiteral("Azuria"), QStringLiteral("Drawers"));
    m_drawers.reset(drawers.create());
    if (!m_drawers)
        qWarning().noquote() << drawers.errorString();
    return true;
}

QString Shell::version() const
{
    return QCoreApplication::applicationVersion();
}

QStringList Shell::variants() const
{
    return azuria::scheme::variants();
}

QStringList Shell::roles() const
{
    return azuria::scheme::roleNames();
}

void Shell::openGallery()
{
    if (m_gallery) {
        m_gallery->show();
        m_gallery->raise();
        m_gallery->requestActivate();
        return;
    }
    QQmlComponent component(&m_engine, QStringLiteral("Azuria"), QStringLiteral("Gallery"));
    QObject *object = component.create();
    if (!object) {
        qWarning().noquote() << component.errorString();
        return;
    }
    m_gallery = qobject_cast<QQuickWindow *>(object);
    if (!m_gallery) {
        delete object;
        return;
    }
    // Fermée, la galerie est détruite : rien ne reste en mémoire.
    connect(m_gallery, &QWindow::visibleChanged, m_gallery, [w = m_gallery.data()](bool visible) {
        if (!visible)
            w->deleteLater();
    });
    m_gallery->show();
    m_gallery->requestActivate();
}

void Shell::updateDesktop()
{
    const bool clock = m_config.value(QStringLiteral("background.clock")).toBool();
    const bool visualiser = m_config.value(QStringLiteral("background.visualiser")).toBool();
    const bool active = (clock || visualiser) && !m_game->gameActive() && !m_game->fullscreen();
    if (clock != m_desktopClock || visualiser != m_desktopVisualiser || active != m_desktopActive) {
        m_desktopClock = clock;
        m_desktopVisualiser = visualiser;
        m_desktopActive = active;
        emit desktopChanged();
    }
    // Les fenêtres ne sont suivies que pour le visualiseur.
    m_desktopView.setWatching(active && visualiser);
    updateSpectrum();
}

void Shell::updateSpectrum()
{
    bool visible = false;
    // AZURIA_VISUALISEUR_TOUJOURS=1 (diagnostic) : capture même bureau couvert, pour vérifier le son sans rien
    // déplacer à l'écran.
    if (m_desktopActive && m_desktopVisualiser && qEnvironmentVariableIsSet("AZURIA_VISUALISEUR_TOUJOURS"))
        visible = true;
    else if (m_desktopActive && m_desktopVisualiser) {
        for (QScreen *screen : QGuiApplication::screens())
            if (m_desktopView.uncovered(BackgroundService::bandRect(screen, BackgroundService::kDesktopBand)))
                visible = true;
    }
    m_spectrum.setRunning(visible);
}

// L'Explorateur a redémarré : son WorkerW est neuf (fenêtre de bureau à recréer), et ses barres d'application
// ont oublié nos réservations.
void Shell::explorerRestarted()
{
    qInfo("L'Explorateur a redémarré : cadre, réservations et fenêtre de bureau refaits.");
    m_frames->reattach();
    recreateDesktop();
}

void Shell::recreateDesktop()
{
    if (!m_desktopActive)
        return;
    m_desktopActive = false;
    emit desktopChanged();
    QMetaObject::invokeMethod(this, &Shell::updateDesktop, Qt::QueuedConnection);
}

QList<QRect> Shell::desktopBands() const
{
    QList<QRect> bands;
    for (QScreen *screen : QGuiApplication::screens())
        bands.append(BackgroundService::bandRect(screen, BackgroundService::kDesktopBand));
    return bands;
}

void Shell::quit()
{
    QCoreApplication::quit();
}

void Shell::setScheme(const QString &name, const QString &variant, const QString &mode)
{
    if (!name.isEmpty())
        m_config.setValue(QStringLiteral("appearance.scheme"), name);
    if (!variant.isEmpty())
        m_config.setValue(QStringLiteral("appearance.variant"), variant);
    if (!mode.isEmpty())
        m_config.setValue(QStringLiteral("appearance.mode"), mode);
}

azuria::ipc::Reply Shell::handle(const azuria::cli::Command &c)
{
    if (c.group == QLatin1StringView("shell") && c.action == QLatin1StringView("gallery")) {
        openGallery();
        return {true, QStringLiteral("Galerie ouverte.")};
    }
    if (c.group == QLatin1StringView("shell") && c.action == QLatin1StringView("quit")) {
        QMetaObject::invokeMethod(this, &Shell::quit, Qt::QueuedConnection); // après la réponse
        return {true, QStringLiteral("Azuria se ferme.")};
    }
    if (c.group == QLatin1StringView("scheme") && c.action == QLatin1StringView("set")) {
        setScheme(c.options.value("name").toString(), c.options.value("variant").toString(),
                  c.options.value("mode").toString());
        return {true, QStringLiteral("Schéma : %1, %2, %3.")
                          .arg(m_config.value("appearance.scheme").toString(),
                               m_config.value("appearance.variant").toString(),
                               m_config.value("appearance.mode").toString())};
    }
    if (c.group == QLatin1StringView("shell") && c.action == QLatin1StringView("toggle")) {
        // Tiroirs vides de la phase 2 ; les autres panneaux arrivent avec leur phase.
        static const QStringList drawers = {QStringLiteral("dashboard"), QStringLiteral("launcher"),
                                            QStringLiteral("sidebar")};
        const QString panel = c.options.value("panel").toString();
        if (panel == QLatin1StringView("bar"))
            return {false, QStringLiteral("La barre est permanente (bar.persistent) ; le mode au survol viendra plus tard.")};
        if (!drawers.contains(panel))
            return {false, QStringLiteral("Le panneau « %1 » arrive en phase 7 (docs/plan-refonte.md).").arg(panel)};
        if (m_frames->suspended())
            return {false, QStringLiteral("Un jeu est au premier plan : les tiroirs sont masqués.")};
        m_frames->toggle(panel);
        return {true, QStringLiteral("Tiroir « %1 » basculé.").arg(panel)};
    }
    if (c.group == QLatin1StringView("wallpaper")) {
        if (m_game->gameActive())
            return {false, QStringLiteral("Un jeu est au premier plan : le fond changera après la partie.")};
        if (c.action == QLatin1StringView("random")) {
            if (!m_wallpapers->requestRandom())
                return {false, QStringLiteral("Aucun fond dans le dossier (Images\\Wallpapers, ou paths.wallpaperDir).")};
            return {true, QStringLiteral("Fond : %1").arg(m_wallpapers->requested())};
        }
        const QString file = c.options.value("file").toString();
        if (!m_wallpapers->request(file))
            return {false, QStringLiteral("Image introuvable ou illisible : %1").arg(file)};
        return {true, QStringLiteral("Fond : %1").arg(m_wallpapers->requested())};
    }
    return {false, QStringLiteral("Commande inconnue.")};
}

#include "frames.h"
#include "framesurface.h"

#include <QCursor>
#include <QElapsedTimer>
#include <QGuiApplication>
#include <QTimer>
#include <QScreen>
#include <qscreen_platform.h>

#include <windows.h>

#include <cmath>

namespace {

HWND hwndOf(QQuickWindow *window)
{
    return window ? reinterpret_cast<HWND>(window->winId()) : nullptr;
}

// Rectangle physique de l'écran, lu chez Windows (HMONITOR).
QRect monitorRect(QScreen *screen)
{
    auto *ws = screen ? screen->nativeInterface<QNativeInterface::QWindowsScreen>() : nullptr;
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!ws || !GetMonitorInfoW(ws->handle(), &info))
        return {};
    const RECT r = info.rcMonitor;
    return QRect(QPoint(r.left, r.top), QPoint(r.right - 1, r.bottom - 1));
}

// Les écrans de Qt.application.screens sont des QQuickScreenInfo, pas des QScreen : on retrouve le QScreen par sa
// position logique (le nom n'est pas fiable, « Display » pour le deuxième écran ; prototypes/qt-tiroirs).
QScreen *toScreen(QObject *info)
{
    if (auto *screen = qobject_cast<QScreen *>(info))
        return screen;
    if (!info)
        return nullptr;
    const QPoint topLeft(info->property("virtualX").toInt(), info->property("virtualY").toInt());
    for (QScreen *screen : QGuiApplication::screens())
        if (screen->geometry().topLeft() == topLeft)
            return screen;
    return nullptr;
}

} // namespace

// Déclencheur d'un tiroir rangé : une fenêtre Win32 sans aucun rendu (WS_EX_NOREDIRECTIONBITMAP, rien n'y est
// dessiné), posée sur la bande du cadre face au tiroir. Elle ne coûte presque rien, alors qu'une fenêtre Qt garde
// ~18 Mo (son périphérique Direct3D) même vide : la fenêtre Qt du tiroir n'existe à l'écran que tiroir sorti.
struct FrameService::Trigger
{
    FrameService *service = nullptr;
    QPointer<QQuickWindow> window;
    HWND hwnd = nullptr;
    bool hover = false;      // le tiroir s'ouvre au survol : sinon le déclencheur reste caché
    bool tracking = false;

    static LRESULT CALLBACK proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
    {
        auto *t = reinterpret_cast<Trigger *>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
        switch (msg) {
        case WM_MOUSEACTIVATE:
            return MA_NOACTIVATE;
        case WM_MOUSEMOVE:
            // Une seule notification par entrée du curseur.
            if (t && !t->tracking) {
                t->tracking = true;
                TRACKMOUSEEVENT tme{sizeof(tme), TME_LEAVE, hwnd, 0};
                TrackMouseEvent(&tme);
                if (t->window)
                    emit t->service->triggered(t->window);
            }
            return 0;
        case WM_MOUSELEAVE:
            if (t)
                t->tracking = false;
            return 0;
        }
        return DefWindowProcW(hwnd, msg, wp, lp);
    }

    Trigger(FrameService *s, QQuickWindow *w) : service(s), window(w)
    {
        static const wchar_t *className = L"AzuriaDrawerTrigger";
        static bool registered = false;
        if (!registered) {
            WNDCLASSEXW wc{sizeof(wc)};
            wc.lpfnWndProc = proc;
            wc.hInstance = GetModuleHandleW(nullptr);
            wc.lpszClassName = className;
            wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
            RegisterClassExW(&wc);
            registered = true;
        }
        hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                               className, L"Azuria déclencheur", WS_POPUP, 0, 0, 0, 0, nullptr, nullptr,
                               GetModuleHandleW(nullptr), nullptr);
        if (hwnd)
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(this));
    }
    ~Trigger()
    {
        if (hwnd)
            DestroyWindow(hwnd);
    }
    void place(const QRect &r)
    {
        if (hwnd)
            SetWindowPos(hwnd, HWND_TOPMOST, r.x(), r.y(), r.width(), r.height(), SWP_NOACTIVATE);
    }
    void setVisible(bool visible)
    {
        if (hwnd)
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                         SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE
                             | (visible ? SWP_SHOWWINDOW : SWP_HIDEWINDOW));
    }
};

struct FrameService::Monitor
{
    QPointer<QScreen> screen;
    QRect rect;      // pixels physiques
    double scale = 1;
    double left = 0; // épaisseur du bord gauche (logique) : la barre sur son écran, sinon le cadre
    std::unique_ptr<FrameSurface> surface;
    std::unique_ptr<azuria::AppBar> bars[4];
};

FrameService::FrameService(azuria::Config *config, SchemeService *scheme, azuria::GameGuard *game,
                           QObject *parent)
    : QObject(parent), m_config(config), m_scheme(scheme), m_game(game)
{
    readConfig();
    connect(m_config, &azuria::Config::changed, this, [this] {
        const qreal t = m_thickness, r = m_rounding, b = barWidth();
        const int w = m_workspaces;
        readConfig();
        if (w != m_workspaces && t == m_thickness && r == m_rounding && b == barWidth())
            emit geometryChanged(); // seul le nombre de bureaux change : rien à reconstruire
        if (t != m_thickness || r != m_rounding || b != barWidth()) {
            emit geometryChanged();
            scheduleRebuild();
        }
    });
    connect(m_scheme, &SchemeService::paletteStepped, this, [this] {
        const QColor c = frameColor();
        for (auto &m : m_monitors)
            if (m->surface)
                m->surface->setColor(c);
    });
    connect(m_game, &azuria::GameGuard::changed, this, &FrameService::updateSuspended);

    // Écran branché, débranché, changé de résolution ou d'échelle : tout est reconstruit (les tiroirs, en QML,
    // suivent Qt.application.screens).
    auto watch = [this](QScreen *s) {
        connect(s, &QScreen::geometryChanged, this, &FrameService::scheduleRebuild);
        connect(s, &QScreen::physicalDotsPerInchChanged, this, &FrameService::scheduleRebuild);
    };
    for (QScreen *s : QGuiApplication::screens())
        watch(s);
    connect(qGuiApp, &QGuiApplication::screenAdded, this, [this, watch](QScreen *s) {
        watch(s);
        scheduleRebuild();
    });
    connect(qGuiApp, &QGuiApplication::screenRemoved, this, &FrameService::scheduleRebuild);

    m_suspended = m_game->gameActive() || m_game->fullscreen();
    rebuild();
}

FrameService::~FrameService() = default;

void FrameService::readConfig()
{
    m_thickness = qBound(0.0, m_config->value(QStringLiteral("border.thickness")).toReal(), 64.0);
    m_rounding = qBound(0.0, m_config->value(QStringLiteral("border.rounding")).toReal(), 96.0);
    m_barPersistent = m_config->value(QStringLiteral("bar.persistent")).toBool();
    m_barWidth = qBound(32.0, m_config->value(QStringLiteral("bar.width")).toReal(), 96.0);
    m_workspaces = qBound(1, m_config->value(QStringLiteral("bar.workspaces")).toInt(), 20);
}

qreal FrameService::barWidth() const
{
    return m_barPersistent ? m_barWidth : 0;
}

bool FrameService::isBarScreen(QObject *screenInfo) const
{
    return m_barPersistent && toScreen(screenInfo) == QGuiApplication::primaryScreen();
}

QColor FrameService::frameColor() const
{
    return m_scheme->palette()->value(QStringLiteral("surface")).value<QColor>();
}

void FrameService::scheduleRebuild()
{
    // Plusieurs signaux arrivent d'un coup (géométrie, DPI, écran ajouté) : une seule reconstruction.
    if (m_rebuildPending)
        return;
    m_rebuildPending = true;
    QMetaObject::invokeMethod(this, [this] {
        m_rebuildPending = false;
        rebuild();
    }, Qt::QueuedConnection);
}

void FrameService::rebuild()
{
    m_monitors.clear(); // détruit les cadres et lève les réservations
    for (QScreen *screen : QGuiApplication::screens()) {
        auto m = std::make_unique<Monitor>();
        m->screen = screen;
        m->rect = monitorRect(screen);
        m->scale = screen->devicePixelRatio();
        if (m->rect.isEmpty())
            continue;
        // La barre permanente est le bord gauche du cadre, élargi, sur l'écran principal (docs/da.md §8).
        m->left = isBarScreen(screen) ? std::max(m_barWidth, m_thickness) : m_thickness;
        if (m_thickness > 0 || m->left > 0) {
            m->surface = std::make_unique<FrameSurface>(m->rect, m->scale, frameColor(), m_thickness, m_rounding,
                                                        m->left);
            m->surface->setVisible(!m_suspended);
        }
        for (auto &bar : m->bars)
            bar = std::make_unique<azuria::AppBar>([this] {
                // Une autre barre a bougé : on réserve à nouveau, une fois pour toutes les notifications reçues.
                if (m_reservePending)
                    return;
                m_reservePending = true;
                QMetaObject::invokeMethod(this, [this] {
                    m_reservePending = false;
                    reserve();
                }, Qt::QueuedConnection);
            });
        m_monitors.push_back(std::move(m));
    }
    reserve();
}

void FrameService::reserve()
{
    using azuria::Edge;
    static const Edge edges[4] = {Edge::Left, Edge::Top, Edge::Right, Edge::Bottom};
    for (auto &m : m_monitors) {
        const int t = int(std::lround(m_thickness * m->scale));
        const int left = int(std::lround(m->left * m->scale)); // la barre, sur son écran
        for (int i = 0; i < 4; ++i) {
            if (m_suspended)
                m->bars[i]->release();
            else
                m->bars[i]->reserve(m->rect, edges[i], edges[i] == Edge::Left ? left : t);
        }
    }
    emit workAreaChanged();
}

void FrameService::updateSuspended()
{
    const bool suspended = m_game->gameActive() || m_game->fullscreen();
    if (suspended == m_suspended)
        return;
    m_suspended = suspended;
    for (auto &m : m_monitors)
        if (m->surface)
            m->surface->setVisible(!suspended);
    reserve();
    for (auto &[window, trigger] : m_triggers)
        updateTrigger(window);
    emit suspendedChanged();
}

void FrameService::prepareDrawer(QQuickWindow *window, bool warm)
{
    HWND hwnd = hwndOf(window);
    if (!hwnd)
        return;
    if (!m_triggers.contains(window)) {
        // Mesuré le 2 décembre 2026 (portable, 144 Hz), entre l'apparition de la fenêtre et sa première image :
        // - fenêtre « froide » (elle rend son périphérique graphique une fois masquée) : ~32 ms, et une image perdue
        //   au départ ; rien ne reste en mémoire ;
        // - fenêtre « chaude » (périphérique gardé) : ~1,2 ms, aucune image perdue ; ~14 Mo de plus.
        // Au chaud, donc, seulement les tiroirs qui s'ouvrent au survol : c'est là que « sans délai » se sent.
        window->setPersistentGraphics(warm);
        window->setPersistentSceneGraph(warm);
        if (warm) {
            // Première image tout de suite, fenêtre vide (le tiroir est rangé, rien n'est dessiné), puis masquée :
            // même la première ouverture est immédiate.
            auto once = std::make_shared<QMetaObject::Connection>();
            *once = connect(window, &QQuickWindow::frameSwapped, this, [window, once] {
                QObject::disconnect(*once);
                if (!window->property("open").toBool())
                    window->hide();
            }, Qt::QueuedConnection);
            // Après placeDrawer, appelé juste après celle-ci : la fenêtre apparaît à sa place.
            QMetaObject::invokeMethod(window, [window] {
                if (!window->isVisible())
                    window->show();
            }, Qt::QueuedConnection);
        }
        m_triggers.emplace(window, std::make_unique<Trigger>(this, window));
        m_triggers[window]->hover = warm;
        connect(window, &QWindow::visibleChanged, this, [this, window] { updateTrigger(window); });
        connect(window, &QObject::destroyed, this, [this, window] { m_triggers.erase(window); });
        if (qEnvironmentVariableIsSet("AZURIA_TRACE_TIROIRS"))
            traceFrames(window);
    }
    LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    ex |= WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    ex &= ~WS_EX_APPWINDOW;
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED);
}

void FrameService::placeDrawer(QQuickWindow *window, QObject *screenInfo, const QString &edge, qreal along,
                               const QRectF &trigger)
{
    HWND hwnd = hwndOf(window);
    QScreen *screen = toScreen(screenInfo);
    const QRect m = monitorRect(screen);
    if (!hwnd || m.isEmpty())
        return;
    const double scale = screen->devicePixelRatio();
    const int w = int(std::lround(window->width() * scale));
    const int h = int(std::lround(window->height() * scale));
    const int a = int(std::lround(along * scale));
    int x = m.left(), y = m.top();
    if (edge == QLatin1StringView("top") || edge == QLatin1StringView("bottom")) {
        x += a;
        y = edge == QLatin1StringView("top") ? m.top() : m.bottom() + 1 - h;
    } else {
        y += a;
        x = edge == QLatin1StringView("left") ? m.left() : m.right() + 1 - w;
    }
    SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);

    if (auto it = m_triggers.find(window); it != m_triggers.end()) {
        it->second->place(QRect(x + int(std::lround(trigger.x() * scale)), y + int(std::lround(trigger.y() * scale)),
                                int(std::lround(trigger.width() * scale)),
                                int(std::lround(trigger.height() * scale))));
        updateTrigger(window);
    }
}

void FrameService::updateTrigger(QQuickWindow *window)
{
    if (auto it = m_triggers.find(window); it != m_triggers.end())
        it->second->setVisible(it->second->hover && !m_suspended && !window->isVisible());
}

void FrameService::placeBar(QQuickWindow *window, QObject *screenInfo)
{
    HWND hwnd = hwndOf(window);
    QScreen *screen = toScreen(screenInfo);
    const QRect m = monitorRect(screen);
    if (!hwnd || m.isEmpty())
        return;
    LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    ex = (ex | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST) & ~WS_EX_APPWINDOW;
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
    const int w = int(std::lround(std::max(m_barWidth, m_thickness) * screen->devicePixelRatio()));
    SetWindowPos(hwnd, HWND_TOPMOST, m.left(), m.top(), w, m.height(),
                 SWP_NOACTIVATE | SWP_FRAMECHANGED);
}

void FrameService::setInputShape(QQuickWindow *window, const QVariantList &rects)
{
    HWND hwnd = hwndOf(window);
    if (!hwnd)
        return;
    const qreal dpr = window->devicePixelRatio();
    auto px = [dpr](qreal v) { return int(std::lround(v * dpr)); };
    HRGN shape = CreateRectRgn(0, 0, 0, 0);
    for (const QVariant &v : rects) {
        const QRectF r = v.toRectF(); // `rect` QML
        const int x = px(r.x()), y = px(r.y());
        const int w = px(r.width()), h = px(r.height());
        if (w <= 0 || h <= 0)
            continue;
        HRGN rect = CreateRectRgn(x, y, x + w, y + h);
        CombineRgn(shape, shape, rect, RGN_OR);
        DeleteObject(rect);
    }
    // SetWindowRgn prend possession de la région.
    if (!SetWindowRgn(hwnd, shape, TRUE))
        DeleteObject(shape);
}

// AZURIA_TRACE_TIROIRS=1 (diagnostic) : pour chaque sortie d'un tiroir, le délai entre l'apparition de la fenêtre
// et sa première image, puis la régularité des images jusqu'à la fin du mouvement.
void FrameService::traceFrames(QQuickWindow *window)
{
    struct Run { QElapsedTimer clock; qint64 last = -1; int frames = 0; double first = 0, sum = 0, worst = 0; };
    auto run = std::make_shared<Run>();
    const QString name = window->title();
    auto *flush = new QTimer(window);
    flush->setSingleShot(true);
    flush->setInterval(300);
    connect(flush, &QTimer::timeout, this, [run, name] {
        if (run->frames > 1)
            qInfo().noquote() << QStringLiteral("%1 : première image %2 ms, %3 images, moyenne %4 ms, pire %5 ms")
                                     .arg(name).arg(run->first, 0, 'f', 1).arg(run->frames)
                                     .arg(run->sum / (run->frames - 1), 0, 'f', 2).arg(run->worst, 0, 'f', 2);
        *run = Run{};
    });
    connect(window, &QWindow::visibleChanged, this, [run](bool visible) {
        if (visible) {
            *run = Run{};
            run->clock.start();
        }
    });
    connect(window, &QQuickWindow::frameSwapped, this, [run, flush] {
        if (!run->clock.isValid())
            return;
        const qint64 now = run->clock.nsecsElapsed();
        if (run->last < 0) {
            run->first = now / 1e6;
        } else {
            const double ms = (now - run->last) / 1e6;
            run->sum += ms;
            run->worst = std::max(run->worst, ms);
        }
        run->last = now;
        ++run->frames;
        QMetaObject::invokeMethod(flush, qOverload<>(&QTimer::start), Qt::QueuedConnection);
    }, Qt::DirectConnection);
}

bool FrameService::cursorInside(QQuickWindow *window) const
{
    HWND hwnd = window ? reinterpret_cast<HWND>(window->winId()) : nullptr;
    POINT p{};
    RECT r{};
    return hwnd && IsWindowVisible(hwnd) && GetCursorPos(&p) && GetWindowRect(hwnd, &r) && PtInRect(&r, p);
}

void FrameService::toggle(const QString &panel)
{
    QScreen *screen = QGuiApplication::screenAt(QCursor::pos());
    if (!screen)
        screen = QGuiApplication::primaryScreen();
    if (screen)
        emit toggleRequested(panel, screen->geometry().x(), screen->geometry().y());
}

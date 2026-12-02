#include "tiler.h"
#include "springs.h"
#include "tiling.h"

#include <QPointer>

#include <windows.h>
#include <dwmapi.h>
#include <shellscalingapi.h>

#include <algorithm>
#include <cmath>

namespace azuria {

namespace {

constexpr int kOuterGap = 10;   // contre le cadre (pixels logiques)
constexpr int kInnerGap = 10;   // entre deux fenêtres
constexpr int kDwellMs = 100;   // arrêt du curseur avant que le focus suive (traverser une fenêtre ne l'active pas)

QPointer<Tiler> g_tiler; // les WinEvents arrivent par une fonction libre

void CALLBACK onWinEvent(HWINEVENTHOOK, DWORD event, HWND hwnd, LONG idObject, LONG idChild, DWORD, DWORD)
{
    if (g_tiler)
        g_tiler->onEvent(event, reinterpret_cast<quintptr>(hwnd), idObject, idChild);
}

HWND hw(quintptr h)
{
    return reinterpret_cast<HWND>(h);
}

QRect toRect(const RECT &r)
{
    return QRect(QPoint(r.left, r.top), QPoint(r.right - 1, r.bottom - 1));
}

quintptr monitorOf(quintptr h)
{
    return reinterpret_cast<quintptr>(MonitorFromWindow(hw(h), MONITOR_DEFAULTTONEAREST));
}

bool monitorInfo(quintptr monitor, QRect *bounds, QRect *work)
{
    MONITORINFO mi{};
    mi.cbSize = sizeof(mi);
    if (!GetMonitorInfoW(reinterpret_cast<HMONITOR>(monitor), &mi))
        return false;
    if (bounds)
        *bounds = toRect(mi.rcMonitor);
    if (work)
        *work = toRect(mi.rcWork);
    return true;
}

int scaled(quintptr monitor, int logical)
{
    UINT dx = 96, dy = 96;
    if (FAILED(GetDpiForMonitor(reinterpret_cast<HMONITOR>(monitor), MDT_EFFECTIVE_DPI, &dx, &dy)))
        dx = 96;
    return int(std::lround(logical * dx / 96.0));
}

QString classOf(quintptr h)
{
    wchar_t name[64] = {};
    GetClassNameW(hw(h), name, 64);
    return QString::fromWCharArray(name);
}

// Mêmes règles que la barre des tâches : visible, avec un titre, pas masquée (« cloaked »), sans propriétaire ou
// marquée « appli », pas une palette d'outils ; jamais les fenêtres d'Azuria.
bool isAppWindow(quintptr h)
{
    HWND w = hw(h);
    if (!IsWindowVisible(w) || GetWindowTextLengthW(w) == 0)
        return false;
    const LONG_PTR ex = GetWindowLongPtrW(w, GWL_EXSTYLE);
    const bool appWindow = ex & WS_EX_APPWINDOW;
    if (!appWindow && (ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)))
        return false;
    if (!appWindow && GetWindow(w, GW_OWNER))
        return false;
    int cloaked = 0;
    if (SUCCEEDED(DwmGetWindowAttribute(w, DWMWA_CLOAKED, &cloaked, sizeof(cloaked))) && cloaked)
        return false;
    DWORD pid = 0;
    GetWindowThreadProcessId(w, &pid);
    return pid != GetCurrentProcessId();
}

// La fenêtre couvre tout son écran (vidéo, jeu, navigateur en plein écran).
bool isFullScreen(quintptr h)
{
    RECT r{};
    QRect bounds;
    return GetWindowRect(hw(h), &r) && monitorInfo(monitorOf(h), &bounds, nullptr)
           && game::coversMonitor(toRect(r), bounds);
}

// Rectangle visible de la fenêtre (sans la bordure invisible de Windows 11).
std::optional<QRect> visibleRect(quintptr h)
{
    RECT r{};
    if (SUCCEEDED(DwmGetWindowAttribute(hw(h), DWMWA_EXTENDED_FRAME_BOUNDS, &r, sizeof(r))))
        return toRect(r);
    if (GetWindowRect(hw(h), &r))
        return toRect(r);
    return std::nullopt;
}

// Place la partie visible de la fenêtre sur le rectangle, en compensant la bordure invisible de Windows 11.
void place(quintptr h, const QRect &r)
{
    RECT wr{}, fr{};
    if (!GetWindowRect(hw(h), &wr))
        return;
    int l = 0, t = 0, ri = 0, b = 0;
    if (SUCCEEDED(DwmGetWindowAttribute(hw(h), DWMWA_EXTENDED_FRAME_BOUNDS, &fr, sizeof(fr)))) {
        l = fr.left - wr.left;
        t = fr.top - wr.top;
        ri = wr.right - fr.right;
        b = wr.bottom - fr.bottom;
    }
    const int x = r.x() - l, y = r.y() - t, w = r.width() + l + ri, hh = r.height() + t + b;
    if (wr.left == x && wr.top == y && wr.right - wr.left == w && wr.bottom - wr.top == hh)
        return;
    SetWindowPos(hw(h), nullptr, x, y, w, hh, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
}

// Coins ronds pour une fenêtre pavée qui laisse Windows choisir : sans demande explicite, Windows 11 les rend
// parfois carrés (après un plein écran). Une appli qui a choisi ses coins garde son choix.
void roundCorners(quintptr h)
{
    DWM_WINDOW_CORNER_PREFERENCE pref = DWMWCP_DEFAULT;
    if (FAILED(DwmGetWindowAttribute(hw(h), DWMWA_WINDOW_CORNER_PREFERENCE, &pref, sizeof(pref)))
        || pref != DWMWCP_DEFAULT)
        return;
    const DWM_WINDOW_CORNER_PREFERENCE r = DWMWCP_ROUND;
    DwmSetWindowAttribute(hw(h), DWMWA_WINDOW_CORNER_PREFERENCE, &r, sizeof(r));
}

void setBorder(quintptr h, COLORREF color)
{
    DwmSetWindowAttribute(hw(h), DWMWA_BORDER_COLOR, &color, sizeof(color));
}

int lerp(int a, int b, double t)
{
    return int(std::lround(a + (b - a) * t));
}

} // namespace

Tiler::Tiler(Config *config, GameGuard *game, QObject *parent) : QObject(parent), m_config(config), m_game(game)
{
    g_tiler = this;
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(80);
    connect(&m_debounce, &QTimer::timeout, this, &Tiler::reconcile);
    m_settle.setSingleShot(true);
    m_settle.setInterval(600);
    connect(&m_settle, &QTimer::timeout, this, [this] {
        apply();
        m_fresh.clear();
    });
    m_fit.setSingleShot(true);
    m_fit.setInterval(300);
    connect(&m_fit, &QTimer::timeout, this, [this] {
        m_fitting = true;
        apply();
        m_fitting = false;
    });
    m_dwell.setSingleShot(true);
    m_dwell.setInterval(kDwellMs);
    connect(&m_dwell, &QTimer::timeout, this, &Tiler::followMouse);

    int arranging = 0;
    m_snapWasOn = SystemParametersInfoW(SPI_GETWINARRANGING, 0, &arranging, 0) && arranging;

    readConfig();
    connect(m_config, &Config::changed, this, &Tiler::readConfig);
    connect(m_game, &GameGuard::changed, this, [this] {
        const bool suspended = m_game->gameActive() || m_game->fullscreen();
        if (suspended == m_suspended)
            return;
        m_suspended = suspended;
        updateHooks();
        if (suspended) {
            focus(0); // pendant un jeu, plus de contour non plus
        } else {
            focus(reinterpret_cast<quintptr>(GetForegroundWindow()));
            schedule();
        }
    });
    m_suspended = m_game->gameActive() || m_game->fullscreen();
    updateHooks();
    focus(reinterpret_cast<quintptr>(GetForegroundWindow()));
}

Tiler::~Tiler()
{
    stopTicker();
    focus(0);
    m_standIns.releaseAll();
    for (void *h : std::as_const(m_hooks))
        UnhookWinEvent(static_cast<HWINEVENTHOOK>(h));
    if (m_cursorHook)
        UnhookWinEvent(static_cast<HWINEVENTHOOK>(m_cursorHook));
    updateSnap(false);
    g_tiler = nullptr;
}

void Tiler::readConfig()
{
    const bool tiling = m_config->value(QStringLiteral("tiling.enabled")).toBool();
    const bool follows = m_config->value(QStringLiteral("tiling.focusFollowsMouse")).toBool();
    const bool tilingWas = m_tiling;
    m_tiling = tiling;
    m_focusFollows = follows;
    updateSnap(tiling);
    updateHooks();
    // Pavage remis en marche : toutes les fenêtres ouvertes le rejoignent (coupé, il laisse chacune où elle est).
    if (tiling && (!tilingWas || m_order.isEmpty())) {
        EnumWindows([](HWND h, LPARAM self) -> BOOL {
            reinterpret_cast<Tiler *>(self)->m_candidates.insert(reinterpret_cast<quintptr>(h));
            return TRUE;
        }, reinterpret_cast<LPARAM>(this));
        schedule();
    }
}

// Snap de Windows coupé pour la session seulement (sans SPIF_UPDATEINIFILE : rien n'est écrit dans le profil, une
// fermeture de session le remet même si le shell s'arrête mal). Pavage coupé : Snap revient à Windows.
void Tiler::updateSnap(bool tiling)
{
    if (!m_snapWasOn || m_snapOff == tiling)
        return;
    SystemParametersInfoW(SPI_SETWINARRANGING, tiling ? FALSE : TRUE, nullptr, SPIF_SENDCHANGE);
    m_snapOff = tiling;
}

// Crochets posés seulement quand ils servent, et retirés devant un jeu.
void Tiler::updateHooks()
{
    const DWORD flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    // Le contour de la fenêtre active vit même sans pavage : les crochets suivent « pas de jeu ».
    const bool want = !m_suspended;
    if (want && m_hooks.isEmpty()) {
        static const DWORD ranges[][2] = {
            {EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND},
            {EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND},
            {EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND},
            {EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE},
            {EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE},
            {EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED},
        };
        for (const auto &r : ranges)
            if (HWINEVENTHOOK h = SetWinEventHook(r[0], r[1], nullptr, onWinEvent, 0, 0, flags))
                m_hooks.append(h);
    } else if (!want && !m_hooks.isEmpty()) {
        for (void *h : std::as_const(m_hooks))
            UnhookWinEvent(static_cast<HWINEVENTHOOK>(h));
        m_hooks.clear();
    }
    // Focus qui suit la souris : les déplacements du curseur (EVENT_OBJECT_LOCATIONCHANGE, OBJID_CURSOR) remplacent
    // le minuteur à 50 ms du premier Azuria. Rien n'arrive quand la souris ne bouge pas.
    const bool wantCursor = want && m_focusFollows;
    if (wantCursor && !m_cursorHook) {
        m_cursorHook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, nullptr, onWinEvent,
                                       0, 0, WINEVENT_OUTOFCONTEXT);
    } else if (!wantCursor && m_cursorHook) {
        UnhookWinEvent(static_cast<HWINEVENTHOOK>(m_cursorHook));
        m_cursorHook = nullptr;
        m_dwell.stop();
    }
}

void Tiler::setBorderColor(const QColor &color)
{
    m_border = color;
    if (m_focused && IsWindow(hw(m_focused)))
        setBorder(m_focused, RGB(color.red(), color.green(), color.blue()));
}

void Tiler::relayout()
{
    schedule();
}

void Tiler::schedule()
{
    m_debounce.start();
}

void Tiler::onEvent(quint32 event, quintptr hwnd, long idObject, long idChild)
{
    if (event == EVENT_OBJECT_LOCATIONCHANGE) {
        if (idObject == OBJID_CURSOR)
            m_dwell.start(); // le curseur bouge : on attend qu'il se pose
        return;
    }
    if (idObject != OBJID_WINDOW || idChild != CHILDID_SELF || !hwnd)
        return;
    switch (event) {
    case EVENT_OBJECT_SHOW:
    case EVENT_OBJECT_UNCLOAKED:
    case EVENT_SYSTEM_MINIMIZEEND:
    case EVENT_OBJECT_NAMECHANGE: // une fenêtre sans titre n'est pas encore une appli : elle peut le devenir
        if (m_order.contains(hwnd)) {
            if (event == EVENT_OBJECT_NAMECHANGE)
                return;
        } else {
            m_candidates.insert(hwnd);
        }
        break;
    case EVENT_SYSTEM_FOREGROUND:
        focus(hwnd); // contour tout de suite
        return;
    case EVENT_SYSTEM_MOVESIZESTART:
        // Seule sur son écran, une fenêtre pavée n'a rien à réordonner : le glissé est annulé d'emblée (message
        // standard, la boucle de déplacement de Windows s'arrête).
        if (!m_suspended && m_tiling && m_order.contains(hwnd) && !shared(hwnd))
            PostMessageW(hw(hwnd), WM_CANCELMODE, 0, 0);
        return;
    case EVENT_SYSTEM_MOVESIZEEND:
        m_dragged = hwnd;
        break;
    default:
        break;
    }
    schedule();
}

void Tiler::reconcile()
{
    if (m_suspended || !m_tiling) {
        m_candidates.clear();
        return;
    }
    // Fenêtres disparues.
    const QList<quintptr> order = m_order;
    for (quintptr h : order)
        if (!IsWindow(hw(h)))
            forget(h);

    // Nouvelles fenêtres pavables.
    bool added = false;
    for (quintptr h : std::as_const(m_candidates)) {
        if (m_order.contains(h) || !tileable(h, true, false))
            continue;
        m_order.append(h);
        m_monitorOf.insert(h, monitorOf(h));
        m_fresh.insert(h);
        added = true;
    }
    m_candidates.clear();

    if (m_dragged) {
        dropped(m_dragged);
        m_dragged = 0;
    }
    apply();
    if (added)
        m_settle.start();
}

void Tiler::forget(quintptr h)
{
    m_order.removeAll(h);
    m_monitorOf.remove(h);
    m_tiles.remove(h);
    m_floor.remove(h);
    m_fresh.remove(h);
    m_full.remove(h);
    m_floating.remove(h);
    m_standIns.release(h);
    if (m_focused == h)
        m_focused = 0;
}

// Fenêtres pavées sur un écran (même règle que le placement).
QList<quintptr> Tiler::tiledOn(quintptr monitor) const
{
    QList<quintptr> out;
    for (quintptr h : m_order)
        if (m_monitorOf.value(h) == monitor && tileable(h, m_fresh.contains(h), true))
            out.append(h);
    return out;
}

bool Tiler::shared(quintptr h) const
{
    const auto on = tiledOn(m_monitorOf.value(h));
    return std::any_of(on.begin(), on.end(), [h](quintptr o) { return o != h; });
}

// Fin d'un glissé : lâchée sur une autre fenêtre du même écran, elle échange sa place avec elle. Partout ailleurs
// (vide, autre écran), le pavage la remet à sa place.
void Tiler::dropped(quintptr h)
{
    const qsizetype i = m_order.indexOf(h);
    if (i < 0)
        return;
    if (m_floating.contains(h))
        return; // flottante : elle reste où on la lâche
    POINT p{};
    GetCursorPos(&p);
    for (quintptr o : tiledOn(m_monitorOf.value(h))) {
        if (o != h && !m_floating.contains(o) && m_tiles.value(o).contains(QPoint(p.x, p.y))) {
            m_order.swapItemsAt(i, m_order.indexOf(o));
            return;
        }
    }
}

void Tiler::apply()
{
    if (m_suspended || !m_tiling)
        return;
    QList<Move> moves;
    QSet<quintptr> monitors;
    for (quintptr h : std::as_const(m_order))
        monitors.insert(m_monitorOf.value(h));
    for (quintptr monitor : std::as_const(monitors)) {
        const QList<quintptr> windows = tiledOn(monitor);
        QRect work;
        if (windows.isEmpty() || !monitorInfo(monitor, nullptr, &work))
            continue;
        const int outer = scaled(monitor, kOuterGap), inner = scaled(monitor, kInnerGap);
        const QRect area = work.adjusted(outer, outer, -outer, -outer);
        // Passe de vérification : plus grande que sa place, l'appli impose sa taille minimale. On la retient, et le
        // partage de l'écran en tient compte (la voisine cède la place).
        if (m_fitting) {
            for (quintptr h : windows) {
                const auto seen = visibleRect(h);
                const QRect given = m_tiles.value(h);
                if (m_standIns.holds(h) || isFullScreen(h) || given.isEmpty() || !seen)
                    continue;
                if (seen->width() > given.width() || seen->height() > given.height()) {
                    const QSize old = m_floor.value(h);
                    m_floor.insert(h, QSize(std::max(seen->width(), old.width()),
                                            std::max(seen->height(), old.height())));
                }
            }
        }
        QList<QSize> allFloors;
        for (quintptr h : windows)
            allFloors.append(m_floor.value(h));
        // Trop grande pour sa case : flottante, centrée à sa taille minimale quand elle le devient, puis laissée là
        // où on la pose. Les autres se partagent toute la zone.
        const QList<bool> floats = tiling::floating(area, allFloors, inner);
        QList<quintptr> tiled;
        QList<QSize> floors;
        for (qsizetype k = 0; k < windows.size(); ++k) {
            const quintptr h = windows[k];
            if (!floats[k]) {
                m_floating.remove(h);
                tiled.append(h);
                floors.append(allFloors[k]);
                continue;
            }
            if (m_floating.contains(h))
                continue;
            m_floating.insert(h);
            const QRect to = tiling::centered(area, allFloors[k]);
            m_tiles.insert(h, to);
            const auto from = m_standIns.shown(h) ? m_standIns.shown(h) : visibleRect(h);
            if (from && !isFullScreen(h))
                moves.append(Move{h, *from, to});
        }
        const QList<QRect> rects = tiling::dwindle(area, floors, inner);
        for (qsizetype k = 0; k < tiled.size(); ++k) {
            const quintptr h = tiled[k];
            m_tiles.insert(h, rects[k]);
            // En plein écran : sa case lui reste, mais on ne la déplace pas (elle y revient seule).
            if (isFullScreen(h)) {
                m_full.insert(h);
                continue;
            }
            m_full.remove(h);
            roundCorners(h);
            if (IsZoomed(hw(h)))
                ShowWindow(hw(h), SW_RESTORE);
            // En pleine animation, la fenêtre est là où sa doublure la montre.
            const auto from = m_standIns.shown(h) ? m_standIns.shown(h) : visibleRect(h);
            if (!from)
                continue;
            const QRect to = m_floor.contains(h) ? tiling::fit(rects[k], m_floor.value(h), area) : rects[k];
            if (*from != to || m_standIns.holds(h))
                moves.append(Move{h, *from, to});
        }
    }
    // Doublure d'une fenêtre qui n'est plus pavée (réduite, agrandie à la main…) : la vraie se montre.
    const QList<quintptr> order = m_order;
    for (quintptr h : order) {
        if (!m_standIns.holds(h))
            continue;
        if (std::none_of(moves.begin(), moves.end(), [h](const Move &m) { return m.h == h; }))
            m_standIns.release(h);
    }
    if (!moves.isEmpty())
        animate(moves);
}

// Les fenêtres glissent vers leur nouvelle place, toutes ensemble, cadencées par DWM. Un nouveau pavage en cours de
// route reprend depuis la position atteinte. Ce sont leurs doublures qui bougent : la vraie fenêtre ne change de
// taille qu'une fois, cachée sous sa doublure (à la fin si elle grandit, dès le début si elle rétrécit). Elle ne
// quitte jamais l'écran : un navigateur mis hors de l'écran se croit caché et cesse d'afficher sa page. Ni l'un ni
// l'autre (elle se déplace), ou doublure refusée par DWM : la fenêtre s'anime elle-même.
void Tiler::animate(const QList<Move> &moves)
{
    m_moves = moves;
    m_doubled.clear();
    for (const Move &m : moves) {
        const bool grows = m.to.contains(m.from), shrinks = m.from.contains(m.to);
        QRect bounds;
        if (!(grows || shrinks) || !monitorInfo(m_monitorOf.value(m.h), &bounds, nullptr)
            || !m_standIns.hold(m.h, bounds, m.from)) {
            m_standIns.release(m.h);
            continue;
        }
        m_doubled.insert(m.h);
        // Elle rétrécit : chaque étape de la doublure contient la place finale, qui reste couverte.
        if (!grows)
            place(m.h, m.to);
    }
    const double scale = qBound(0.0, m_config->value(QStringLiteral("appearance.anim.scale")).toDouble(), 4.0);
    m_easing = springs::curve(QStringLiteral("spatialDefault"));
    m_duration = int(springs::durationMs(QStringLiteral("spatialDefault")) * scale);
    m_tail = 0;
    m_clock.start();
    if (m_duration <= 0) {
        for (const Move &m : std::as_const(m_moves))
            place(m.h, m.to);
        finishAnimation();
        return;
    }
    startTicker();
}

// Une image de l'animation (réveil par le fil de DwmFlush).
void Tiler::step()
{
    m_tickQueued = false;
    if (m_moves.isEmpty()) {
        stopTicker();
        return;
    }
    const qint64 elapsed = m_clock.elapsed();
    if (elapsed < m_duration) {
        const double e = m_easing.valueForProgress(double(elapsed) / m_duration);
        for (const Move &m : std::as_const(m_moves)) {
            const QRect r(QPoint(lerp(m.from.left(), m.to.left(), e), lerp(m.from.top(), m.to.top(), e)),
                          QPoint(lerp(m.from.right(), m.to.right(), e), lerp(m.from.bottom(), m.to.bottom(), e)));
            if (m_doubled.contains(m.h))
                m_standIns.show(m.h, r);
            else
                place(m.h, r);
        }
        return;
    }
    if (m_tail == 0) {
        for (const Move &m : std::as_const(m_moves)) {
            if (m_doubled.contains(m.h))
                m_standIns.show(m.h, m.to);
            place(m.h, m.to);
        }
    }
    // La vraie fenêtre est à sa place : quelques images pour se redessiner à sa nouvelle taille, sous sa doublure.
    if (++m_tail < 4 && !m_doubled.isEmpty())
        return;
    finishAnimation();
}

void Tiler::finishAnimation()
{
    stopTicker();
    for (quintptr h : std::as_const(m_doubled))
        m_standIns.release(h);
    m_doubled.clear();
    m_moves.clear();
    if (!m_fitting)
        m_fit.start(); // chacune a-t-elle accepté sa place ?
}

void Tiler::startTicker()
{
    if (m_ticking)
        return;
    if (m_ticker.joinable())
        m_ticker.join();
    m_ticking = true;
    m_ticker = std::thread([this] {
        while (m_ticking) {
            DwmFlush(); // attend la prochaine composition de DWM : une image par rafraîchissement de l'écran
            if (!m_tickQueued.exchange(true))
                QMetaObject::invokeMethod(this, &Tiler::step, Qt::QueuedConnection);
        }
    });
}

void Tiler::stopTicker()
{
    m_ticking = false;
    if (m_ticker.joinable() && m_ticker.get_id() != std::this_thread::get_id())
        m_ticker.join();
}

// La fenêtre d'appli sous le curseur prend le focus, une fois le curseur posé. Garde-fous : jamais pendant un jeu,
// jamais en prenant le focus à un jeu (même fenêtré), jamais bouton de souris enfoncé, jamais quand le premier plan
// est un menu ou une fenêtre d'Azuria (le lanceur où l'on tape).
void Tiler::followMouse()
{
    if (m_suspended || !m_focusFollows)
        return;
    if (GetAsyncKeyState(VK_LBUTTON) < 0 || GetAsyncKeyState(VK_RBUTTON) < 0 || GetAsyncKeyState(VK_MBUTTON) < 0)
        return;
    POINT p{};
    GetCursorPos(&p);
    HWND under = WindowFromPoint(p);
    if (under)
        under = GetAncestor(under, GA_ROOT);
    const quintptr u = reinterpret_cast<quintptr>(under);
    if (!u)
        return;

    HWND fg = GetForegroundWindow();
    const quintptr f = reinterpret_cast<quintptr>(fg);
    if (under == fg || !isAppWindow(u) || isGame(u))
        return;
    static const QStringList desktop = {QStringLiteral("Progman"), QStringLiteral("WorkerW")};
    if (fg && !isAppWindow(f) && !desktop.contains(classOf(f)))
        return;
    if (fg && isGame(f))
        return;
    if (SetForegroundWindow(under) && GetForegroundWindow() == under)
        return;
    // Windows refuse le premier plan à un processus qui n'a pas reçu la dernière entrée de l'utilisateur. Une
    // entrée de souris vide (aucun déplacement, aucun bouton) lève ce verrou (méthode de PowerToys). Jamais pendant
    // un jeu (vérifié plus haut).
    INPUT none{};
    none.type = INPUT_MOUSE;
    SendInput(1, &none, sizeof(none));
    if (!SetForegroundWindow(under) || GetForegroundWindow() != under)
        SwitchToThisWindow(under, TRUE);
}

// La fenêtre d'appli au premier plan prend un contour de la couleur `primary` ; la précédente retrouve celui de
// Windows. Couleur de bordure de DWM : anti-aliasée, suit les coins, rien n'est dessiné par-dessus. Jamais sur un jeu.
void Tiler::focus(quintptr h)
{
    if (h && (m_suspended || !isAppWindow(h) || isGame(h)))
        h = 0;
    if (h == m_focused)
        return;
    if (m_focused && IsWindow(hw(m_focused)))
        setBorder(m_focused, DWMWA_COLOR_DEFAULT);
    m_focused = h;
    if (h && m_border.isValid())
        setBorder(h, RGB(m_border.red(), m_border.green(), m_border.blue()));
}

// Une fenêtre déjà pavée qui passe en plein écran (vidéo) garde sa place ; une fenêtre qui arrive en plein écran (un
// jeu) n'entre jamais dans le pavage.
bool Tiler::tileable(quintptr h, bool allowZoomed, bool allowFull) const
{
    HWND w = hw(h);
    if (!IsWindow(w) || !isAppWindow(h) || IsIconic(w))
        return false;
    if (IsZoomed(w) && !allowZoomed)
        return false;
    const LONG_PTR style = GetWindowLongPtrW(w, GWL_STYLE), ex = GetWindowLongPtrW(w, GWL_EXSTYLE);
    if (!(style & WS_THICKFRAME) || !(style & WS_MAXIMIZEBOX))
        return false;
    if (ex & (WS_EX_TOPMOST | WS_EX_DLGMODALFRAME))
        return false;
    if (GetWindow(w, GW_OWNER))
        return false;
    if (!allowFull && isFullScreen(h))
        return false;
    return !isGame(h);
}

// Chemin d'exe dans un dossier de jeux (GameGuard) ; chemin illisible (processus protégé) : dans le doute, on n'y
// touche pas.
bool Tiler::isGame(quintptr h) const
{
    DWORD pid = 0;
    GetWindowThreadProcessId(hw(h), &pid);
    if (auto it = m_gamePid.constFind(pid); it != m_gamePid.constEnd())
        return *it;
    bool game = true;
    if (HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid)) {
        wchar_t buffer[MAX_PATH * 2];
        DWORD size = DWORD(std::size(buffer));
        if (QueryFullProcessImageNameW(process, 0, buffer, &size))
            game = game::isGamePath(QString::fromWCharArray(buffer, int(size)));
        CloseHandle(process);
    }
    if (m_gamePid.size() > 512)
        m_gamePid.clear();
    m_gamePid.insert(pid, game);
    return game;
}

} // namespace azuria

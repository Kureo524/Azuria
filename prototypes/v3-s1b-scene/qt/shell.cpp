#include "shell.h"

#include <QCoreApplication>
#include <QCursor>
#include <QFile>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegion>
#include <QTimer>
#include <QUrl>

#include <psapi.h>

#include <algorithm>
#include <cmath>

static constexpr int kHotkeyId = 0x5331;

Shell::Shell(const std::vector<MonitorInfo> &monitors, bool translucent, QObject *parent)
    : QObject(parent), m_monitors(monitors), m_translucent(translucent)
{
    m_clock.start();
    // Ctrl+Alt+Espace : le processus qui reçoit le raccourci a le droit de passer au premier plan.
    if (!RegisterHotKey(nullptr, kHotkeyId, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE))
        qWarning("raccourci Ctrl+Alt+Espace indisponible");
    QCoreApplication::instance()->installNativeEventFilter(this);
}

Shell::~Shell()
{
    UnregisterHotKey(nullptr, kHotkeyId);
}

QString Shell::iconBase() const
{
    return QUrl::fromLocalFile(QStringLiteral(SCENE_SHARED_DIR "/icons/")).toString();
}

bool Shell::nativeEventFilter(const QByteArray &, void *message, qintptr *)
{
    const MSG *msg = static_cast<MSG *>(message);
    if (msg->message == WM_HOTKEY && msg->wParam == kHotkeyId) {
        emit toggleRequested();
        return true;
    }
    return false;
}

void Shell::attach(QQuickWindow *launcher)
{
    m_launcher = launcher;
    // Horodatage de chaque image présentée par le fil de rendu (boucle « threaded »).
    connect(launcher, &QQuickWindow::frameSwapped, this, [this] {
        std::lock_guard lock(m_frameMutex);
        m_frames.push_back(nowMs());
    }, Qt::DirectConnection);
}

void Shell::setMask(QWindow *window, const QVariantList &rects)
{
    QRegion region;
    for (const QVariant &v : rects)
        region += v.toRectF().toAlignedRect();
    // Une région vide équivaut à « pas de masque » pour Qt : on cache alors la fenêtre ailleurs.
    window->setMask(region);
}

static const MonitorInfo *monitorAt(const std::vector<MonitorInfo> &mons, POINT p)
{
    for (const MonitorInfo &m : mons)
        if (PtInRect(&m.rect, p))
            return &m;
    return nullptr;
}

void Shell::placeLauncher(QWindow *window, qreal anchorX)
{
    POINT p{0, 0};
    if (!m_benchRunning)
        GetCursorPos(&p);
    const MonitorInfo *m = monitorAt(m_monitors, p);
    if (!m)
        m = monitorAt(m_monitors, POINT{0, 0});
    if (!m)
        return;
    m_refreshHz = m->refreshHz;
    const int w = int(std::lround(window->width() * m->scale));
    const int h = int(std::lround(window->height() * m->scale));
    const int x = m->rect.left + (m->rect.right - m->rect.left) / 2 - int(std::lround(anchorX * m->scale));
    const int y = m->rect.bottom - h;
    // Placement en pixels physiques : les coordonnées logiques de Qt sont fausses quand les écrans n'ont pas la même
    // échelle (leçon de la V2).
    if (!window->handle())
        window->create();
    SetWindowPos(reinterpret_cast<HWND>(window->winId()), HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
}

void Shell::activate(QWindow *window)
{
    window->requestActivate();
    SetForegroundWindow(reinterpret_cast<HWND>(window->winId()));
}

void Shell::orderByIndex(QQuickItem *rows)
{
    QList<QQuickItem *> items;
    for (QQuickItem *item : rows->childItems())
        if (item->property("index").isValid())
            items.append(item);
    std::sort(items.begin(), items.end(), [](QQuickItem *a, QQuickItem *b) { return a->property("index").toInt() < b->property("index").toInt(); });
    for (int i = 1; i < items.size(); ++i)
        items[i]->stackAfter(items[i - 1]);
}

// --- Banc ---------------------------------------------------------------------------------------------------------

void Shell::startBench(const QString &outputPath)
{
    m_benchPath = outputPath;
    m_benchRunning = true;
    emit benchRunningChanged();
    // Scénario de SCENE_REFERENCE.md §2 : 30 cycles.
    m_steps.push_back({2000, "mark:start"});
    for (int c = 0; c < 30; ++c) {
        m_steps.push_back({300, "open"});
        if (c % 2 == 0) {  // fermeture interrompue pendant l'ouverture, puis réouverture
            m_steps.push_back({120, "close"});
            m_steps.push_back({150, "open"});
        }
        m_steps.push_back({300, "type:r"});
        m_steps.push_back({150, "type:e"});
        m_steps.push_back({150, "type:a"});
        for (int i = 0; i < 3; ++i)
            m_steps.push_back({150, "down"});
        m_steps.push_back({200, "sat"});
        m_steps.push_back({100, "satclose"});  // interrompue
        m_steps.push_back({150, "sat"});
        m_steps.push_back({400, "esc"});
        m_steps.push_back({200, "clear"});
        m_steps.push_back({200, "close"});
    }
    m_steps.push_back({1000, "mark:idle-closed"});
    m_steps.push_back({120000, "mark:idle-closed-end"});
    m_steps.push_back({0, "open"});
    m_steps.push_back({1000, "mark:idle-open"});
    m_steps.push_back({60000, "mark:end"});
    QTimer::singleShot(0, this, [this] { runStep(0); });
}

void Shell::startPose(const QString &pose)
{
    m_benchRunning = true;  // placement sur l'écran principal, pas d'activation forcée
    emit benchRunningChanged();
    QStringList actions{"open"};
    if (pose == "search" || pose == "satellite")
        actions << "type:n" << "type:e";
    if (pose == "commands")
        actions << "type:>";
    if (pose == "satellite")
        actions << "down" << "sat";
    int delay = 400;
    for (const QString &a : actions) {
        QTimer::singleShot(delay, this, [this, a] { emit benchAction(a); });
        delay += 250;
    }
}

static double cpuMs()
{
    FILETIME a, b, k, u;
    if (!GetProcessTimes(GetCurrentProcess(), &a, &b, &k, &u))
        qFatal("GetProcessTimes");
    auto f = [](FILETIME t) { return (double(t.dwHighDateTime) * 4294967296.0 + t.dwLowDateTime) / 1e4; };
    return f(k) + f(u);
}

static QJsonObject memory()
{
    PROCESS_MEMORY_COUNTERS_EX pmc{};
    if (!GetProcessMemoryInfo(GetCurrentProcess(), reinterpret_cast<PROCESS_MEMORY_COUNTERS *>(&pmc), sizeof(pmc)))
        qFatal("GetProcessMemoryInfo");
    return {{"private_mib", pmc.PrivateUsage / 1048576.0}, {"working_set_mib", pmc.WorkingSetSize / 1048576.0}};
}

void Shell::runStep(int i)
{
    if (i >= int(m_steps.size())) {
        finishBench();
        return;
    }
    QTimer::singleShot(m_steps[i].delayMs, this, [this, i] {
        const QString a = m_steps[i].action;
        m_actions.push_back({a, nowMs()});
        if (a.startsWith("mark:")) {
            const QString name = a.mid(5);
            QJsonObject mark{{"cpu_ms", cpuMs()}, {"memory", memory()}};
            setProperty(("mark_" + name).toUtf8(), mark);
        } else {
            emit benchAction(a);
        }
        runStep(i + 1);
    });
}

static QJsonObject stats(std::vector<double> v, double budgetMs)
{
    if (v.empty())
        return {{"count", 0}};
    std::sort(v.begin(), v.end());
    auto q = [&](double p) { return v[size_t(std::lround((v.size() - 1) * p))]; };
    const auto late = std::count_if(v.begin(), v.end(), [&](double x) { return x > budgetMs * 1.5; });
    return {{"count", int(v.size())}, {"p50_ms", q(.5)}, {"p95_ms", q(.95)}, {"p99_ms", q(.99)},
            {"max_ms", v.back()}, {"over_1_5x_budget", int(late)}};
}

void Shell::finishBench()
{
    std::vector<double> frames;
    {
        std::lock_guard lock(m_frameMutex);
        frames = m_frames;
    }
    auto markT = [&](const QString &name) {
        for (const Action &a : m_actions)
            if (a.name == "mark:" + name)
                return a.t;
        return -1.0;
    };
    const double tStart = markT("start"), tIdleClosed = markT("idle-closed"), tIdleOpen = markT("idle-open"),
                 tEnd = markT("end");
    // Même définition que common/src/bench.rs : intervalles dont les deux images tombent dans les 400 ms qui suivent
    // la même action, sans seuil d'exclusion ; latence sans filtre, actions sans image en 1 s comptées à part.
    std::vector<double> acts;
    QJsonArray rawActions;
    for (const Action &a : m_actions) {
        rawActions.append(QJsonArray{a.name, a.t});
        if (!a.name.startsWith("mark:"))
            acts.push_back(a.t);
    }
    auto lastAction = [&](double t) {
        double last = -1;
        for (double a : acts)
            if (a <= t)
                last = a;
        return last;
    };
    std::vector<double> intervals;
    for (size_t k = 1; k < frames.size(); ++k) {
        if (frames[k - 1] < tStart || frames[k] > tIdleClosed)
            continue;
        const double a = lastAction(frames[k]);
        if (a >= 0 && frames[k - 1] >= a && frames[k] - a <= 400)
            intervals.push_back(frames[k] - frames[k - 1]);
    }
    std::vector<double> lat;
    int noFrame = 0;
    for (double a : acts) {
        auto it = std::upper_bound(frames.begin(), frames.end(), a);
        if (it != frames.end() && *it - a <= 1000)
            lat.push_back(*it - a);
        else
            ++noFrame;
    }
    QJsonArray rawFrames;
    for (double t : frames)
        rawFrames.append(t);
    auto countIn = [&](double a, double b) {
        return int(std::count_if(frames.begin(), frames.end(), [&](double t) { return t > a && t <= b; }));
    };
    const QJsonObject ms = property("mark_start").toJsonObject();
    const QJsonObject mc = property("mark_idle-closed").toJsonObject();
    const QJsonObject mce = property("mark_idle-closed-end").toJsonObject();
    const QJsonObject mo = property("mark_idle-open").toJsonObject();
    const QJsonObject me = property("mark_end").toJsonObject();
    const double tIdleClosedEnd = markT("idle-closed-end");
    QJsonObject out{
        {"stack", "qt"},
        {"qt_version", qVersion()},
        {"translucent", m_translucent},
        {"refresh_hz", m_refreshHz},
        {"frames_total", int(frames.size())},
        {"frames_observable", true},
        {"cycles", QJsonObject{{"wall_ms", tIdleClosed - tStart},
                               {"cpu_ms", mc["cpu_ms"].toDouble() - ms["cpu_ms"].toDouble()}}},
        {"animation_intervals", stats(intervals, 1000.0 / m_refreshHz)},
        {"action_to_frame_latency", stats(lat, 1e9)},
        {"actions_without_frame_within_1s", noFrame},
        {"raw", QJsonObject{{"frames_ms", rawFrames}, {"actions", rawActions}}},
        {"idle_closed", QJsonObject{{"wall_ms", tIdleClosedEnd - tIdleClosed},
                                    {"frames", countIn(tIdleClosed, tIdleClosedEnd)},
                                    {"cpu_ms", mce["cpu_ms"].toDouble() - mc["cpu_ms"].toDouble()}}},
        {"idle_open", QJsonObject{{"wall_ms", tEnd - tIdleOpen}, {"frames", countIn(tIdleOpen, tEnd)},
                                  {"cpu_ms", me["cpu_ms"].toDouble() - mo["cpu_ms"].toDouble()}}},
        {"memory_idle_closed", mc["memory"]},
        {"memory_end", me["memory"]},
    };
    QFile f(m_benchPath);
    if (!f.open(QIODevice::WriteOnly))
        qFatal("impossible d'écrire %s", qPrintable(m_benchPath));
    f.write(QJsonDocument(out).toJson());
    f.close();
    QCoreApplication::quit();
}

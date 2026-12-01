#include "native.h"
#include "framesurface.h"
#include "frameshape.h"

#include <QCoreApplication>
#include <QDir>
#include <QPointer>
#include <QElapsedTimer>
#include <QQuickWindow>
#include <QScreen>
#include <qscreen_platform.h>
#include <QStandardPaths>
#include <QTimer>
#include <QUrl>
#include <QDebug>

#include <windows.h>
#include <psapi.h>
#include <shobjidl.h>

#include <string>
#include <memory>
#include <thread>

namespace {

HWND hwndOf(QQuickWindow *window)
{
    return window ? reinterpret_cast<HWND>(window->winId()) : nullptr;
}

// Pixels physiques de la fenêtre, à partir de pixels logiques QML.
int px(QQuickWindow *window, qreal v)
{
    return qRound(v * window->devicePixelRatio());
}

quint64 fileTimeToUs(const FILETIME &ft)
{
    ULARGE_INTEGER u;
    u.LowPart = ft.dwLowDateTime;
    u.HighPart = ft.dwHighDateTime;
    return u.QuadPart / 10;
}

} // namespace

Native::Native(QObject *parent) : QObject(parent)
{
    // Relevé de mesure du banc d'essai, une fois par seconde. Il ne change qu'une chaîne : il ne provoque un
    // rendu que si le tiroir qui l'affiche est ouvert.
    auto *timer = new QTimer(this);
    timer->setInterval(1000);
    connect(timer, &QTimer::timeout, this, &Native::refreshStats);
    timer->start();
    refreshStats();
}

void Native::releaseWhenHidden(QQuickWindow *window)
{
    window->setPersistentGraphics(false);
    window->setPersistentSceneGraph(false);
}

void Native::prepareOverlay(QQuickWindow *window)
{
    HWND hwnd = hwndOf(window);
    if (!hwnd)
        return;
    LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    ex |= WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    ex &= ~WS_EX_APPWINDOW;
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                 SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED);
}

void Native::setInputShape(QQuickWindow *window, const QVariantList &rects)
{
    HWND hwnd = hwndOf(window);
    if (!hwnd)
        return;
    HRGN shape = CreateRectRgn(0, 0, 0, 0);
    for (const QVariant &v : rects) {
        const QVariantMap m = v.toMap();
        const int x = px(window, m.value("x").toReal());
        const int y = px(window, m.value("y").toReal());
        const int w = px(window, m.value("width").toReal());
        const int h = px(window, m.value("height").toReal());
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

QString Native::attachToDesktop(QQuickWindow *window)
{
    HWND hwnd = hwndOf(window);
    HWND progman = FindWindowW(L"Progman", nullptr);
    if (!hwnd || !progman)
        return {};

    // Demande à l'Explorateur de créer le WorkerW qui porte le fond (message non documenté mais public,
    // utilisé par Lively et Wallpaper Engine ; il ne charge rien dans l'Explorateur).
    DWORD_PTR unused = 0;
    SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &unused);

    // Rectangle physique de l'écran, lu chez Windows : avec des écrans à échelles différentes, les coordonnées
    // logiques de Qt ne se convertissent pas simplement (deuxième écran mal placé, 1er déc. 2026).
    // Écran : son HMONITOR, donné par Qt (le nom n'est pas fiable : « Display » pour le deuxième écran).
    auto *ws = window->screen() ? window->screen()->nativeInterface<QNativeInterface::QWindowsScreen>() : nullptr;
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!ws || !GetMonitorInfoW(ws->handle(), &info))
        return {};
    struct { RECT rect; } find{info.rcMonitor};
    const int w = find.rect.right - find.rect.left;
    const int h = find.rect.bottom - find.rect.top;

    auto makeChild = [&](HWND parent) {
        LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        style = (style & ~(WS_POPUP | WS_CAPTION | WS_THICKFRAME)) | WS_CHILD;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex = (ex | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & ~WS_EX_APPWINDOW;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
        SetParent(hwnd, parent);
    };

    // Windows 11 24H2 et suivants : le WorkerW du fond est un enfant de Progman, sous SHELLDLL_DefView (les
    // icônes). On s'insère entre les deux.
    HWND defView = FindWindowExW(progman, nullptr, L"SHELLDLL_DefView", nullptr);
    HWND childWorker = FindWindowExW(progman, nullptr, L"WorkerW", nullptr);
    auto origin = [&](HWND parent) {
        POINT p{find.rect.left, find.rect.top};
        ScreenToClient(parent, &p);
        return p;
    };
    if (defView && childWorker) {
        makeChild(progman);
        const POINT p = origin(progman);
        SetWindowPos(hwnd, defView, p.x, p.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
        return QStringLiteral("Progman (24H2+), sous SHELLDLL_DefView");
    }

    // Ancienne structure : un WorkerW de premier niveau juste après celui qui contient SHELLDLL_DefView.
    HWND worker = nullptr;
    EnumWindows([](HWND top, LPARAM out) -> BOOL {
        if (FindWindowExW(top, nullptr, L"SHELLDLL_DefView", nullptr)) {
            *reinterpret_cast<HWND *>(out) = FindWindowExW(nullptr, top, L"WorkerW", nullptr);
            return FALSE;
        }
        return TRUE;
    }, reinterpret_cast<LPARAM>(&worker));
    if (worker) {
        makeChild(worker);
        const POINT p = origin(worker);
        SetWindowPos(hwnd, HWND_TOP, p.x, p.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
        return QStringLiteral("WorkerW de premier niveau");
    }
    return {};
}

QStringList Native::wallpapers() const
{
    const QString pictures = QStandardPaths::writableLocation(QStandardPaths::PicturesLocation);
    QStringList out;
    for (const QString &name : {QStringLiteral("Wallpapers"), QStringLiteral("Wallpaper")}) {
        QDir dir(pictures + u'/' + name);
        if (!dir.exists())
            continue;
        const auto files = dir.entryInfoList({"*.png", "*.jpg", "*.jpeg", "*.webp", "*.bmp"}, QDir::Files, QDir::Name);
        for (const auto &f : files)
            out << QUrl::fromLocalFile(f.absoluteFilePath()).toString();
        if (!out.isEmpty())
            break;
    }
    return out;
}

void Native::watchFrames(QQuickWindow *window)
{
    // Mesure de fluidité : intervalles entre images présentées. Une rafale (animation) se termine après 80 ms
    // sans image ; on écrit alors son nombre d'images, l'intervalle moyen et le pire.
    struct Burst { QElapsedTimer clock; qint64 last = -1; int frames = 0; double sum = 0, worst = 0; };
    auto burst = std::make_shared<Burst>();
    burst->clock.start();
    const QString name = window->title().isEmpty() ? window->screen()->name() : window->title();
    auto *flush = new QTimer(window);
    flush->setSingleShot(true);
    flush->setInterval(80); // plus court que le délai d'ouverture au survol (120 ms)
    connect(flush, &QTimer::timeout, this, [burst, name] {
        if (burst->frames >= 5)
            qInfo().noquote() << QStringLiteral("Rafale %1 : %2 images, moyenne %3 ms, pire %4 ms")
                                     .arg(name).arg(burst->frames).arg(burst->sum / (burst->frames - 1), 0, 'f', 2)
                                     .arg(burst->worst, 0, 'f', 2);
        burst->last = -1;
        burst->frames = 0;
        burst->sum = burst->worst = 0;
    });
    connect(window, &QQuickWindow::frameSwapped, this, [this, burst, flush] {
        ++m_frames;
        const qint64 now = burst->clock.nsecsElapsed();
        if (burst->last >= 0) {
            const double ms = (now - burst->last) / 1e6;
            burst->sum += ms;
            burst->worst = std::max(burst->worst, ms);
        }
        burst->last = now;
        ++burst->frames;
        QMetaObject::invokeMethod(flush, qOverload<>(&QTimer::start), Qt::QueuedConnection);
    }, Qt::DirectConnection);
}

void Native::refreshStats()
{
    PROCESS_MEMORY_COUNTERS_EX pmc{};
    pmc.cb = sizeof(pmc);
    GetProcessMemoryInfo(GetCurrentProcess(), reinterpret_cast<PROCESS_MEMORY_COUNTERS *>(&pmc), sizeof(pmc));

    FILETIME created, exited, kernel, user;
    GetProcessTimes(GetCurrentProcess(), &created, &exited, &kernel, &user);
    const quint64 cpu = fileTimeToUs(kernel) + fileTimeToUs(user);
    static QElapsedTimer wall;
    if (!wall.isValid())
        wall.start();
    const qint64 now = wall.nsecsElapsed() / 1000;
    double cpuPct = 0;
    if (m_lastWall > 0 && now > m_lastWall) {
        SYSTEM_INFO si;
        GetSystemInfo(&si);
        cpuPct = 100.0 * double(cpu - m_lastCpu) / double(now - m_lastWall) / si.dwNumberOfProcessors;
    }
    m_lastCpu = cpu;
    m_lastWall = now;

    m_stats = QStringLiteral("Mémoire privée %1 Mo · CPU %2 % · images rendues %3")
                  .arg(pmc.PrivateUsage / (1024.0 * 1024.0), 0, 'f', 1)
                  .arg(cpuPct, 0, 'f', 2)
                  .arg(m_frames);
    emit statsChanged();
}

void Native::showFrame(QQuickWindow *drawerWindow, const QColor &color, bool blur, qreal frame, qreal frameRadius)
{
    if (!drawerWindow || m_frameSurfaces.contains(drawerWindow))
        return;
    auto *surface = new FrameSurface(drawerWindow->screen(), color, blur, frame, frameRadius);
    surface->placeBelow(drawerWindow);
    m_frameSurfaces.insert(drawerWindow, FrameEntry{surface});
    connect(drawerWindow, &QObject::destroyed, this, [this, drawerWindow] {
        delete m_frameSurfaces.take(drawerWindow).surface;
    });
    // La forme du flou n'est appliquée qu'une fois l'image Qt correspondante présentée : appliquée tout de suite,
    // elle avait une image d'avance (bande floue visible au bord du tiroir pendant l'animation).
    connect(drawerWindow, &QQuickWindow::frameSwapped, this, [this, drawerWindow] {
        auto it = m_frameSurfaces.find(drawerWindow);
        if (it == m_frameSurfaces.end() || !it->pending)
            return;
        it->pending = false;
        it->surface->setBlurDrawer(it->x, it->w, it->shown, it->r);
    }, Qt::QueuedConnection);
}

void Native::updateFrameBlur(QQuickWindow *drawerWindow, qreal drawerX, qreal drawerWidth, qreal drawerShown,
                             qreal drawerRadius)
{
    auto it = m_frameSurfaces.find(drawerWindow);
    if (it == m_frameSurfaces.end())
        return;
    it->pending = true;
    it->x = drawerX;
    it->w = drawerWidth;
    it->shown = drawerShown;
    it->r = drawerRadius;
}

void Native::setSystemWallpaper(const QString &url)
{
    const std::wstring path = QDir::toNativeSeparators(QUrl(url).toLocalFile()).toStdWString();
    if (path.empty())
        return;
    // Fil à part : l'appel COM va jusqu'à l'Explorateur, qui décode et repeint son fond (invisible, sous le nôtre).
    QPointer<Native> self(this);
    std::thread([self, path, url] {
        auto done = [&] {
            QMetaObject::invokeMethod(QCoreApplication::instance(), [self, url] {
                if (self)
                    emit self->systemWallpaperApplied(url);
            }, Qt::QueuedConnection);
        };
        if (FAILED(CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED)))
            return;
        IDesktopWallpaper *dw = nullptr;
        if (SUCCEEDED(CoCreateInstance(__uuidof(DesktopWallpaper), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&dw)))) {
            // Déjà posé partout, avec le bon cadrage : rien à faire (évite à l'Explorateur de tout repeindre).
            bool same = true;
            UINT count = 0;
            dw->GetMonitorDevicePathCount(&count);
            for (UINT i = 0; i < count && same; ++i) {
                LPWSTR monitor = nullptr, current = nullptr;
                if (SUCCEEDED(dw->GetMonitorDevicePathAt(i, &monitor))
                    && SUCCEEDED(dw->GetWallpaper(monitor, &current)) && current)
                    same = _wcsicmp(current, path.c_str()) == 0;
                CoTaskMemFree(current);
                CoTaskMemFree(monitor);
            }
            DESKTOP_WALLPAPER_POSITION position = DWPOS_FILL;
            dw->GetPosition(&position);
            if (!same || position != DWPOS_FILL) {
                dw->SetPosition(DWPOS_FILL); // même cadrage que le nôtre (couvrir, centré)
                dw->SetWallpaper(nullptr, path.c_str());
            }
            dw->Release();
        }
        // Windows 11 garde un fond par bureau virtuel : on l'écrit pour chacun (relu par l'Explorateur).
        HKEY root = nullptr;
        const wchar_t *key = L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops";
        if (RegOpenKeyExW(HKEY_CURRENT_USER, key, 0, KEY_READ, &root) == ERROR_SUCCESS) {
            BYTE ids[16 * 64];
            DWORD size = sizeof(ids);
            if (RegQueryValueExW(root, L"VirtualDesktopIDs", nullptr, nullptr, ids, &size) == ERROR_SUCCESS) {
                for (DWORD i = 0; i + 16 <= size; i += 16) {
                    GUID id;
                    memcpy(&id, ids + i, 16);
                    wchar_t guid[64];
                    StringFromGUID2(id, guid, 64);
                    const std::wstring sub = std::wstring(L"Desktops\\") + guid;
                    HKEY desk = nullptr;
                    if (RegOpenKeyExW(root, sub.c_str(), 0, KEY_SET_VALUE, &desk) == ERROR_SUCCESS) {
                        RegSetValueExW(desk, L"Wallpaper", 0, REG_SZ, reinterpret_cast<const BYTE *>(path.c_str()),
                                       DWORD((path.size() + 1) * sizeof(wchar_t)));
                        RegCloseKey(desk);
                    }
                }
            }
            RegCloseKey(root);
        }
        CoUninitialize();
        done();
    }).detach();
}

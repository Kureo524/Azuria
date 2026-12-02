#include "native.h"
#include "framesurface.h"
#include "frameshape.h"

#include <QCoreApplication>
#include <QGuiApplication>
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
#include <objectarray.h>
#include <servprov.h>
#include <winstring.h>

#include <string>
#include <cmath>
#include <memory>
#include <thread>

namespace {

// Ressort amorti (masse 1) lâché à 0 et tiré vers 1 : position au temps t (s). Raideur k, amortissement relatif z.
double springAt(double k, double z, double t)
{
    const double w = std::sqrt(k);
    if (z >= 1.0)
        return 1.0 - std::exp(-w * t) * (1.0 + w * t);
    const double wd = w * std::sqrt(1.0 - z * z);
    return 1.0 - std::exp(-z * w * t) * (std::cos(wd * t) + z / std::sqrt(1.0 - z * z) * std::sin(wd * t));
}

// Durée (s) au bout de laquelle le ressort reste à moins de 0,1 % de sa cible.
double springSettle(double k, double z)
{
    const double w = std::sqrt(k);
    return std::log(1000.0) / (std::min(z, 1.0) * w) * 1.15;
}

struct SpringSpec { const char *name; double k, z; };
constexpr SpringSpec kSprings[] = {
    {"spatialFast", 1400, 0.9},  {"spatialDefault", 700, 0.9}, {"spatialSlow", 300, 0.9},
    {"effectsFast", 3800, 1.0},  {"effectsDefault", 1600, 1.0}, {"effectsSlow", 800, 1.0},
};

// QEasingCurve n'accepte qu'un pointeur de fonction : une fonction par ressort.
template <int I>
qreal springEasing(qreal progress)
{
    const SpringSpec &s = kSprings[I];
    return progress >= 1.0 ? 1.0 : springAt(s.k, s.z, progress * springSettle(s.k, s.z));
}
constexpr QEasingCurve::EasingFunction kSpringFns[] = {
    springEasing<0>, springEasing<1>, springEasing<2>, springEasing<3>, springEasing<4>, springEasing<5>,
};

int springIndex(const QString &name)
{
    for (int i = 0; i < 6; ++i)
        if (name == QLatin1StringView(kSprings[i].name))
            return i;
    return 1;
}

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

// --- Bureaux virtuels : le fond de TOUS les bureaux ------------------------------------------------------------
// IDesktopWallpaper (documenté) ne change que le bureau courant ; les autres gardent leur fond tant que
// l'Explorateur n'a pas redémarré, et c'est lui que Windows montre pendant Ctrl+Win+flèche. Le réglage « tous les
// bureaux » des Paramètres passe par IVirtualDesktopManagerInternal (service de l'Explorateur, non documenté) :
// un appel COM vers l'Explorateur, rien n'y est chargé. Identifiant et ordre des méthodes de Windows 11 24H2+,
// tels que publiés par le projet MIT MScholtes/VirtualDesktop. Si l'interface n'est pas trouvée (autre version de
// Windows), on s'en passe.
const CLSID kImmersiveShell = {0xC2F03A33, 0x21F5, 0x47FA, {0xB4, 0xBB, 0x15, 0x63, 0x62, 0xA2, 0xF2, 0x39}};
const GUID kSidVdmInternal = {0xC5E0CDCA, 0x7B6E, 0x41B2, {0x9F, 0xC4, 0xD9, 0x39, 0x75, 0xCC, 0x46, 0x7B}};
const IID kIidVdmInternal24H2 = {0x53F5CA0B, 0x158F, 0x4124, {0x90, 0x0C, 0x05, 0x71, 0x58, 0x06, 0x0B, 0x27}};
const IID kIidVirtualDesktop24H2 = {0x3F07F4BE, 0xB107, 0x441A, {0xAF, 0x0F, 0x39, 0xD8, 0x25, 0x29, 0x07, 0x2C}};
constexpr int kSlotGetDesktops = 7;                       // IVirtualDesktopManagerInternal
constexpr int kSlotUpdateWallpaperForAll = 18;
constexpr int kSlotGetWallpaperPath = 6;                  // IVirtualDesktop

IUnknown *virtualDesktopManagerInternal()
{
    IServiceProvider *shell = nullptr;
    if (FAILED(CoCreateInstance(kImmersiveShell, nullptr, CLSCTX_LOCAL_SERVER, IID_PPV_ARGS(&shell))))
        return nullptr;
    IUnknown *vdm = nullptr;
    if (FAILED(shell->QueryService(kSidVdmInternal, kIidVdmInternal24H2, reinterpret_cast<void **>(&vdm))))
        vdm = nullptr;
    shell->Release();
    return vdm;
}

template <typename Fn>
Fn slot(IUnknown *object, int index)
{
    return reinterpret_cast<Fn>((*reinterpret_cast<void ***>(object))[index]);
}

bool setWallpaperForAllDesktops(const std::wstring &path)
{
    IUnknown *vdm = virtualDesktopManagerInternal();
    if (!vdm)
        return false;
    HSTRING str = nullptr;
    HRESULT hr = WindowsCreateString(path.c_str(), UINT32(path.size()), &str);
    if (SUCCEEDED(hr)) {
        using Fn = HRESULT(STDMETHODCALLTYPE *)(IUnknown *, HSTRING);
        hr = slot<Fn>(vdm, kSlotUpdateWallpaperForAll)(vdm, str);
        WindowsDeleteString(str);
    }
    vdm->Release();
    return SUCCEEDED(hr);
}

// Le fond que l'Explorateur a en mémoire pour chaque bureau (pour vérifier, dans le journal).
QStringList desktopWallpapers()
{
    QStringList out;
    IUnknown *vdm = virtualDesktopManagerInternal();
    if (!vdm)
        return {QStringLiteral("(interface des bureaux virtuels introuvable)")};
    IObjectArray *desktops = nullptr;
    using GetDesktops = HRESULT(STDMETHODCALLTYPE *)(IUnknown *, IObjectArray **);
    if (SUCCEEDED(slot<GetDesktops>(vdm, kSlotGetDesktops)(vdm, &desktops)) && desktops) {
        UINT count = 0;
        desktops->GetCount(&count);
        for (UINT i = 0; i < count; ++i) {
            IUnknown *desktop = nullptr;
            if (FAILED(desktops->GetAt(i, kIidVirtualDesktop24H2, reinterpret_cast<void **>(&desktop))))
                continue;
            HSTRING path = nullptr;
            using GetPath = HRESULT(STDMETHODCALLTYPE *)(IUnknown *, HSTRING *);
            if (SUCCEEDED(slot<GetPath>(desktop, kSlotGetWallpaperPath)(desktop, &path))) {
                UINT32 len = 0;
                const wchar_t *raw = WindowsGetStringRawBuffer(path, &len);
                out << QString::fromWCharArray(raw, int(len));
                WindowsDeleteString(path);
            }
            desktop->Release();
        }
        desktops->Release();
    }
    vdm->Release();
    return out;
}

// Les écrans de Qt.application.screens sont des QQuickScreenInfo, pas des QScreen : on retrouve le QScreen par sa
// position logique (le nom n'est pas fiable, « Display » pour le deuxième écran).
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

QEasingCurve Native::spring(const QString &name) const
{
    QEasingCurve curve;
    curve.setCustomType(kSpringFns[springIndex(name)]);
    return curve;
}

int Native::springDuration(const QString &name) const
{
    const SpringSpec &s = kSprings[springIndex(name)];
    return int(std::lround(springSettle(s.k, s.z) * 1000.0));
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

QSize Native::screenPixelSize(QObject *screenInfo) const
{
    QScreen *screen = toScreen(screenInfo);
    auto *ws = screen ? screen->nativeInterface<QNativeInterface::QWindowsScreen>() : nullptr;
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!ws || !GetMonitorInfoW(ws->handle(), &info))
        return {};
    return QSize(info.rcMonitor.right - info.rcMonitor.left, info.rcMonitor.bottom - info.rcMonitor.top);
}

QString Native::attachToDesktop(QQuickWindow *window, QObject *screenInfo, bool full)
{
    QScreen *screen = toScreen(screenInfo);
    HWND hwnd = hwndOf(window);
    HWND progman = FindWindowW(L"Progman", nullptr);
    if (!hwnd || !progman)
        return {};

    // Rectangle physique de l'écran voulu, lu chez Windows. L'écran est passé explicitement : celui que Qt
    // associe à la fenêtre change dès qu'elle bouge (fond du deuxième écran retrouvé sur le premier, 2 déc. 2026).
    auto *ws = screen ? screen->nativeInterface<QNativeInterface::QWindowsScreen>() : nullptr;
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!ws || !GetMonitorInfoW(ws->handle(), &info))
        return {};
    const RECT rect = info.rcMonitor;

    // Le parent : WorkerW sous les icônes. Windows 11 24H2 et suivants : enfant de Progman, entre
    // SHELLDLL_DefView (les icônes) et le WorkerW du fond. Avant : un WorkerW de premier niveau.
    HWND defView = FindWindowExW(progman, nullptr, L"SHELLDLL_DefView", nullptr);
    HWND childWorker = FindWindowExW(progman, nullptr, L"WorkerW", nullptr);
    HWND parent = nullptr;
    HWND insertAfter = HWND_TOP;
    QString where;
    if (defView && childWorker) {
        parent = progman;
        insertAfter = defView;
        where = QStringLiteral("Progman (24H2+), sous SHELLDLL_DefView");
    } else {
        // Demande à l'Explorateur de créer le WorkerW (message public, utilisé par Lively et Wallpaper Engine ;
        // il ne charge rien dans l'Explorateur).
        DWORD_PTR unused = 0;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &unused);
        EnumWindows([](HWND top, LPARAM out) -> BOOL {
            if (FindWindowExW(top, nullptr, L"SHELLDLL_DefView", nullptr)) {
                *reinterpret_cast<HWND *>(out) = FindWindowExW(nullptr, top, L"WorkerW", nullptr);
                return FALSE;
            }
            return TRUE;
        }, reinterpret_cast<LPARAM>(&parent));
        where = QStringLiteral("WorkerW de premier niveau");
    }
    if (!parent)
        return {};

    if (GetParent(hwnd) != parent) {
        LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        style = (style & ~(WS_POPUP | WS_CAPTION | WS_THICKFRAME)) | WS_CHILD;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex = (ex | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & ~WS_EX_APPWINDOW;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
        SetParent(hwnd, parent);
    }

    // Plein écran pendant un fondu ; au repos, réduite à 1 pixel : sa chaîne d'échange ne pèse plus rien, et Qt
    // n'a jamais à la remontrer (c'est en la remontrant qu'il la replaçait à sa façon).
    POINT p{rect.left, rect.top};
    ScreenToClient(parent, &p);
    const int w = full ? rect.right - rect.left : 1;
    const int h = full ? rect.bottom - rect.top : 1;
    SetWindowPos(hwnd, insertAfter, p.x, p.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    return where;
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
        const bool all = setWallpaperForAllDesktops(path);
        const QStringList perDesktop = desktopWallpapers();
        QMetaObject::invokeMethod(QCoreApplication::instance(), [all, perDesktop] {
            qInfo().noquote() << (all ? "Fond posé pour tous les bureaux." : "Fond : interface « tous les bureaux » indisponible.")
                              << "Fonds par bureau :" << perDesktop.join(QStringLiteral(" | "));
        }, Qt::QueuedConnection);
        // Windows 11 garde aussi un fond par bureau virtuel : on l'écrit pour chacun (relu par l'Explorateur).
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

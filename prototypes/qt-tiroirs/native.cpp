#include "native.h"
#include "blursurface.h"
#include "frameshape.h"

#include <QDir>
#include <QElapsedTimer>
#include <QQuickWindow>
#include <QScreen>
#include <QStandardPaths>
#include <QTimer>
#include <QUrl>
#include <QDebug>

#include <windows.h>
#include <psapi.h>
#include <d3d11.h>
#include <d3d10misc.h>

#include <QQuickGraphicsDevice>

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

void Native::shareGraphicsDevice(QQuickWindow *window)
{
    static ID3D11Device *device = nullptr;
    static ID3D11DeviceContext *context = nullptr;
    if (qEnvironmentVariableIsSet("AZURIA_SANS_PARTAGE"))
        return;
    if (!device) {
        const D3D_FEATURE_LEVEL levels[] = {D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0};
        if (FAILED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                                     levels, 2, D3D11_SDK_VERSION, &device, nullptr, &context))) {
            qWarning("D3D11CreateDevice a échoué : chaque fenêtre garde son propre périphérique");
            return;
        }
        // Le contexte immédiat n'est pas sûr entre fils : on le protège (rendu en boucle « basic » de toute façon).
        ID3D10Multithread *mt = nullptr;
        if (SUCCEEDED(context->QueryInterface(__uuidof(ID3D10Multithread), reinterpret_cast<void **>(&mt)))) {
            mt->SetMultithreadProtected(TRUE);
            mt->Release();
        }
    }
    window->setGraphicsDevice(QQuickGraphicsDevice::fromDeviceAndContext(device, context));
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

void Native::setInputShape(QQuickWindow *window, qreal frame, qreal frameRadius, const QVariantList &drawers)
{
    HWND hwnd = hwndOf(window);
    if (!hwnd)
        return;
    const int w = px(window, window->width());
    const int h = px(window, window->height());
    const int t = px(window, frame);
    const int r = px(window, frameRadius) * 2; // CreateRoundRectRgn prend un diamètre

    HRGN shape = CreateRectRgn(0, 0, w, h);
    HRGN hole = CreateRoundRectRgn(t, t, w - t + 1, h - t + 1, r, r);
    CombineRgn(shape, shape, hole, RGN_DIFF);
    DeleteObject(hole);

    for (const QVariant &v : drawers) {
        const QVariantMap d = v.toMap();
        const int x = px(window, d.value("x").toReal());
        const int y = px(window, d.value("y").toReal());
        const int dw = px(window, d.value("width").toReal());
        const int dh = px(window, d.value("height").toReal());
        if (dw <= 0 || dh <= 0)
            continue;
        HRGN rect = CreateRectRgn(x, y, x + dw, y + dh);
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

    const QRect geo = window->geometry();
    const int vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    const int vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    const qreal dpr = window->devicePixelRatio();
    const int x = qRound(geo.x() * dpr) - vx;
    const int y = qRound(geo.y() * dpr) - vy;
    const int w = qRound(geo.width() * dpr);
    const int h = qRound(geo.height() * dpr);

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
    if (defView && childWorker) {
        makeChild(progman);
        SetWindowPos(hwnd, defView, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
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
        SetWindowPos(hwnd, HWND_TOP, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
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
    connect(window, &QQuickWindow::frameSwapped, this, [this] { ++m_frames; }, Qt::DirectConnection);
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

QString Native::framePath(qreal width, qreal height, qreal frame, qreal frameRadius, qreal drawerX,
                          qreal drawerWidth, qreal drawerShown, qreal drawerRadius) const
{
    return FrameShape{width, height, frame, frameRadius, drawerX, drawerWidth, drawerShown, drawerRadius}.toSvg();
}

void Native::updateBlur(QQuickWindow *window, bool enabled, qreal frame, qreal frameRadius, qreal drawerX,
                        qreal drawerWidth, qreal drawerShown, qreal drawerRadius)
{
    BlurSurface *blur = m_blurs.value(window);
    if (!enabled) {
        if (blur)
            blur->setVisible(false);
        return;
    }
    if (!blur) {
        blur = new BlurSurface(window);
        m_blurs.insert(window, blur);
        connect(window, &QObject::destroyed, this, [this, window] { delete m_blurs.take(window); });
        // La forme du flou n'est appliquée qu'une fois l'image Qt correspondante présentée : appliquée tout de
        // suite, elle avait une image d'avance (bande floue visible au bord du tiroir pendant l'animation).
        connect(window, &QQuickWindow::frameSwapped, this, [blur] { blur->applyPendingShape(); },
                Qt::DirectConnection);
    }
    blur->setPendingShape(FrameShape{double(window->width()), double(window->height()), frame, frameRadius, drawerX,
                                     drawerWidth, drawerShown, drawerRadius});
    blur->setVisible(true);
}

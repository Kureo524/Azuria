#include "background.h"

#include <QGuiApplication>
#include <QScreen>
#include <qscreen_platform.h>

#include <windows.h>

#include <algorithm>
#include <cmath>

namespace {

// Les écrans de Qt.application.screens sont des QQuickScreenInfo : on retrouve le QScreen par sa position.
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

// Rectangle de l'écran, ou sa zone utile (`work` : sans la barre des tâches ni les bords réservés par le cadre).
bool monitorRect(QScreen *screen, RECT *out, bool work = false)
{
    auto *ws = screen ? screen->nativeInterface<QNativeInterface::QWindowsScreen>() : nullptr;
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!ws || !GetMonitorInfoW(ws->handle(), &info))
        return false;
    *out = work ? info.rcWork : info.rcMonitor;
    return true;
}

} // namespace

QSize BackgroundService::screenPixelSize(QObject *screen) const
{
    RECT r{};
    if (!monitorRect(toScreen(screen), &r))
        return {};
    return QSize(r.right - r.left, r.bottom - r.top);
}

QRect BackgroundService::bandRect(QScreen *screen, qreal bandHeight)
{
    // Dans la zone utile : au-dessus de la barre des tâches de Windows (qui la couvrait) et à l'intérieur du cadre.
    RECT r{};
    if (!screen || !monitorRect(screen, &r, true))
        return {};
    const int h = std::min(int(r.bottom - r.top), int(std::lround(bandHeight * screen->devicePixelRatio())));
    return QRect(r.left, r.bottom - h, r.right - r.left, h);
}

QRect BackgroundService::bandRect(QObject *screen, qreal bandHeight) const
{
    return bandRect(toScreen(screen), bandHeight);
}

bool BackgroundService::attachToDesktop(QQuickWindow *window, QObject *screen, qreal bandHeight)
{
    HWND hwnd = window ? reinterpret_cast<HWND>(window->winId()) : nullptr;
    HWND progman = FindWindowW(L"Progman", nullptr);
    RECT rect{};
    if (!hwnd || !progman || !monitorRect(toScreen(screen), &rect))
        return false;
    if (bandHeight > 0) {
        const QRect band = bandRect(toScreen(screen), bandHeight);
        rect = RECT{band.left(), band.top(), band.right() + 1, band.bottom() + 1};
    }

    // Le parent : sous les icônes. Windows 11 24H2 et suivants : enfant de Progman, entre SHELLDLL_DefView (les
    // icônes) et le WorkerW du fond. Avant : un WorkerW de premier niveau.
    HWND defView = FindWindowExW(progman, nullptr, L"SHELLDLL_DefView", nullptr);
    HWND childWorker = FindWindowExW(progman, nullptr, L"WorkerW", nullptr);
    HWND parent = nullptr;
    HWND insertAfter = HWND_TOP;
    if (defView && childWorker) {
        parent = progman;
        insertAfter = defView;
    } else {
        // Demande à l'Explorateur de créer le WorkerW (message public, utilisé par Lively et Wallpaper Engine ; il
        // ne charge rien dans l'Explorateur).
        DWORD_PTR unused = 0;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &unused);
        EnumWindows([](HWND top, LPARAM out) -> BOOL {
            if (FindWindowExW(top, nullptr, L"SHELLDLL_DefView", nullptr)) {
                *reinterpret_cast<HWND *>(out) = FindWindowExW(nullptr, top, L"WorkerW", nullptr);
                return FALSE;
            }
            return TRUE;
        }, reinterpret_cast<LPARAM>(&parent));
    }
    if (!parent)
        return false;

    if (GetParent(hwnd) != parent) {
        LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        style = (style & ~(WS_POPUP | WS_CAPTION | WS_THICKFRAME)) | WS_CHILD;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex = (ex | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & ~WS_EX_APPWINDOW;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
        SetParent(hwnd, parent);
    }
    POINT p{rect.left, rect.top};
    ScreenToClient(parent, &p);
    SetWindowPos(hwnd, insertAfter, p.x, p.y, rect.right - rect.left, rect.bottom - rect.top,
                 SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    return true;
}

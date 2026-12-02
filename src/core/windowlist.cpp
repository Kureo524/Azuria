#include "windowlist.h"
#include "gameguard.h"

#include <QFileInfo>
#include <QPointer>

#include <windows.h>
#include <dwmapi.h>
#include <shellapi.h>
#include <shobjidl.h>

#include <algorithm>

namespace azuria {

namespace {

QPointer<WindowList> g_list;

void CALLBACK onWinEvent(HWINEVENTHOOK, DWORD event, HWND hwnd, LONG idObject, LONG idChild, DWORD, DWORD)
{
    if (g_list && idObject == OBJID_WINDOW && idChild == CHILDID_SELF && hwnd)
        g_list->onEvent(event, reinterpret_cast<quintptr>(hwnd));
}

HWND hw(quintptr h)
{
    return reinterpret_cast<HWND>(h);
}

// Mêmes règles que la barre des tâches : visible, avec un titre, sans propriétaire ou marquée « appli », pas une
// palette d'outils ; jamais les fenêtres d'Azuria. `otherDesktop` : les fenêtres des autres bureaux sont masquées
// par le shell (DWM_CLOAKED_SHELL) ; on les compte aussi.
bool isAppWindow(HWND h, bool otherDesktop)
{
    if (!IsWindowVisible(h) || GetWindowTextLengthW(h) == 0)
        return false;
    const LONG_PTR ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
    const bool appWindow = ex & WS_EX_APPWINDOW;
    if (!appWindow && (ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)))
        return false;
    if (!appWindow && GetWindow(h, GW_OWNER))
        return false;
    int cloaked = 0;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED, &cloaked, sizeof(cloaked));
    if (otherDesktop ? (cloaked != 0 && cloaked != DWM_CLOAKED_SHELL) : cloaked != 0)
        return false;
    DWORD pid = 0;
    GetWindowThreadProcessId(h, &pid);
    return pid != GetCurrentProcessId();
}

QString exeOf(HWND h)
{
    DWORD pid = 0;
    GetWindowThreadProcessId(h, &pid);
    QString path;
    if (HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid)) {
        wchar_t buffer[MAX_PATH * 2];
        DWORD size = DWORD(std::size(buffer));
        if (QueryFullProcessImageNameW(process, 0, buffer, &size))
            path = QString::fromWCharArray(buffer, int(size));
        CloseHandle(process);
    }
    return path;
}

QString titleOf(HWND h)
{
    wchar_t buffer[512] = {};
    GetWindowTextW(h, buffer, 512);
    return QString::fromWCharArray(buffer);
}

IVirtualDesktopManager *desktopManager()
{
    static IVirtualDesktopManager *manager = [] {
        IVirtualDesktopManager *m = nullptr;
        CoCreateInstance(CLSID_VirtualDesktopManager, nullptr, CLSCTX_ALL, IID_PPV_ARGS(&m));
        return m;
    }();
    return manager;
}

} // namespace

WindowList::WindowList(DesktopsService *desktops, QObject *parent) : QObject(parent), m_desktops(desktops)
{
    g_list = this;
    // Une rafale (une fenêtre qui s'ouvre en envoie plusieurs) : une seule relecture des bureaux occupés.
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(120);
    connect(&m_debounce, &QTimer::timeout, this, &WindowList::updateOccupied);
    connect(m_desktops, &DesktopsService::changed, this, [this] { m_debounce.start(); });
    hook(true);
    updateActive();
    updateOccupied();
}

WindowList::~WindowList()
{
    hook(false);
}

void WindowList::hook(bool on)
{
    if (on && m_hooks.isEmpty()) {
        const DWORD flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        static const DWORD ranges[][2] = {
            {EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND},
            {EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND},
            {EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE},
            {EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE},
            {EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED},
        };
        for (const auto &r : ranges)
            if (HWINEVENTHOOK h = SetWinEventHook(r[0], r[1], nullptr, onWinEvent, 0, 0, flags))
                m_hooks.append(h);
    } else if (!on) {
        for (void *h : std::as_const(m_hooks))
            UnhookWinEvent(static_cast<HWINEVENTHOOK>(h));
        m_hooks.clear();
    }
}

void WindowList::setSuspended(bool suspended)
{
    if (suspended == m_suspended)
        return;
    m_suspended = suspended;
    hook(!suspended);
    if (!suspended) {
        updateActive();
        updateOccupied();
    }
}

void WindowList::onEvent(quint32 event, quintptr hwnd)
{
    if (event == EVENT_SYSTEM_FOREGROUND) {
        updateActive();
        return;
    }
    if (event == EVENT_OBJECT_NAMECHANGE) {
        if (hwnd == m_active)
            updateActive(); // le titre de la fenêtre active a changé
        if (GetAncestor(hw(hwnd), GA_ROOT) != hw(hwnd))
            return;
    }
    if (hwnd == m_active && (event == EVENT_OBJECT_DESTROY || event == EVENT_OBJECT_HIDE))
        updateActive();
    m_debounce.start();
}

void WindowList::updateActive()
{
    HWND fg = GetForegroundWindow();
    QString id, title, app;
    quintptr active = 0;
    // Le bureau, un menu ou une fenêtre d'Azuria au premier plan : la dernière fenêtre d'appli reste affichée.
    if (fg && isAppWindow(fg, false)) {
        active = reinterpret_cast<quintptr>(fg);
        id = QString::number(active, 16);
        title = titleOf(fg);
        app = QFileInfo(exeOf(fg)).completeBaseName();
    } else if (m_active && IsWindow(hw(m_active)) && isAppWindow(hw(m_active), false)) {
        return;
    }
    if (active == m_active && title == m_activeTitle)
        return;
    m_active = active;
    m_activeId = id;
    m_activeTitle = title;
    m_activeApp = app;
    emit activeChanged();
}

void WindowList::updateOccupied()
{
    if (m_suspended)
        return;
    struct Scan
    {
        QList<QByteArray> ids;
        QList<int> occupied;
    } scan{m_desktops->ids(), {}};
    IVirtualDesktopManager *manager = desktopManager();
    if (manager) {
        EnumWindows([](HWND h, LPARAM p) -> BOOL {
            auto *s = reinterpret_cast<Scan *>(p);
            if (!isAppWindow(h, true))
                return TRUE;
            GUID id{};
            if (FAILED(desktopManager()->GetWindowDesktopId(h, &id)))
                return TRUE;
            const QByteArray raw(reinterpret_cast<const char *>(&id), 16);
            const int index = int(s->ids.indexOf(raw));
            if (index >= 0 && !s->occupied.contains(index))
                s->occupied.append(index);
            return TRUE;
        }, reinterpret_cast<LPARAM>(&scan));
    }
    // Un seul bureau : Windows n'écrit pas toujours la liste, et toute fenêtre est sur le bureau 0.
    if (scan.ids.isEmpty() && !scan.occupied.contains(0)) {
        bool any = false;
        EnumWindows([](HWND h, LPARAM p) -> BOOL {
            if (isAppWindow(h, false)) {
                *reinterpret_cast<bool *>(p) = true;
                return FALSE;
            }
            return TRUE;
        }, reinterpret_cast<LPARAM>(&any));
        if (any)
            scan.occupied.append(0);
    }
    std::sort(scan.occupied.begin(), scan.occupied.end());
    if (scan.occupied == m_occupied)
        return;
    m_occupied = scan.occupied;
    emit occupiedChanged();
}

QImage WindowList::iconOf(const QString &id, int size)
{
    bool ok = false;
    HWND h = reinterpret_cast<HWND>(quintptr(id.toULongLong(&ok, 16)));
    if (!ok || !IsWindow(h))
        return {};
    const QString exe = exeOf(h);
    if (game::isGamePath(exe))
        return {}; // jamais rien demandé à un jeu
    HICON icon = nullptr;
    // La fenêtre d'abord (grande icône), avec un délai court : une appli figée ne bloque pas la barre.
    for (WPARAM kind : {WPARAM(ICON_BIG), WPARAM(ICON_SMALL2), WPARAM(ICON_SMALL)}) {
        DWORD_PTR result = 0;
        if (SendMessageTimeoutW(h, WM_GETICON, kind, 0, SMTO_ABORTIFHUNG, 50, &result) && result) {
            icon = reinterpret_cast<HICON>(result);
            break;
        }
    }
    if (!icon)
        icon = reinterpret_cast<HICON>(GetClassLongPtrW(h, GCLP_HICON));
    QImage image;
    if (icon) {
        image = QImage::fromHICON(icon);
    } else if (!exe.isEmpty()) {
        // L'exécutable, en dernier recours.
        HICON large = nullptr;
        if (ExtractIconExW(reinterpret_cast<const wchar_t *>(exe.utf16()), 0, &large, nullptr, 1) > 0 && large) {
            image = QImage::fromHICON(large);
            DestroyIcon(large);
        }
    }
    if (!image.isNull() && (image.width() > size || image.height() > size))
        image = image.scaled(size, size, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    return image;
}

} // namespace azuria

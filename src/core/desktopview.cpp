#include "desktopview.h"

#include <QPointer>

#include <windows.h>
#include <dwmapi.h>

namespace azuria {

namespace {

QPointer<DesktopView> g_view;

void CALLBACK onWinEvent(HWINEVENTHOOK, DWORD, HWND hwnd, LONG idObject, LONG idChild, DWORD, DWORD)
{
    if (g_view && idObject == OBJID_WINDOW && idChild == CHILDID_SELF && hwnd && GetAncestor(hwnd, GA_ROOT) == hwnd)
        g_view->poke();
}

struct Search
{
    RECT area;
    bool covered = false;
};

} // namespace

DesktopView::DesktopView(QObject *parent) : QObject(parent)
{
    g_view = this;
    // Une rafale d'événements (une fenêtre qui se réduit en anime plusieurs) : une seule relecture.
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(150);
    connect(&m_debounce, &QTimer::timeout, this, &DesktopView::changed);
}

DesktopView::~DesktopView()
{
    setWatching(false);
}

void DesktopView::setWatching(bool watching)
{
    if (watching == !m_hooks.isEmpty())
        return;
    if (watching) {
        const DWORD flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        static const DWORD ranges[][2] = {
            {EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND},
            {EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND},
            {EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND},
            {EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE},
            {EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED},
        };
        for (const auto &r : ranges)
            if (HWINEVENTHOOK h = SetWinEventHook(r[0], r[1], nullptr, onWinEvent, 0, 0, flags))
                m_hooks.append(h);
        emit changed();
    } else {
        for (void *h : std::as_const(m_hooks))
            UnhookWinEvent(static_cast<HWINEVENTHOOK>(h));
        m_hooks.clear();
        m_debounce.stop();
    }
}

void DesktopView::poke()
{
    m_debounce.start();
}

bool DesktopView::uncovered(const QRect &area) const
{
    Search search{RECT{area.left(), area.top(), area.right() + 1, area.bottom() + 1}};
    EnumWindows([](HWND h, LPARAM p) -> BOOL {
        auto *s = reinterpret_cast<Search *>(p);
        if (!IsWindowVisible(h) || IsIconic(h) || GetWindowTextLengthW(h) == 0)
            return TRUE;
        const LONG_PTR ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        if (ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT))
            return TRUE;
        int cloaked = 0;
        if (SUCCEEDED(DwmGetWindowAttribute(h, DWMWA_CLOAKED, &cloaked, sizeof(cloaked))) && cloaked)
            return TRUE;
        DWORD pid = 0;
        GetWindowThreadProcessId(h, &pid);
        if (pid == GetCurrentProcessId())
            return TRUE;
        wchar_t cls[32] = {};
        GetClassNameW(h, cls, 32);
        if (!wcscmp(cls, L"Progman") || !wcscmp(cls, L"WorkerW") || !wcscmp(cls, L"Shell_TrayWnd")
            || !wcscmp(cls, L"Shell_SecondaryTrayWnd"))
            return TRUE;
        RECT r{}, overlap{};
        if (SUCCEEDED(DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &r, sizeof(r)))
            && IntersectRect(&overlap, &r, &s->area)) {
            s->covered = true;
            return FALSE;
        }
        return TRUE;
    }, reinterpret_cast<LPARAM>(&search));
    return !search.covered;
}

} // namespace azuria

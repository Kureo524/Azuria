#include "appbar.h"

#include <windows.h>
#include <shellapi.h>

namespace azuria {

namespace appbar {

QRect band(const QRect &m, Edge edge, int t)
{
    switch (edge) {
    case Edge::Left: return QRect(m.left(), m.top(), t, m.height());
    case Edge::Top: return QRect(m.left(), m.top(), m.width(), t);
    case Edge::Right: return QRect(m.right() + 1 - t, m.top(), t, m.height());
    case Edge::Bottom: return QRect(m.left(), m.bottom() + 1 - t, m.width(), t);
    }
    return {};
}

} // namespace appbar

namespace {

const UINT kCallback = RegisterWindowMessageW(L"Azuria.AppBar");
constexpr UINT ABN_POSCHANGED_ = 1;

LRESULT CALLBACK appBarProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == kCallback && wp == ABN_POSCHANGED_) {
        if (auto *moved = reinterpret_cast<std::function<void()> *>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
            moved && *moved)
            (*moved)();
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

UINT edgeCode(Edge e)
{
    switch (e) {
    case Edge::Left: return ABE_LEFT;
    case Edge::Top: return ABE_TOP;
    case Edge::Right: return ABE_RIGHT;
    case Edge::Bottom: return ABE_BOTTOM;
    }
    return ABE_TOP;
}

RECT toRect(const QRect &r)
{
    return RECT{r.left(), r.top(), r.right() + 1, r.bottom() + 1};
}

} // namespace

AppBar::AppBar(std::function<void()> onMoved) : m_onMoved(std::move(onMoved))
{
    static const wchar_t *className = L"AzuriaAppBar";
    static bool registered = false;
    if (!registered) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = appBarProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = className;
        RegisterClassExW(&wc);
        registered = true;
    }
    // Fenêtre jamais montrée : elle ne sert qu'à identifier la barre auprès de Windows.
    HWND hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, className, L"Azuria", WS_POPUP, 0, 0, 0, 0,
                                nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
    if (hwnd)
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(&m_onMoved));
    m_hwnd = hwnd;
}

AppBar::~AppBar()
{
    release();
    if (m_hwnd)
        DestroyWindow(static_cast<HWND>(m_hwnd));
}

void AppBar::reserve(const QRect &monitor, Edge edge, int thickness)
{
    if (!m_hwnd)
        return;
    if (thickness <= 0) {
        release();
        return;
    }
    APPBARDATA d{sizeof(d)};
    d.hWnd = static_cast<HWND>(m_hwnd);
    if (!m_registered) {
        d.uCallbackMessage = kCallback;
        m_registered = SHAppBarMessage(ABM_NEW, &d) != 0;
        if (!m_registered)
            return;
    }
    d.uEdge = edgeCode(edge);
    d.rc = toRect(appbar::band(monitor, edge, thickness));
    SHAppBarMessage(ABM_QUERYPOS, &d);
    // Windows a pu décaler la bande (barre des tâches sur ce bord) : on garde l'épaisseur voulue.
    QRect proposed(QPoint(d.rc.left, d.rc.top), QPoint(d.rc.right - 1, d.rc.bottom - 1));
    switch (edge) {
    case Edge::Left: proposed.setWidth(thickness); break;
    case Edge::Top: proposed.setHeight(thickness); break;
    case Edge::Right: proposed.setLeft(proposed.right() + 1 - thickness); break;
    case Edge::Bottom: proposed.setTop(proposed.bottom() + 1 - thickness); break;
    }
    // Une barre qui bouge prévient toutes les autres, les nôtres comprises : sans ce test, elles se relanceraient
    // sans fin.
    if (proposed == m_band)
        return;
    m_band = proposed;
    d.rc = toRect(proposed);
    SHAppBarMessage(ABM_SETPOS, &d);
}

void AppBar::release()
{
    if (!m_hwnd || !m_registered)
        return;
    APPBARDATA d{sizeof(d)};
    d.hWnd = static_cast<HWND>(m_hwnd);
    SHAppBarMessage(ABM_REMOVE, &d);
    m_registered = false;
    m_band = {};
}

} // namespace azuria

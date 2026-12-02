#include "standins.h"

#include <windows.h>
#include <dwmapi.h>

namespace azuria {

namespace {

quintptr keyOf(const QRect &monitor)
{
    return (quintptr(quint32(monitor.x())) << 32) ^ quintptr(quint32(monitor.y()));
}

// La scène d'un écran : couvre l'écran, sans contenu propre (seules les miniatures s'y voient), jamais active,
// transparente aux clics, au-dessus des fenêtres d'applis et sous les fenêtres d'Azuria (toujours au-dessus).
HWND createStage()
{
    static const wchar_t *className = L"AzuriaStandInStage";
    static bool registered = false;
    if (!registered) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = DefWindowProcW;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = className;
        RegisterClassExW(&wc);
        registered = true;
    }
    HWND hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED
                                    | WS_EX_TRANSPARENT,
                                className, L"Azuria doublures", WS_POPUP, 0, 0, 0, 0, nullptr, nullptr,
                                GetModuleHandleW(nullptr), nullptr);
    if (hwnd) {
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        const DWM_WINDOW_CORNER_PREFERENCE square = DWMWCP_DONOTROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &square, sizeof(square));
    }
    return hwnd;
}

} // namespace

StandIns::~StandIns()
{
    releaseAll();
    for (const Stage &s : std::as_const(m_stages))
        if (s.hwnd)
            DestroyWindow(static_cast<HWND>(s.hwnd));
}

StandIns::Stage &StandIns::stageFor(const QRect &monitor)
{
    Stage &s = m_stages[keyOf(monitor)];
    if (!s.hwnd)
        s.hwnd = createStage();
    s.origin = monitor.topLeft();
    // Couvre l'écran et passe devant les fenêtres d'applis.
    SetWindowPos(static_cast<HWND>(s.hwnd), HWND_TOP, monitor.x(), monitor.y(), monitor.width(), monitor.height(),
                 SWP_NOACTIVATE | SWP_SHOWWINDOW);
    return s;
}

bool StandIns::hold(quintptr window, const QRect &monitor, const QRect &at)
{
    if (!m_held.contains(window)) {
        const quintptr key = keyOf(monitor);
        Stage &stage = stageFor(monitor);
        if (!stage.hwnd)
            return false;
        HTHUMBNAIL thumb = nullptr;
        if (FAILED(DwmRegisterThumbnail(static_cast<HWND>(stage.hwnd), reinterpret_cast<HWND>(window), &thumb))
            || !thumb) {
            if (stage.users == 0)
                ShowWindow(static_cast<HWND>(stage.hwnd), SW_HIDE);
            return false;
        }
        ++stage.users;
        m_held.insert(window, Held{key, thumb, {}});
    }
    show(window, at);
    return true;
}

void StandIns::show(quintptr window, const QRect &r)
{
    auto it = m_held.find(window);
    if (it == m_held.end())
        return;
    it->shown = r;
    const Stage &stage = m_stages.value(it->stage);
    HWND h = reinterpret_cast<HWND>(window);
    // Source : la partie visible de la fenêtre (sans la bordure invisible de Windows 11).
    RECT src{};
    RECT wr{}, fr{};
    if (GetWindowRect(h, &wr)) {
        src = RECT{0, 0, wr.right - wr.left, wr.bottom - wr.top};
        if (SUCCEEDED(DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &fr, sizeof(fr))))
            src = RECT{fr.left - wr.left, fr.top - wr.top, fr.right - wr.left, fr.bottom - wr.top};
    }
    const QPoint o = stage.origin;
    DWM_THUMBNAIL_PROPERTIES props{};
    props.dwFlags = DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | DWM_TNP_VISIBLE
                    | DWM_TNP_SOURCECLIENTAREAONLY;
    props.rcDestination = RECT{r.left() - o.x(), r.top() - o.y(), r.right() + 1 - o.x(), r.bottom() + 1 - o.y()};
    props.rcSource = src;
    props.opacity = 255;
    props.fVisible = TRUE;
    props.fSourceClientAreaOnly = FALSE;
    DwmUpdateThumbnailProperties(static_cast<HTHUMBNAIL>(it->thumb), &props);
}

void StandIns::release(quintptr window)
{
    auto it = m_held.find(window);
    if (it == m_held.end())
        return;
    DwmUnregisterThumbnail(static_cast<HTHUMBNAIL>(it->thumb));
    auto s = m_stages.find(it->stage);
    if (s != m_stages.end() && --s->users <= 0) {
        s->users = 0;
        ShowWindow(static_cast<HWND>(s->hwnd), SW_HIDE);
    }
    m_held.erase(it);
}

void StandIns::releaseAll()
{
    const auto windows = m_held.keys();
    for (quintptr w : windows)
        release(w);
}

std::optional<QRect> StandIns::shown(quintptr window) const
{
    auto it = m_held.constFind(window);
    if (it == m_held.constEnd())
        return std::nullopt;
    return it->shown;
}

} // namespace azuria

#include "appwindow.h"

#include <dwmapi.h>

namespace azuria {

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

IVirtualDesktopManager *desktopManager()
{
    static IVirtualDesktopManager *manager = [] {
        IVirtualDesktopManager *m = nullptr;
        CoCreateInstance(CLSID_VirtualDesktopManager, nullptr, CLSCTX_ALL, IID_PPV_ARGS(&m));
        return m;
    }();
    return manager;
}

} // namespace azuria

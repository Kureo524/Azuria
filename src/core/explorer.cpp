#include "explorer.h"

#include <windows.h>

namespace azuria {

namespace {

const UINT kTaskbarCreated = RegisterWindowMessageW(L"TaskbarCreated");

LRESULT CALLBACK watchProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == kTaskbarCreated) {
        if (auto *self = reinterpret_cast<ExplorerWatch *>(GetWindowLongPtrW(hwnd, GWLP_USERDATA)))
            QMetaObject::invokeMethod(self, &ExplorerWatch::restarted, Qt::QueuedConnection);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

} // namespace

ExplorerWatch::ExplorerWatch(QObject *parent) : QObject(parent)
{
    static const wchar_t *className = L"AzuriaExplorerWatch";
    static bool registered = false;
    if (!registered) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = watchProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = className;
        RegisterClassExW(&wc);
        registered = true;
    }
    // Fenêtre de premier niveau jamais montrée : une fenêtre « message-only » ne reçoit pas les diffusions.
    HWND hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, className, L"Azuria", WS_POPUP, 0, 0, 0, 0,
                                nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
    if (hwnd)
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(this));
    m_hwnd = hwnd;
}

ExplorerWatch::~ExplorerWatch()
{
    if (m_hwnd)
        DestroyWindow(static_cast<HWND>(m_hwnd));
}

} // namespace azuria

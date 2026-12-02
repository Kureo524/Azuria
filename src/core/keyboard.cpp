#include "keyboard.h"

#include <QLocale>

#include <windows.h>

namespace azuria {

namespace {

const UINT kShellHook = RegisterWindowMessageW(L"SHELLHOOK");

LRESULT CALLBACK hookProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == kShellHook) {
        const UINT code = UINT(wp) & 0x7FFF; // HSHELL_RUDEAPPACTIVATED = HSHELL_WINDOWACTIVATED | 0x8000
        if (code == HSHELL_LANGUAGE || code == HSHELL_WINDOWACTIVATED) {
            if (auto *self = reinterpret_cast<KeyboardService *>(GetWindowLongPtrW(hwnd, GWLP_USERDATA)))
                QMetaObject::invokeMethod(self, &KeyboardService::refresh, Qt::QueuedConnection);
        }
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

} // namespace

KeyboardService::KeyboardService(QObject *parent) : QObject(parent)
{
    static const wchar_t *className = L"AzuriaKeyboard";
    static bool registered = false;
    if (!registered) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = hookProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = className;
        RegisterClassExW(&wc);
        registered = true;
    }
    HWND hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, className, L"Azuria", WS_POPUP, 0, 0, 0, 0,
                                nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
    if (hwnd) {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(this));
        RegisterShellHookWindow(hwnd);
    }
    m_hwnd = hwnd;
    refresh();
}

KeyboardService::~KeyboardService()
{
    if (m_hwnd) {
        DeregisterShellHookWindow(static_cast<HWND>(m_hwnd));
        DestroyWindow(static_cast<HWND>(m_hwnd));
    }
}

void KeyboardService::refresh()
{
    HWND fg = GetForegroundWindow();
    const DWORD thread = fg ? GetWindowThreadProcessId(fg, nullptr) : 0;
    const HKL layout = GetKeyboardLayout(thread);
    const LANGID lang = LOWORD(reinterpret_cast<quintptr>(layout));
    wchar_t locale[LOCALE_NAME_MAX_LENGTH] = {};
    QString shortName, name;
    if (LCIDToLocaleName(MAKELCID(lang, SORT_DEFAULT), locale, LOCALE_NAME_MAX_LENGTH, 0) > 0) {
        const QLocale l(QString::fromWCharArray(locale));
        shortName = QLocale::languageToCode(l.language()).toUpper();
        name = l.nativeLanguageName() + QStringLiteral(" (") + l.nativeTerritoryName() + u')';
    }
    if (shortName == m_short && name == m_name)
        return;
    m_short = shortName;
    m_name = name;
    emit changed();
}

} // namespace azuria

#include "power.h"

#include <windows.h>

namespace azuria {

namespace {

LRESULT CALLBACK powerProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == WM_POWERBROADCAST && (wp == PBT_POWERSETTINGCHANGE || wp == PBT_APMPOWERSTATUSCHANGE)) {
        if (auto *service = reinterpret_cast<PowerService *>(GetWindowLongPtrW(hwnd, GWLP_USERDATA)))
            service->refresh();
        return TRUE;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

} // namespace

PowerService::PowerService(QObject *parent) : QObject(parent)
{
    static const wchar_t *className = L"AzuriaPower";
    static bool registered = false;
    if (!registered) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = powerProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = className;
        RegisterClassExW(&wc);
        registered = true;
    }
    // Fenêtre de messages seulement (invisible, hors de toute liste de fenêtres).
    HWND hwnd = CreateWindowExW(0, className, L"", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, GetModuleHandleW(nullptr),
                                nullptr);
    m_window = hwnd;
    if (hwnd) {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(this));
        m_notifications[0] = RegisterPowerSettingNotification(hwnd, &GUID_BATTERY_PERCENTAGE_REMAINING,
                                                              DEVICE_NOTIFY_WINDOW_HANDLE);
        m_notifications[1] = RegisterPowerSettingNotification(hwnd, &GUID_ACDC_POWER_SOURCE,
                                                              DEVICE_NOTIFY_WINDOW_HANDLE);
    }
    refresh();
}

PowerService::~PowerService()
{
    for (void *n : m_notifications)
        if (n)
            UnregisterPowerSettingNotification(static_cast<HPOWERNOTIFY>(n));
    if (m_window)
        DestroyWindow(static_cast<HWND>(m_window));
}

void PowerService::refresh()
{
    SYSTEM_POWER_STATUS status{};
    if (!GetSystemPowerStatus(&status))
        return;
    // BatteryFlag 128 : pas de batterie ; 255 : état inconnu.
    const bool hasBattery = status.BatteryFlag != 128 && status.BatteryFlag != 255;
    const int percent = status.BatteryLifePercent <= 100 ? status.BatteryLifePercent : 100;
    const bool plugged = status.ACLineStatus == 1;
    const bool charging = (status.BatteryFlag & 8) != 0;
    if (hasBattery == m_hasBattery && percent == m_percent && plugged == m_pluggedIn && charging == m_charging)
        return;
    m_hasBattery = hasBattery;
    m_percent = percent;
    m_pluggedIn = plugged;
    m_charging = charging;
    emit changed();
}

} // namespace azuria

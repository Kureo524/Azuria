#include "desktop.h"

#include <windows.h>
#include <shobjidl.h>

namespace azuria::desktop {

QString currentWallpaper()
{
    // Appelé depuis n'importe quel fil : on y initialise COM pour la durée de l'appel.
    const HRESULT init = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    QString out;
    IDesktopWallpaper *dw = nullptr;
    if (SUCCEEDED(CoCreateInstance(__uuidof(DesktopWallpaper), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&dw)))) {
        LPWSTR monitor = nullptr;
        LPWSTR path = nullptr;
        // L'écran principal est le premier de la liste ; à défaut, le fond commun (moniteur nul).
        if (SUCCEEDED(dw->GetMonitorDevicePathAt(0, &monitor)) && SUCCEEDED(dw->GetWallpaper(monitor, &path)) && path)
            out = QString::fromWCharArray(path);
        else if (SUCCEEDED(dw->GetWallpaper(nullptr, &path)) && path)
            out = QString::fromWCharArray(path);
        CoTaskMemFree(path);
        CoTaskMemFree(monitor);
        dw->Release();
    }
    if (SUCCEEDED(init))
        CoUninitialize();
    return out;
}

} // namespace azuria::desktop

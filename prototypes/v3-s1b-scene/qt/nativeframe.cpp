#include "nativeframe.h"

#include <d2d1_1.h>
#include <d3d11.h>
#include <dcomp.h>
#include <dxgi1_2.h>
#include <shellscalingapi.h>
#include <wrl/client.h>

#include <cmath>
#include <stdexcept>

#pragma comment(lib, "shcore.lib")

using Microsoft::WRL::ComPtr;

static void check(HRESULT hr, const char *what)
{
    if (FAILED(hr))
        throw std::runtime_error(what);
}

std::vector<MonitorInfo> enumMonitors()
{
    std::vector<MonitorInfo> out;
    // Pas d'exception dans le rappel (pile C) : on collecte, puis on complète.
    auto cb = [](HMONITOR h, HDC, LPRECT r, LPARAM data) -> BOOL {
        reinterpret_cast<std::vector<MonitorInfo> *>(data)->push_back({h, *r, 0, 0});
        return TRUE;
    };
    if (!EnumDisplayMonitors(nullptr, nullptr, cb, reinterpret_cast<LPARAM>(&out)) || out.empty())
        throw std::runtime_error("EnumDisplayMonitors");
    for (MonitorInfo &m : out) {
        UINT dx = 0, dy = 0;
        if (FAILED(GetDpiForMonitor(m.handle, MDT_EFFECTIVE_DPI, &dx, &dy)))
            throw std::runtime_error("GetDpiForMonitor");
        MONITORINFOEXW mi{};
        mi.cbSize = sizeof(mi);
        if (!GetMonitorInfoW(m.handle, &mi))
            throw std::runtime_error("GetMonitorInfoW");
        DEVMODEW dm{};
        dm.dmSize = sizeof(dm);
        if (!EnumDisplaySettingsW(mi.szDevice, ENUM_CURRENT_SETTINGS, &dm))
            throw std::runtime_error("EnumDisplaySettingsW");
        m.scale = dx / 96.0f;
        m.refreshHz = dm.dmDisplayFrequency;
    }
    return out;
}

struct NativeFrames::Impl {
    ComPtr<ID2D1Factory1> factory;
    ComPtr<IDCompositionDesktopDevice> dcomp;
    struct Screen {
        HWND hwnd;
        ComPtr<IDCompositionTarget> target;
        ComPtr<IDCompositionVisual2> visual;
        ComPtr<IDCompositionVirtualSurface> surface;
    };
    std::vector<Screen> screens;
};

static LRESULT CALLBACK frameProc(HWND h, UINT m, WPARAM w, LPARAM l)
{
    if (m == WM_MOUSEACTIVATE)
        return MA_NOACTIVATE;
    return DefWindowProcW(h, m, w, l);
}

NativeFrames::NativeFrames(float thickness, float innerRadius, unsigned rgb) : d(new Impl)
{
    m_monitors = enumMonitors();
    ComPtr<ID3D11Device> device;
    check(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0,
                            D3D11_SDK_VERSION, &device, nullptr, nullptr), "D3D11CreateDevice");
    ComPtr<IDXGIDevice> dxgi;
    check(device.As(&dxgi), "IDXGIDevice");
    check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, d->factory.GetAddressOf()), "D2D1CreateFactory");
    ComPtr<ID2D1Device> d2d;
    check(d->factory->CreateDevice(dxgi.Get(), &d2d), "CreateDevice");
    check(DCompositionCreateDevice2(d2d.Get(), IID_PPV_ARGS(&d->dcomp)), "DCompositionCreateDevice2");

    WNDCLASSEXW wc{sizeof(wc)};
    wc.lpfnWndProc = frameProc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = L"AzuriaS1bFrame";
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    RegisterClassExW(&wc);

    const D2D1_COLOR_F color{((rgb >> 16) & 0xff) / 255.f, ((rgb >> 8) & 0xff) / 255.f, (rgb & 0xff) / 255.f, 1.f};
    for (const MonitorInfo &m : m_monitors) {
        const int w = m.rect.right - m.rect.left, h = m.rect.bottom - m.rect.top;
        Impl::Screen s{};
        s.hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                                 wc.lpszClassName, L"Azuria S1-b frame", WS_POPUP, m.rect.left, m.rect.top, w, h,
                                 nullptr, nullptr, wc.hInstance, nullptr);
        if (!s.hwnd)
            throw std::runtime_error("CreateWindowExW");
        // Région = bande du cadre : partout ailleurs, les clics passent.
        const int band = int(std::lround(thickness * m.scale));
        const int r2 = int(std::lround(innerRadius * m.scale * 2));
        HRGN ring = CreateRectRgn(0, 0, w, h);
        HRGN hole = CreateRoundRectRgn(band, band, w - band + 1, h - band + 1, r2, r2);
        CombineRgn(ring, ring, hole, RGN_DIFF);
        DeleteObject(hole);
        if (!SetWindowRgn(s.hwnd, ring, FALSE))
            DeleteObject(ring);

        check(d->dcomp->CreateTargetForHwnd(s.hwnd, TRUE, &s.target), "CreateTargetForHwnd");
        check(d->dcomp->CreateVisual(&s.visual), "CreateVisual");
        check(d->dcomp->CreateVirtualSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED,
                                             &s.surface), "CreateVirtualSurface");
        ComPtr<ID2D1RectangleGeometry> outer;
        ComPtr<ID2D1RoundedRectangleGeometry> inner;
        const float t = thickness * m.scale, r = innerRadius * m.scale;
        check(d->factory->CreateRectangleGeometry(D2D1::RectF(0, 0, float(w), float(h)), &outer), "outer");
        check(d->factory->CreateRoundedRectangleGeometry(
                  D2D1::RoundedRect(D2D1::RectF(t, t, w - t, h - t), r, r), &inner), "inner");
        ID2D1Geometry *parts[] = {outer.Get(), inner.Get()};
        ComPtr<ID2D1GeometryGroup> group;
        check(d->factory->CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, parts, 2, &group), "group");
        const int strip = int(std::ceil((thickness + innerRadius) * m.scale)) + 2;
        const RECT strips[] = {{0, 0, w, strip}, {0, h - strip, w, h}, {0, strip, strip, h - strip},
                               {w - strip, strip, w, h - strip}};
        for (const RECT &rc : strips) {
            POINT off{};
            ComPtr<ID2D1DeviceContext> ctx;
            check(s.surface->BeginDraw(&rc, IID_PPV_ARGS(&ctx), &off), "BeginDraw");
            ctx->SetTransform(D2D1::Matrix3x2F::Translation(float(off.x - rc.left), float(off.y - rc.top)));
            ctx->Clear(D2D1::ColorF(0, 0));
            ComPtr<ID2D1SolidColorBrush> brush;
            ctx->CreateSolidColorBrush(color, &brush);
            ctx->FillGeometry(group.Get(), brush.Get());
            check(s.surface->EndDraw(), "EndDraw");
        }
        check(s.visual->SetContent(s.surface.Get()), "SetContent");
        check(s.target->SetRoot(s.visual.Get()), "SetRoot");
        ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
        d->screens.push_back(std::move(s));
    }
    check(d->dcomp->Commit(), "Commit");
}

NativeFrames::~NativeFrames()
{
    for (auto &s : d->screens)
        DestroyWindow(s.hwnd);
    delete d;
}

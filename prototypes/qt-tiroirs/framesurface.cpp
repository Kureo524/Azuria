#include "framesurface.h"

#include <QDebug>
#include <QQuickWindow>
#include <QScreen>
#include <qscreen_platform.h>

#include <windows.h>
#include <dwmapi.h>
#include <d2d1.h>
#include <DispatcherQueue.h>
#include <windows.graphics.interop.h>
#include <windows.ui.composition.interop.h>

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Numerics.h>
#include <winrt/Windows.Graphics.h>
#include <winrt/Windows.System.h>
#include <winrt/Windows.UI.h>
#include <winrt/Windows.UI.Composition.h>
#include <winrt/Windows.UI.Composition.Desktop.h>

namespace wuc = winrt::Windows::UI::Composition;

namespace {

constexpr DWORD DWMWA_USE_HOSTBACKDROPBRUSH_ = 17;

// Composition exige une DispatcherQueue sur le fil qui crée le Compositor (le fil principal de Qt, dont la boucle
// d'événements pompe les messages Win32).
wuc::Compositor &compositor()
{
    static winrt::Windows::System::DispatcherQueueController controller{nullptr};
    static wuc::Compositor instance{nullptr};
    if (!instance) {
        if (!winrt::Windows::System::DispatcherQueue::GetForCurrentThread()) {
            DispatcherQueueOptions options{sizeof(DispatcherQueueOptions), DQTYPE_THREAD_CURRENT, DQTAT_COM_STA};
            ABI::Windows::System::IDispatcherQueueController *raw = nullptr;
            winrt::check_hresult(CreateDispatcherQueueController(options, &raw));
            winrt::attach_abi(controller, raw);
        }
        instance = wuc::Compositor();
    }
    return instance;
}

ID2D1Factory *d2dFactory()
{
    static winrt::com_ptr<ID2D1Factory> factory;
    if (!factory)
        winrt::check_hresult(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, factory.put()));
    return factory.get();
}

// Enveloppe une géométrie Direct2D pour CompositionPath.
struct GeometrySource : winrt::implements<GeometrySource, winrt::Windows::Graphics::IGeometrySource2D,
                                          ABI::Windows::Graphics::IGeometrySource2DInterop>
{
    explicit GeometrySource(winrt::com_ptr<ID2D1Geometry> g) : geometry(std::move(g)) {}
    IFACEMETHODIMP GetGeometry(ID2D1Geometry **value) override
    {
        geometry.copy_to(value);
        return S_OK;
    }
    IFACEMETHODIMP TryGetGeometryUsingFactory(ID2D1Factory *, ID2D1Geometry **value) override
    {
        *value = nullptr;
        return E_NOTIMPL;
    }
    winrt::com_ptr<ID2D1Geometry> geometry;
};

wuc::CompositionPath toPath(const FrameShape &shape)
{
    winrt::com_ptr<ID2D1PathGeometry> path;
    winrt::check_hresult(d2dFactory()->CreatePathGeometry(path.put()));
    winrt::com_ptr<ID2D1GeometrySink> sink;
    winrt::check_hresult(path->Open(sink.put()));
    sink->SetFillMode(D2D1_FILL_MODE_ALTERNATE);

    struct D2DSink
    {
        ID2D1GeometrySink *sink;
        bool open = false;
        void moveTo(double x, double y)
        {
            if (open)
                sink->EndFigure(D2D1_FIGURE_END_CLOSED);
            sink->BeginFigure(D2D1::Point2F(float(x), float(y)), D2D1_FIGURE_BEGIN_FILLED);
            open = true;
        }
        void lineTo(double x, double y) { sink->AddLine(D2D1::Point2F(float(x), float(y))); }
        void arcTo(double x, double y, double r, bool clockwise)
        {
            sink->AddArc(D2D1::ArcSegment(D2D1::Point2F(float(x), float(y)), D2D1::SizeF(float(r), float(r)), 0.f,
                                          clockwise ? D2D1_SWEEP_DIRECTION_CLOCKWISE
                                                    : D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                                          D2D1_ARC_SIZE_SMALL));
        }
        void close()
        {
            if (open)
                sink->EndFigure(D2D1_FIGURE_END_CLOSED);
            open = false;
        }
    } d2d{sink.get()};
    shape.walk(d2d);
    winrt::check_hresult(sink->Close());
    return wuc::CompositionPath(winrt::make<GeometrySource>(path.as<ID2D1Geometry>()));
}

LRESULT CALLBACK surfaceProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == WM_NCHITTEST)
        return HTTRANSPARENT;
    return DefWindowProcW(hwnd, msg, wp, lp);
}

} // namespace

struct FrameSurface::Impl
{
    HWND hwnd = nullptr;
    double scale = 1;     // pixels physiques par pixel logique
    FrameShape shape;     // en pixels logiques
    bool blur = false;
    wuc::Desktop::DesktopWindowTarget target{nullptr};
    wuc::CompositionPathGeometry blurGeometry{nullptr};
};

FrameSurface::FrameSurface(QScreen *screen, const QColor &color, bool blur, double frame, double frameRadius)
    : d(std::make_unique<Impl>())
{
    auto *ws = screen ? screen->nativeInterface<QNativeInterface::QWindowsScreen>() : nullptr;
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!ws || !GetMonitorInfoW(ws->handle(), &info))
        return;
    const RECT rc = info.rcMonitor;
    const int w = rc.right - rc.left, h = rc.bottom - rc.top;
    d->scale = screen->devicePixelRatio();
    d->blur = blur;
    d->shape = FrameShape{w / d->scale, h / d->scale, frame, frameRadius, 0, 0, 0, 0};

    static const wchar_t *className = L"AzuriaFrameSurface";
    static bool registered = false;
    if (!registered) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = surfaceProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = className;
        RegisterClassExW(&wc);
        registered = true;
    }
    d->hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
                                  | WS_EX_LAYERED | WS_EX_TOPMOST,
                              className, L"", WS_POPUP, rc.left, rc.top, w, h, nullptr, nullptr,
                              GetModuleHandleW(nullptr), nullptr);
    if (!d->hwnd) {
        qWarning("Cadre : création de la fenêtre impossible");
        return;
    }
    SetLayeredWindowAttributes(d->hwnd, 0, 255, LWA_ALPHA);
    if (blur) {
        BOOL on = TRUE;
        DwmSetWindowAttribute(d->hwnd, DWMWA_USE_HOSTBACKDROPBRUSH_, &on, sizeof(on));
    }

    try {
        auto &comp = compositor();
        auto interop = comp.as<ABI::Windows::UI::Composition::Desktop::ICompositorDesktopInterop>();
        winrt::check_hresult(interop->CreateDesktopWindowTarget(
            d->hwnd, FALSE,
            reinterpret_cast<ABI::Windows::UI::Composition::Desktop::IDesktopWindowTarget **>(winrt::put_abi(d->target))));
        auto root = comp.CreateContainerVisual();
        root.RelativeSizeAdjustment({1.f, 1.f});

        if (blur) {
            // Flou sous le cadre et sous le tiroir : sa forme suit l'animation (setBlurDrawer).
            auto backdrop = comp.CreateSpriteVisual();
            backdrop.RelativeSizeAdjustment({1.f, 1.f});
            backdrop.Brush(comp.CreateHostBackdropBrush());
            d->blurGeometry = comp.CreatePathGeometry(toPath(d->shape.scaled(d->scale)));
            backdrop.Clip(comp.CreateGeometricClip(d->blurGeometry));
            root.Children().InsertAtTop(backdrop);
        }
        // La teinte du cadre : forme fixe.
        auto tint = comp.CreateSpriteVisual();
        tint.RelativeSizeAdjustment({1.f, 1.f});
        const QColor c = blur ? QColor(color.red(), color.green(), color.blue(), 217) : color; // 85 %
        tint.Brush(comp.CreateColorBrush(winrt::Windows::UI::Color{uint8_t(c.alpha()), uint8_t(c.red()),
                                                                   uint8_t(c.green()), uint8_t(c.blue())}));
        tint.Clip(comp.CreateGeometricClip(comp.CreatePathGeometry(toPath(d->shape.scaled(d->scale)))));
        root.Children().InsertAtTop(tint);
        d->target.Root(root);
    } catch (const winrt::hresult_error &e) {
        qWarning() << "Cadre : Composition indisponible" << QString::fromWCharArray(e.message().c_str());
        DestroyWindow(d->hwnd);
        d->hwnd = nullptr;
        return;
    }
    SetWindowPos(d->hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
}

FrameSurface::~FrameSurface()
{
    d->target = nullptr;
    if (d->hwnd)
        DestroyWindow(d->hwnd);
}

bool FrameSurface::isValid() const
{
    return d->hwnd != nullptr;
}

void FrameSurface::placeBelow(QQuickWindow *above)
{
    if (!d->hwnd || !above)
        return;
    SetWindowPos(d->hwnd, reinterpret_cast<HWND>(above->winId()), 0, 0, 0, 0,
                 SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
}

void FrameSurface::setBlurDrawer(double drawerX, double drawerWidth, double drawerShown, double drawerRadius)
{
    if (!d->hwnd || !d->blurGeometry)
        return;
    FrameShape s = d->shape;
    s.drawerX = drawerX;
    s.drawerWidth = drawerWidth;
    s.drawerShown = drawerShown;
    s.drawerRadius = drawerRadius;
    d->blurGeometry.Path(toPath(s.scaled(d->scale)));
}

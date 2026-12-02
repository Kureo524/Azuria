#include "framesurface.h"
#include "frameshape.h"

#include <QDebug>

#include <windows.h>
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

winrt::Windows::UI::Color toColor(const QColor &c)
{
    return {uint8_t(c.alpha()), uint8_t(c.red()), uint8_t(c.green()), uint8_t(c.blue())};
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
    wuc::Desktop::DesktopWindowTarget target{nullptr};
    wuc::CompositionColorBrush brush{nullptr};
};

FrameSurface::FrameSurface(const QRect &monitor, double scale, const QColor &color, double frame,
                           double frameRadius, double frameLeft)
    : d(std::make_unique<Impl>())
{
    const int w = monitor.width(), h = monitor.height();
    FrameShape shape{w / scale, h / scale, frame, frameRadius, 0, 0, 0, 0};
    shape.frameLeft = frameLeft;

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
                              className, L"Azuria cadre", WS_POPUP, monitor.left(), monitor.top(), w, h, nullptr,
                              nullptr, GetModuleHandleW(nullptr), nullptr);
    if (!d->hwnd) {
        qWarning("Cadre : création de la fenêtre impossible");
        return;
    }
    SetLayeredWindowAttributes(d->hwnd, 0, 255, LWA_ALPHA);

    try {
        auto &comp = compositor();
        auto interop = comp.as<ABI::Windows::UI::Composition::Desktop::ICompositorDesktopInterop>();
        winrt::check_hresult(interop->CreateDesktopWindowTarget(
            d->hwnd, FALSE,
            reinterpret_cast<ABI::Windows::UI::Composition::Desktop::IDesktopWindowTarget **>(winrt::put_abi(d->target))));
        // La teinte du cadre : une forme fixe, seule la couleur du pinceau change.
        auto tint = comp.CreateSpriteVisual();
        tint.RelativeSizeAdjustment({1.f, 1.f});
        d->brush = comp.CreateColorBrush(toColor(color));
        tint.Brush(d->brush);
        tint.Clip(comp.CreateGeometricClip(comp.CreatePathGeometry(toPath(shape.scaled(scale)))));
        d->target.Root(tint);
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
    d->brush = nullptr;
    d->target = nullptr;
    if (d->hwnd)
        DestroyWindow(d->hwnd);
}

bool FrameSurface::isValid() const
{
    return d->hwnd != nullptr;
}

void FrameSurface::setColor(const QColor &color)
{
    if (d->brush)
        d->brush.Color(toColor(color));
}

void FrameSurface::setVisible(bool visible)
{
    if (d->hwnd)
        ShowWindow(d->hwnd, visible ? SW_SHOWNOACTIVATE : SW_HIDE);
}

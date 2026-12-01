#include "blursurface.h"

#include <QDebug>
#include <QQuickWindow>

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
#include <winrt/Windows.UI.Composition.h>
#include <winrt/Windows.UI.Composition.Desktop.h>

namespace wuc = winrt::Windows::UI::Composition;

namespace {

constexpr DWORD DWMWA_USE_HOSTBACKDROPBRUSH_ = 17;

// Composition exige une DispatcherQueue sur le fil qui crée le Compositor (ici le fil principal de Qt, dont la
// boucle d'événements pompe les messages Win32).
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

winrt::com_ptr<ID2D1Geometry> buildGeometry(const FrameShape &shape)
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
    return path.as<ID2D1Geometry>();
}

LRESULT CALLBACK surfaceProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    if (msg == WM_NCHITTEST)
        return HTTRANSPARENT;
    return DefWindowProcW(hwnd, msg, wp, lp);
}

} // namespace

struct BlurSurface::Impl
{
    QQuickWindow *frame = nullptr;
    HWND hwnd = nullptr;
    wuc::Desktop::DesktopWindowTarget target{nullptr};
    wuc::SpriteVisual sprite{nullptr};
    wuc::CompositionPathGeometry geometry{nullptr};
    bool visible = false;
    bool hasPending = false;
    FrameShape pending;
};

BlurSurface::BlurSurface(QQuickWindow *frameWindow) : d(std::make_unique<Impl>())
{
    d->frame = frameWindow;
    static const wchar_t *className = L"AzuriaBlurSurface";
    static bool registered = false;
    if (!registered) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = surfaceProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = className;
        RegisterClassExW(&wc);
        registered = true;
    }

    RECT rc{};
    GetWindowRect(reinterpret_cast<HWND>(frameWindow->winId()), &rc);
    d->hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
                                  | WS_EX_LAYERED | WS_EX_TOPMOST,
                              className, L"", WS_POPUP, rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top,
                              nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
    if (!d->hwnd) {
        qWarning("Fenêtre de flou : création impossible");
        return;
    }
    SetLayeredWindowAttributes(d->hwnd, 0, 255, LWA_ALPHA);
    BOOL on = TRUE;
    DwmSetWindowAttribute(d->hwnd, DWMWA_USE_HOSTBACKDROPBRUSH_, &on, sizeof(on));

    try {
        auto &comp = compositor();
        auto interop = comp.as<ABI::Windows::UI::Composition::Desktop::ICompositorDesktopInterop>();
        winrt::check_hresult(interop->CreateDesktopWindowTarget(
            d->hwnd, FALSE,
            reinterpret_cast<ABI::Windows::UI::Composition::Desktop::IDesktopWindowTarget **>(winrt::put_abi(d->target))));
        d->sprite = comp.CreateSpriteVisual();
        d->sprite.RelativeSizeAdjustment({1.f, 1.f});
        d->sprite.Brush(comp.CreateHostBackdropBrush());
        d->geometry = comp.CreatePathGeometry();
        d->sprite.Clip(comp.CreateGeometricClip(d->geometry));
        d->target.Root(d->sprite);
    } catch (const winrt::hresult_error &e) {
        qWarning() << "Fenêtre de flou : Composition indisponible" << QString::fromWCharArray(e.message().c_str());
        DestroyWindow(d->hwnd);
        d->hwnd = nullptr;
    }
}

BlurSurface::~BlurSurface()
{
    d->target = nullptr;
    if (d->hwnd)
        DestroyWindow(d->hwnd);
}

bool BlurSurface::isValid() const
{
    return d->hwnd != nullptr;
}

void BlurSurface::setShape(const FrameShape &shape)
{
    if (!d->hwnd)
        return;
    const FrameShape px = shape.scaled(d->frame->devicePixelRatio());
    d->geometry.Path(wuc::CompositionPath(winrt::make<GeometrySource>(buildGeometry(px))));
}

void BlurSurface::setPendingShape(const FrameShape &shape)
{
    d->pending = shape;
    d->hasPending = true;
    if (!d->visible)
        applyPendingShape(); // pas encore affiché : rien à synchroniser
}

void BlurSurface::applyPendingShape()
{
    if (!d->hasPending)
        return;
    d->hasPending = false;
    setShape(d->pending);
}

void BlurSurface::setVisible(bool visible)
{
    if (!d->hwnd || visible == d->visible)
        return;
    d->visible = visible;
    if (visible) {
        // Juste sous la fenêtre de cadre : le flou est vu à travers sa surface translucide.
        RECT rc{};
        HWND frame = reinterpret_cast<HWND>(d->frame->winId());
        GetWindowRect(frame, &rc);
        SetWindowPos(d->hwnd, frame, rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top,
                     SWP_NOACTIVATE | SWP_SHOWWINDOW);
    } else {
        ShowWindow(d->hwnd, SW_HIDE);
    }
}

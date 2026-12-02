#include "audio.h"

#include <QMetaObject>
#include <QPointer>

#include <windows.h>
#include <objbase.h>
#include <propkeydef.h>
#include <endpointvolume.h>
#include <functiondiscoverykeys_devpkey.h>
#include <mmdeviceapi.h>

namespace azuria {

namespace {

template <typename T>
void release(T *&p)
{
    if (p) {
        p->Release();
        p = nullptr;
    }
}

} // namespace

// Les notifications de Windows arrivent sur ses propres fils : on repasse dans le fil du service.
struct AudioCallbacks : public IAudioEndpointVolumeCallback, public IMMNotificationClient
{
    QPointer<AudioService> service;
    LONG refs = 1;

    void post(void (AudioService::*method)())
    {
        QPointer<AudioService> s = service;
        if (s)
            QMetaObject::invokeMethod(s, [s, method] { if (s) (s.data()->*method)(); }, Qt::QueuedConnection);
    }

    // IUnknown
    ULONG STDMETHODCALLTYPE AddRef() override { return InterlockedIncrement(&refs); }
    ULONG STDMETHODCALLTYPE Release() override
    {
        const ULONG r = InterlockedDecrement(&refs);
        if (r == 0)
            delete this;
        return r;
    }
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void **out) override
    {
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IAudioEndpointVolumeCallback))
            *out = static_cast<IAudioEndpointVolumeCallback *>(this);
        else if (riid == __uuidof(IMMNotificationClient))
            *out = static_cast<IMMNotificationClient *>(this);
        else {
            *out = nullptr;
            return E_NOINTERFACE;
        }
        AddRef();
        return S_OK;
    }

    // Volume ou coupure changés (par nous, une touche du clavier, le mélangeur de Windows…).
    HRESULT STDMETHODCALLTYPE OnNotify(PAUDIO_VOLUME_NOTIFICATION_DATA) override
    {
        post(&AudioService::refresh);
        return S_OK;
    }

    // Périphérique par défaut changé, ou branché/débranché : on reprend les périphériques par défaut.
    HRESULT STDMETHODCALLTYPE OnDefaultDeviceChanged(EDataFlow, ERole role, LPCWSTR) override
    {
        if (role == eConsole)
            post(&AudioService::attach);
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE OnDeviceStateChanged(LPCWSTR, DWORD) override { return S_OK; }
    HRESULT STDMETHODCALLTYPE OnDeviceAdded(LPCWSTR) override { return S_OK; }
    HRESULT STDMETHODCALLTYPE OnDeviceRemoved(LPCWSTR) override { return S_OK; }
    HRESULT STDMETHODCALLTYPE OnPropertyValueChanged(LPCWSTR, const PROPERTYKEY) override { return S_OK; }
};

struct AudioService::Private
{
    IMMDeviceEnumerator *enumerator = nullptr;
    IAudioEndpointVolume *output = nullptr;
    IAudioEndpointVolume *mic = nullptr;
    AudioCallbacks *callbacks = nullptr;
};

AudioService::AudioService(QObject *parent) : QObject(parent), d(new Private)
{
    d->callbacks = new AudioCallbacks;
    d->callbacks->service = this;
    if (SUCCEEDED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&d->enumerator))))
        d->enumerator->RegisterEndpointNotificationCallback(d->callbacks);
    attach();
}

AudioService::~AudioService()
{
    detach();
    if (d->enumerator) {
        d->enumerator->UnregisterEndpointNotificationCallback(d->callbacks);
        release(d->enumerator);
    }
    d->callbacks->service = nullptr;
    d->callbacks->Release();
    delete d;
}

bool AudioService::available() const
{
    return d->output != nullptr;
}

bool AudioService::micAvailable() const
{
    return d->mic != nullptr;
}

void AudioService::detach()
{
    if (d->output) {
        d->output->UnregisterControlChangeNotify(d->callbacks);
        release(d->output);
    }
    if (d->mic) {
        d->mic->UnregisterControlChangeNotify(d->callbacks);
        release(d->mic);
    }
}

void AudioService::attach()
{
    detach();
    m_output.clear();
    if (!d->enumerator) {
        refresh();
        return;
    }
    auto open = [this](EDataFlow flow, IAudioEndpointVolume **out, QString *name) {
        IMMDevice *device = nullptr;
        if (FAILED(d->enumerator->GetDefaultAudioEndpoint(flow, eConsole, &device)))
            return;
        if (SUCCEEDED(device->Activate(__uuidof(IAudioEndpointVolume), CLSCTX_ALL, nullptr,
                                       reinterpret_cast<void **>(out))))
            (*out)->RegisterControlChangeNotify(d->callbacks);
        if (name) {
            IPropertyStore *props = nullptr;
            if (SUCCEEDED(device->OpenPropertyStore(STGM_READ, &props))) {
                PROPVARIANT value;
                PropVariantInit(&value);
                if (SUCCEEDED(props->GetValue(PKEY_Device_FriendlyName, &value)) && value.vt == VT_LPWSTR)
                    *name = QString::fromWCharArray(value.pwszVal);
                PropVariantClear(&value);
                props->Release();
            }
        }
        device->Release();
    };
    open(eRender, &d->output, &m_output);
    open(eCapture, &d->mic, nullptr);
    refresh();
}

void AudioService::refresh()
{
    float level = 0;
    BOOL mute = FALSE;
    qreal volume = 0, micVolume = 0;
    bool muted = false, micMuted = false;
    if (d->output && SUCCEEDED(d->output->GetMasterVolumeLevelScalar(&level)))
        volume = level;
    if (d->output && SUCCEEDED(d->output->GetMute(&mute)))
        muted = mute;
    if (d->mic && SUCCEEDED(d->mic->GetMasterVolumeLevelScalar(&level)))
        micVolume = level;
    if (d->mic && SUCCEEDED(d->mic->GetMute(&mute)))
        micMuted = mute;
    m_volume = volume;
    m_muted = muted;
    m_micVolume = micVolume;
    m_micMuted = micMuted;
    emit changed();
}

void AudioService::setVolume(qreal volume)
{
    if (d->output)
        d->output->SetMasterVolumeLevelScalar(float(qBound(0.0, volume, 1.0)), nullptr);
}

void AudioService::setMuted(bool muted)
{
    if (d->output)
        d->output->SetMute(muted, nullptr);
}

void AudioService::setMicVolume(qreal volume)
{
    if (d->mic)
        d->mic->SetMasterVolumeLevelScalar(float(qBound(0.0, volume, 1.0)), nullptr);
}

void AudioService::setMicMuted(bool muted)
{
    if (d->mic)
        d->mic->SetMute(muted, nullptr);
}

} // namespace azuria

#include "network.h"

#include <QPointer>

#include <winsock2.h>
#include <windows.h>
#include <iphlpapi.h>
#include <netlistmgr.h>
#include <ocidl.h>
#include <wlanapi.h>

#include <atomic>

namespace azuria {

namespace {

// Reçoit ConnectivityChanged de Windows (dans le fil principal, appartement STA de Qt) et relit l'état.
class Sink : public INetworkListManagerEvents
{
public:
    explicit Sink(NetworkService *service) : m_service(service) {}

    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void **out) override
    {
        if (riid == IID_IUnknown || riid == IID_INetworkListManagerEvents) {
            *out = static_cast<INetworkListManagerEvents *>(this);
            AddRef();
            return S_OK;
        }
        *out = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return ++m_refs; }
    ULONG STDMETHODCALLTYPE Release() override
    {
        const ULONG r = --m_refs;
        if (r == 0)
            delete this;
        return r;
    }
    HRESULT STDMETHODCALLTYPE ConnectivityChanged(NLM_CONNECTIVITY) override
    {
        if (m_service)
            QMetaObject::invokeMethod(m_service.data(), &NetworkService::refresh, Qt::QueuedConnection);
        return S_OK;
    }

private:
    QPointer<NetworkService> m_service;
    std::atomic<ULONG> m_refs{1};
};

// Notification WLAN : arrive dans un fil de Windows, on relit dans le fil principal.
void WINAPI onWlan(PWLAN_NOTIFICATION_DATA data, PVOID context)
{
    if (!data)
        return;
    const bool relevant = (data->NotificationSource == WLAN_NOTIFICATION_SOURCE_MSM
                           && (data->NotificationCode == wlan_notification_msm_signal_quality_change
                               || data->NotificationCode == wlan_notification_msm_connected
                               || data->NotificationCode == wlan_notification_msm_disconnected))
                          || (data->NotificationSource == WLAN_NOTIFICATION_SOURCE_ACM
                              && (data->NotificationCode == wlan_notification_acm_connection_complete
                                  || data->NotificationCode == wlan_notification_acm_disconnected));
    if (relevant)
        QMetaObject::invokeMethod(static_cast<NetworkService *>(context), &NetworkService::refresh,
                                  Qt::QueuedConnection);
}

} // namespace

struct NetworkService::Impl
{
    INetworkListManager *manager = nullptr;
    IConnectionPoint *point = nullptr;
    DWORD cookie = 0;
    HANDLE wlan = nullptr;
};

NetworkService::NetworkService(QObject *parent) : QObject(parent), d(new Impl)
{
    if (SUCCEEDED(CoCreateInstance(CLSID_NetworkListManager, nullptr, CLSCTX_ALL, IID_PPV_ARGS(&d->manager)))) {
        IConnectionPointContainer *container = nullptr;
        if (SUCCEEDED(d->manager->QueryInterface(IID_PPV_ARGS(&container)))) {
            if (SUCCEEDED(container->FindConnectionPoint(IID_INetworkListManagerEvents, &d->point))) {
                Sink *sink = new Sink(this);
                if (FAILED(d->point->Advise(sink, &d->cookie)))
                    d->cookie = 0;
                sink->Release(); // le point de connexion garde sa référence
            }
            container->Release();
        }
    }
    DWORD version = 0;
    if (WlanOpenHandle(2, nullptr, &version, &d->wlan) == ERROR_SUCCESS)
        WlanRegisterNotification(d->wlan, WLAN_NOTIFICATION_SOURCE_ACM | WLAN_NOTIFICATION_SOURCE_MSM, TRUE,
                                 onWlan, this, nullptr, nullptr);
    else
        d->wlan = nullptr;
    refresh();
}

NetworkService::~NetworkService()
{
    if (d->wlan) {
        WlanRegisterNotification(d->wlan, WLAN_NOTIFICATION_SOURCE_NONE, TRUE, nullptr, nullptr, nullptr, nullptr);
        WlanCloseHandle(d->wlan, nullptr);
    }
    if (d->point) {
        if (d->cookie)
            d->point->Unadvise(d->cookie);
        d->point->Release();
    }
    if (d->manager)
        d->manager->Release();
    delete d;
}

void NetworkService::refresh()
{
    bool connected = false, internet = false, wifi = false;
    QString ssid;
    int signal = 0;
    if (d->manager) {
        NLM_CONNECTIVITY c = NLM_CONNECTIVITY_DISCONNECTED;
        if (SUCCEEDED(d->manager->GetConnectivity(&c))) {
            internet = c & (NLM_CONNECTIVITY_IPV4_INTERNET | NLM_CONNECTIVITY_IPV6_INTERNET);
            connected = internet || (c & (NLM_CONNECTIVITY_IPV4_LOCALNETWORK | NLM_CONNECTIVITY_IPV6_LOCALNETWORK
                                          | NLM_CONNECTIVITY_IPV4_SUBNET | NLM_CONNECTIVITY_IPV6_SUBNET));
        }
    }
    // Wi-Fi connecté : nom et qualité du signal de la connexion en cours.
    if (d->wlan) {
        PWLAN_INTERFACE_INFO_LIST list = nullptr;
        if (WlanEnumInterfaces(d->wlan, nullptr, &list) == ERROR_SUCCESS && list) {
            for (DWORD i = 0; i < list->dwNumberOfItems && !wifi; ++i) {
                const WLAN_INTERFACE_INFO &info = list->InterfaceInfo[i];
                if (info.isState != wlan_interface_state_connected)
                    continue;
                PWLAN_CONNECTION_ATTRIBUTES attr = nullptr;
                DWORD size = 0;
                if (WlanQueryInterface(d->wlan, &info.InterfaceGuid, wlan_intf_opcode_current_connection, nullptr,
                                       &size, reinterpret_cast<PVOID *>(&attr), nullptr) == ERROR_SUCCESS && attr) {
                    const DOT11_SSID &s = attr->wlanAssociationAttributes.dot11Ssid;
                    ssid = QString::fromUtf8(reinterpret_cast<const char *>(s.ucSSID), int(s.uSSIDLength));
                    signal = int(attr->wlanAssociationAttributes.wlanSignalQuality);
                    wifi = true;
                    WlanFreeMemory(attr);
                }
            }
            WlanFreeMemory(list);
        }
    }
    // Connecté par câble ET par Wi-Fi : on montre le Wi-Fi seulement s'il n'y a pas de câble actif.
    if (wifi && connected) {
        ULONG size = 0;
        GetAdaptersAddresses(AF_UNSPEC, GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS,
                             nullptr, nullptr, &size);
        QByteArray buffer(int(size), Qt::Uninitialized);
        auto *adapters = reinterpret_cast<PIP_ADAPTER_ADDRESSES>(buffer.data());
        if (size && GetAdaptersAddresses(AF_UNSPEC, GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST
                                                        | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS,
                                         nullptr, adapters, &size) == NO_ERROR) {
            for (auto *a = adapters; a; a = a->Next)
                if (a->IfType == IF_TYPE_ETHERNET_CSMACD && a->OperStatus == IfOperStatusUp && a->FirstGatewayAddress)
                    wifi = false;
        }
        if (!wifi) {
            ssid.clear();
            signal = 0;
        }
    }
    if (connected == m_connected && internet == m_internet && wifi == m_wifi && ssid == m_ssid
        && signal == m_signal)
        return;
    m_connected = connected;
    m_internet = internet;
    m_wifi = wifi;
    m_ssid = ssid;
    m_signal = signal;
    emit changed();
}

} // namespace azuria

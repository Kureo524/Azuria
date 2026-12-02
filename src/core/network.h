#pragma once

#include <QObject>
#include <QString>

// État du réseau pour la barre (docs/plan-refonte.md, phase 4), sans sondage (§0.3) :
// - connecté ou non, à Internet ou seulement au réseau local : INetworkListManagerEvents (COM, documenté) ;
// - Wi-Fi ou câble, nom du réseau et qualité du signal : notifications WLAN (WlanRegisterNotification).
namespace azuria {

class NetworkService : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool connected READ connected NOTIFY changed)
    Q_PROPERTY(bool internet READ internet NOTIFY changed)
    Q_PROPERTY(bool wifi READ wifi NOTIFY changed)
    Q_PROPERTY(QString ssid READ ssid NOTIFY changed)
    // Qualité du signal Wi-Fi, de 0 à 100.
    Q_PROPERTY(int signal READ signal NOTIFY changed)

public:
    explicit NetworkService(QObject *parent = nullptr);
    ~NetworkService() override;

    bool connected() const { return m_connected; }
    bool internet() const { return m_internet; }
    bool wifi() const { return m_wifi; }
    QString ssid() const { return m_ssid; }
    int signal() const { return m_signal; }

    void refresh();

signals:
    void changed();

private:
    struct Impl;
    Impl *d;
    bool m_connected = false;
    bool m_internet = false;
    bool m_wifi = false;
    QString m_ssid;
    int m_signal = 0;
};

} // namespace azuria

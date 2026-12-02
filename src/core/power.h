#pragma once

#include <QObject>

// Batterie et alimentation, suivies par les notifications de Windows (RegisterPowerSettingNotification sur une
// fenêtre de messages à nous), sans sondage.
namespace azuria {

class PowerService : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool hasBattery READ hasBattery NOTIFY changed)
    Q_PROPERTY(int percent READ percent NOTIFY changed)
    Q_PROPERTY(bool pluggedIn READ pluggedIn NOTIFY changed)
    Q_PROPERTY(bool charging READ charging NOTIFY changed)

public:
    explicit PowerService(QObject *parent = nullptr);
    ~PowerService() override;

    bool hasBattery() const { return m_hasBattery; }
    int percent() const { return m_percent; }
    bool pluggedIn() const { return m_pluggedIn; }
    bool charging() const { return m_charging; }

    void refresh();

signals:
    void changed();

private:
    void *m_window = nullptr;
    void *m_notifications[2] = {nullptr, nullptr};
    bool m_hasBattery = false;
    int m_percent = 100;
    bool m_pluggedIn = true;
    bool m_charging = false;
};

} // namespace azuria

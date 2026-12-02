#pragma once

#include <QObject>
#include <QString>

// Son : volume et coupure de la sortie et du micro par défaut, et nom de la sortie. Suivi par les notifications
// de Windows (IAudioEndpointVolumeCallback, IMMNotificationClient), jamais par sondage : l'ancien shell interrogeait
// le volume toutes les 200 ms en recréant ses objets COM (spécification fonctionnelle : src/Azuria.Shell/Native/
// Audio.cs).
namespace azuria {

class AudioService : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool available READ available NOTIFY changed)
    Q_PROPERTY(qreal volume READ volume WRITE setVolume NOTIFY changed)
    Q_PROPERTY(bool muted READ muted WRITE setMuted NOTIFY changed)
    Q_PROPERTY(QString output READ output NOTIFY changed)
    Q_PROPERTY(bool micAvailable READ micAvailable NOTIFY changed)
    Q_PROPERTY(qreal micVolume READ micVolume WRITE setMicVolume NOTIFY changed)
    Q_PROPERTY(bool micMuted READ micMuted WRITE setMicMuted NOTIFY changed)

public:
    explicit AudioService(QObject *parent = nullptr);
    ~AudioService() override;

    bool available() const;
    qreal volume() const { return m_volume; }
    bool muted() const { return m_muted; }
    QString output() const { return m_output; }
    bool micAvailable() const;
    qreal micVolume() const { return m_micVolume; }
    bool micMuted() const { return m_micMuted; }

    void setVolume(qreal volume);
    void setMuted(bool muted);
    void setMicVolume(qreal volume);
    void setMicMuted(bool muted);

signals:
    void changed();

private:
    friend struct AudioCallbacks;
    void attach();   // (re)prend les périphériques par défaut
    void detach();
    void refresh();  // relit volumes et coupures (après une notification)

    struct Private;
    Private *d;
    qreal m_volume = 0;
    bool m_muted = false;
    QString m_output;
    qreal m_micVolume = 0;
    bool m_micMuted = false;
};

} // namespace azuria

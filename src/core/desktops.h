#pragma once

#include <QByteArray>
#include <QList>
#include <QObject>
#include <QStringList>

class QTimer;
class QWinEventNotifier;

// Bureaux virtuels de Windows : nombre, bureau courant et noms, lus dans le registre de l'Explorateur et suivis par
// RegNotifyChangeKeyValue (l'ancien shell relisait le registre toutes les 500 ms). Spécification fonctionnelle :
// src/Azuria.Shell/Native/VirtualDesktops.cs.
namespace azuria {

namespace desktops {

// Identifiants (GUID binaires de 16 octets) d'une valeur VirtualDesktopIDs, et position du courant (-1 si absent).
QList<QByteArray> splitIds(const QByteArray &ids);
int indexOf(const QList<QByteArray> &ids, const QByteArray &current);

} // namespace desktops

class DesktopsService : public QObject
{
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY changed)
    Q_PROPERTY(int current READ current NOTIFY changed)
    Q_PROPERTY(QStringList names READ names NOTIFY changed)

public:
    explicit DesktopsService(QObject *parent = nullptr);
    ~DesktopsService() override;

    int count() const { return m_names.size(); }
    int current() const { return m_current; }
    QStringList names() const { return m_names; }
    // Identifiants (GUID binaires) des bureaux, dans l'ordre.
    QList<QByteArray> ids() const { return m_ids; }

    // Va au bureau `index` (0 = premier), directement, en créant les bureaux qui manquent. Windows n'offre pas d'API
    // documentée pour changer de bureau, mais activer une fenêtre d'un autre bureau y emmène : on active la fenêtre
    // d'appli la plus haute du bureau cible, ou, s'il est vide, une fenêtre invisible à nous qu'on y a déplacée
    // (IVirtualDesktopManager::MoveWindowToDesktop, API documentée, nos fenêtres seulement). En dernier recours, le
    // raccourci de Windows (Ctrl+Win+flèche, un bureau à la fois). Jamais pendant un jeu : à l'appelant de le vérifier.
    Q_INVOKABLE void switchTo(int index);

signals:
    void changed();

private:
    void refresh();
    void arm();
    bool activateWindowOn(const QByteArray &id);
    void jumpWithHelper(int index);
    void helperTick();
    void releaseHelper();
    void sendKeys(int index);

    void *m_helper = nullptr;        // fenêtre d'aide (1 px, transparente, sans clic)
    QTimer *m_helperTimer = nullptr; // attend que Windows lui donne une vue de bureau (~16 ms)
    int m_helperTarget = -1;         // bureau visé par la fenêtre d'aide, -1 si aucun
    int m_helperTries = 0;
    bool m_helperActivated = false; // activée : on attend que le bureau change
    void *m_key = nullptr;
    void *m_event = nullptr;
    QWinEventNotifier *m_notifier = nullptr;
    QStringList m_names;
    QList<QByteArray> m_ids;
    int m_current = 0;
};

} // namespace azuria

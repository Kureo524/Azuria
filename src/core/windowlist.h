#pragma once

#include <QImage>
#include <QList>
#include <QObject>
#include <QString>
#include <QTimer>

#include "desktops.h"

// Fenêtres ouvertes, pour la barre (docs/plan-refonte.md, phase 4) : la fenêtre active (titre, icône) et les
// bureaux virtuels occupés. Suivi par les WinEvents hors contexte (rien n'est chargé chez les autres), sans
// sondage. Spécification fonctionnelle : src/Azuria.Shell/Native/OpenWindows.cs.
namespace azuria {

class WindowList : public QObject
{
    Q_OBJECT
    // Identifiant de la fenêtre active (pour l'URL de son icône) ; vide si aucune fenêtre d'appli n'est active.
    Q_PROPERTY(QString activeId READ activeId NOTIFY activeChanged)
    Q_PROPERTY(QString activeTitle READ activeTitle NOTIFY activeChanged)
    Q_PROPERTY(QString activeApp READ activeApp NOTIFY activeChanged)
    // Index des bureaux virtuels qui ont au moins une fenêtre d'appli.
    Q_PROPERTY(QList<int> occupied READ occupied NOTIFY occupiedChanged)

public:
    explicit WindowList(DesktopsService *desktops, QObject *parent = nullptr);
    ~WindowList() override;

    QString activeId() const { return m_activeId; }
    QString activeTitle() const { return m_activeTitle; }
    QString activeApp() const { return m_activeApp; }
    QList<int> occupied() const { return m_occupied; }

    // Devant un jeu : crochets retirés, plus rien n'est lu.
    void setSuspended(bool suspended);

    // Icône d'une fenêtre (identifiant de activeId), au plus `size` pixels de côté. Jamais pour un jeu.
    static QImage iconOf(const QString &id, int size);

    // Appelé par les WinEvents (fonction libre).
    void onEvent(quint32 event, quintptr hwnd);

signals:
    void activeChanged();
    void occupiedChanged();

private:
    void updateActive();
    void updateOccupied();
    void hook(bool on);

    DesktopsService *m_desktops;
    QList<void *> m_hooks;
    QTimer m_debounce;
    quintptr m_active = 0;
    QString m_activeId;
    QString m_activeTitle;
    QString m_activeApp;
    QList<int> m_occupied;
    bool m_suspended = false;
};

} // namespace azuria

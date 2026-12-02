#pragma once

#include <QList>
#include <QObject>
#include <QRect>
#include <QTimer>

// Le bureau est-il visible dans une zone de l'écran (aucune fenêtre d'appli par-dessus) ? Sert au visualiseur du
// bureau, qui ne capture le son que s'il est visible (docs/plan-refonte.md, phase 3). Suivi par les WinEvents hors
// contexte (rien n'est chargé chez les autres), sans sondage, et seulement quand quelqu'un le demande.
namespace azuria {

class DesktopView : public QObject
{
    Q_OBJECT

public:
    explicit DesktopView(QObject *parent = nullptr);
    ~DesktopView() override;

    // Suivi en marche (crochets posés) ou arrêté.
    void setWatching(bool watching);
    // Aucune fenêtre d'appli visible ne recouvre `area` (pixels physiques, coordonnées du bureau virtuel).
    Q_INVOKABLE bool uncovered(const QRect &area) const;

    // Appelé par les WinEvents (fonction libre).
    void poke();

signals:
    // Les fenêtres ont bougé : relire uncovered().
    void changed();

private:
    QList<void *> m_hooks;
    QTimer m_debounce;
};

} // namespace azuria

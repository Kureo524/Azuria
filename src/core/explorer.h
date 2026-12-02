#pragma once

#include <QObject>

// Redémarrage de l'Explorateur : Windows diffuse alors le message « TaskbarCreated » à toutes les fenêtres de
// premier niveau (c'est ainsi que les icônes de la zone de notification se réinscrivent). Les barres d'application
// (réservation des bords) et la fenêtre de bureau, rattachée au WorkerW de l'Explorateur, doivent être refaites.
namespace azuria {

class ExplorerWatch : public QObject
{
    Q_OBJECT

public:
    explicit ExplorerWatch(QObject *parent = nullptr);
    ~ExplorerWatch() override;

signals:
    void restarted();

private:
    void *m_hwnd = nullptr;
};

} // namespace azuria

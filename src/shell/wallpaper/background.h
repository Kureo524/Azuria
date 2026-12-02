#pragma once

#include <QObject>
#include <QQuickWindow>
#include <QSize>

// Le peu de Win32 dont la fenêtre de fondu a besoin, exposé au QML sous le nom Background (phase 3). Sur nos
// propres fenêtres seulement : rien n'est chargé dans l'Explorateur (CLAUDE.md, accord du 1er décembre 2026 pour
// placer notre fenêtre de fond dans son WorkerW).
class BackgroundService : public QObject
{
    Q_OBJECT
    // AZURIA_TRACE_FOND=1 (diagnostic) : chaque étape des fondus est écrite dans le journal.
    Q_PROPERTY(bool trace READ trace CONSTANT)

public:
    explicit BackgroundService(QObject *parent = nullptr) : QObject(parent) {}

    bool trace() const { return qEnvironmentVariableIsSet("AZURIA_TRACE_FOND"); }

    // Taille physique de l'écran (pixels), lue chez Windows : les coordonnées logiques de Qt arrondissent.
    Q_INVOKABLE QSize screenPixelSize(QObject *screen) const;
    // Place la fenêtre derrière les icônes du bureau, en plein écran sur l'écran donné. Une fenêtre neuve à chaque
    // fois : masquée puis remontrée, Qt lui réappliquait sa propre géométrie (fond du deuxième écran sur le
    // premier, phase 0). Renvoie faux si la structure de l'Explorateur n'est pas trouvée.
    Q_INVOKABLE bool attachToDesktop(QQuickWindow *window, QObject *screen);
};

#pragma once

#include <QObject>
#include <QQuickWindow>
#include <QRect>
#include <QSize>

class QScreen;

// Le peu de Win32 dont la fenêtre de fondu a besoin, exposé au QML sous le nom Background (phase 3). Sur nos
// propres fenêtres seulement : rien n'est chargé dans l'Explorateur (CLAUDE.md, accord du 1er décembre 2026 pour
// placer notre fenêtre de fond dans son WorkerW).
class BackgroundService : public QObject
{
    Q_OBJECT
    // AZURIA_TRACE_FOND=1 (diagnostic) : chaque étape des fondus est écrite dans le journal.
    Q_PROPERTY(bool trace READ trace CONSTANT)
    Q_PROPERTY(int desktopBand READ desktopBand CONSTANT)

public:
    explicit BackgroundService(QObject *parent = nullptr) : QObject(parent) {}

    bool trace() const { return qEnvironmentVariableIsSet("AZURIA_TRACE_FOND"); }
    int desktopBand() const { return kDesktopBand; }

    // Taille physique de l'écran (pixels), lue chez Windows : les coordonnées logiques de Qt arrondissent.
    Q_INVOKABLE QSize screenPixelSize(QObject *screen) const;
    // Place la fenêtre derrière les icônes du bureau, sur l'écran donné : en plein écran, ou sur la bande du bas de
    // `bandHeight` pixels logiques (fenêtre de bureau : horloge, visualiseur ; une fenêtre Qt porte deux tampons de
    // sa taille). Une fenêtre neuve à chaque fois : masquée puis remontrée, Qt lui réappliquait sa propre géométrie
    // (fond du deuxième écran sur le premier, phase 0). Renvoie faux si la structure de l'Explorateur n'est pas
    // trouvée.
    Q_INVOKABLE bool attachToDesktop(QQuickWindow *window, QObject *screen, qreal bandHeight = 0);
    // La bande du bas de l'écran, en pixels physiques (coordonnées du bureau virtuel).
    Q_INVOKABLE QRect bandRect(QObject *screen, qreal bandHeight) const;
    static QRect bandRect(QScreen *screen, qreal bandHeight);

    // Hauteur de la fenêtre de bureau (pixels logiques) : de quoi loger l'horloge et le visualiseur.
    static constexpr int kDesktopBand = 280;
};

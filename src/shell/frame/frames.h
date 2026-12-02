#pragma once

#include <QObject>
#include <QPointer>
#include <QQuickWindow>
#include <QVariantList>
#include <memory>
#include <unordered_map>
#include <vector>

#include "appbar.h"
#include "config.h"
#include "gameguard.h"
#include "schemeservice.h"

class FrameSurface;
class QScreen;

// Le cadre de chaque écran et ce qui l'entoure (docs/plan-refonte.md, phase 2), exposé au QML sous le nom Frames :
// - par écran, une FrameSurface (le cadre, dessiné par le compositeur) et quatre AppBar qui réservent ses bords ;
// - l'épaisseur et le rayon du cadre (config border.*), la couleur `surface` du schéma ;
// - devant un jeu (GameGuard), tout est masqué et les réservations sont levées ;
// - les fenêtres de tiroir, créées en QML (Frame/Drawer.qml), passent par ici pour leur style Win32, leur
//   position (pixels physiques de l'écran) et leur région (ce qui reçoit la souris).
class FrameService : public QObject
{
    Q_OBJECT
    Q_PROPERTY(qreal thickness READ thickness NOTIFY geometryChanged)
    Q_PROPERTY(qreal rounding READ rounding NOTIFY geometryChanged)
    Q_PROPERTY(bool suspended READ suspended NOTIFY suspendedChanged)
    // Largeur de la barre permanente (bar.width), 0 si elle n'est pas permanente (bar.persistent).
    Q_PROPERTY(qreal barWidth READ barWidth NOTIFY geometryChanged)
    // Nombre de bureaux affichés dans la barre (bar.workspaces).
    Q_PROPERTY(int workspaces READ workspaces NOTIFY geometryChanged)

public:
    FrameService(azuria::Config *config, SchemeService *scheme, azuria::GameGuard *game,
                 QObject *parent = nullptr);
    ~FrameService() override;

    qreal thickness() const { return m_thickness; }
    qreal rounding() const { return m_rounding; }
    bool suspended() const { return m_suspended; }
    qreal barWidth() const;
    int workspaces() const { return m_workspaces; }
    // La barre est sur cet écran (l'écran principal, si elle est permanente).
    Q_INVOKABLE bool isBarScreen(QObject *screen) const;
    // Fenêtre de la barre : mêmes styles qu'un tiroir (jamais activée, toujours au-dessus), posée sur le bord gauche
    // de l'écran, pleine hauteur, en pixels physiques.
    Q_INVOKABLE void placeBar(QQuickWindow *window, QObject *screen);

    // Fenêtre de tiroir : hors barre des tâches et d'Alt+Tab, jamais activée, toujours au-dessus. Masquée quand le
    // tiroir est rangé (elle rend alors sa mémoire graphique) ; un déclencheur natif la remplace sur la bande du
    // cadre et émet `triggered` quand le curseur y entre. `warm` : la fenêtre garde son périphérique graphique une
    // fois masquée (ouverture immédiate, ~14 Mo), pour les tiroirs qui s'ouvrent au survol.
    Q_INVOKABLE void prepareDrawer(QQuickWindow *window, bool warm);
    // Place la fenêtre contre le bord `edge` ("top", "bottom", "left", "right") de l'écran, à `along` pixels
    // logiques du début de ce bord (gauche ou haut). Calculé en pixels physiques depuis le rectangle de l'écran
    // (HMONITOR) : les coordonnées logiques de Qt arrondissent et laissaient un pixel d'écart sur les bords
    // droit et bas à 125 et 150 %. `trigger` : la bande déclencheur, en pixels logiques de la fenêtre.
    Q_INVOKABLE void placeDrawer(QQuickWindow *window, QObject *screen, const QString &edge, qreal along,
                                 const QRectF &trigger);
    // Zone qui reçoit la souris : union de rectangles (`rect` QML) en pixels logiques de la fenêtre.
    // Ailleurs, les clics vont aux fenêtres de dessous.
    Q_INVOKABLE void setInputShape(QQuickWindow *window, const QVariantList &rects);
    // Le curseur est dans le rectangle de la fenêtre (lu chez Windows : Qt ne sait le dire qu'après un mouvement).
    Q_INVOKABLE bool cursorInside(QQuickWindow *window) const;

    // Refait cadres et réservations (redémarrage de l'Explorateur, qui a oublié nos barres d'application).
    void reattach() { scheduleRebuild(); }

    // Ouvre ou range le tiroir `panel` de l'écran sous le curseur (commande `azuria shell toggle`, logo de la barre).
    Q_INVOKABLE void toggle(const QString &panel);

signals:
    void geometryChanged();
    void suspendedChanged();
    // Pour les tiroirs : `x`, `y` = coin haut gauche (logique) de l'écran visé.
    void toggleRequested(const QString &panel, int x, int y);
    // Le curseur vient d'entrer dans la bande déclencheur du tiroir rangé `window`.
    void triggered(QQuickWindow *window);
    // Les bandes réservées ont changé (écrans, épaisseur, jeu) : la zone de travail de Windows aussi.
    void workAreaChanged();

private:
    struct Monitor;
    struct Trigger;
    void updateTrigger(QQuickWindow *window);
    void traceFrames(QQuickWindow *window);
    void readConfig();
    void scheduleRebuild();
    void rebuild();
    void reserve();
    void updateSuspended();
    QColor frameColor() const;

    azuria::Config *m_config;
    SchemeService *m_scheme;
    azuria::GameGuard *m_game;
    std::vector<std::unique_ptr<Monitor>> m_monitors;
    std::unordered_map<QQuickWindow *, std::unique_ptr<Trigger>> m_triggers;
    qreal m_thickness = 10;
    qreal m_rounding = 25;
    bool m_barPersistent = true;
    qreal m_barWidth = 48;
    int m_workspaces = 5;
    bool m_suspended = false;
    bool m_rebuildPending = false;
    bool m_reservePending = false;
};

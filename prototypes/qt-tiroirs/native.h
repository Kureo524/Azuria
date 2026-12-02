#pragma once

#include <QObject>
#include <QQmlEngine>
#include <QVariantList>
#include <QStringList>

#include <QHash>
#include <QColor>
#include <QEasingCurve>
#include <QQuickWindow>

class FrameSurface;
class QScreen;

// Le peu de Win32 dont le banc d'essai a besoin, exposé au QML. Tout passe par des API documentées, sur nos
// propres fenêtres : aucune injection, aucun pilote (CLAUDE.md).
class Native : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

    Q_PROPERTY(QString stats READ stats NOTIFY statsChanged)
    Q_PROPERTY(int framesRendered READ framesRendered NOTIFY statsChanged)

public:
    explicit Native(QObject *parent = nullptr);

    // Ressort M3 Expressive (spécification publique) en courbe d'easing, et sa durée de stabilisation en ms.
    // Noms : spatialFast (raideur 1400, amortissement 0,9), spatialDefault (700 ; 0,9), spatialSlow (300 ; 0,9),
    // effectsFast (3800 ; 1), effectsDefault (1600 ; 1), effectsSlow (800 ; 1).
    Q_INVOKABLE QEasingCurve spring(const QString &name) const;
    Q_INVOKABLE int springDuration(const QString &name) const;

    // Masquée, la fenêtre rend ses ressources graphiques (chaîne d'échange, graphe de scène).
    Q_INVOKABLE void releaseWhenHidden(QQuickWindow *window);

    // Fenêtre de tiroir : hors barre des tâches et d'Alt+Tab, jamais activée, toujours au-dessus.
    Q_INVOKABLE void prepareOverlay(QQuickWindow *window);

    // Zone cliquable (et visible) de la fenêtre : union de rectangles {x, y, width, height} en pixels logiques de
    // la fenêtre. Ailleurs, les clics vont aux fenêtres de dessous.
    Q_INVOKABLE void setInputShape(QQuickWindow *window, const QVariantList &rects);

    // Cadre de l'écran de cette fenêtre de tiroir, dessiné par le compositeur (FrameSurface), placé juste sous elle.
    Q_INVOKABLE void showFrame(QQuickWindow *drawerWindow, const QColor &color, bool blur, qreal frame,
                               qreal frameRadius);
    // Mode transparent : forme du flou sous le tiroir (pixels logiques de l'écran), appliquée à la prochaine image
    // présentée par la fenêtre de tiroir.
    Q_INVOKABLE void updateFrameBlur(QQuickWindow *drawerWindow, qreal drawerX, qreal drawerWidth, qreal drawerShown,
                                     qreal drawerRadius);

    // Fenêtre de fond : placée derrière les icônes du bureau, dans le WorkerW de l'Explorateur (accord du
    // propriétaire, 1er déc. 2026). Renvoie la structure trouvée, ou une chaîne vide en cas d'échec.
    // `full` : plein écran (pendant un fondu) ; sinon réduite à 1 pixel (au repos). L'écran est passé explicitement.
    Q_INVOKABLE QString attachToDesktop(QQuickWindow *window, QObject *screen, bool full);
    // Taille physique de l'écran (pixels), lue chez Windows.
    Q_INVOKABLE QSize screenPixelSize(QObject *screen) const;

    // Donne aussi le fond à Windows, pour tous les bureaux virtuels et l'écran de verrouillage : pendant
    // l'animation de changement de bureau (Ctrl+Win+flèche), c'est le fond de Windows qui s'affiche. En tâche de
    // fond, une fois par changement de fond (jamais à l'aperçu).
    Q_INVOKABLE void setSystemWallpaper(const QString &url);

    // Les images du dossier Images\Wallpapers (ou Images\Wallpaper), en URL file:///.
    Q_INVOKABLE QStringList wallpapers() const;

    // Compte des images rendues par une fenêtre (pour vérifier qu'on ne rend rien au repos).
    Q_INVOKABLE void watchFrames(QQuickWindow *window);

    QString stats() const { return m_stats; }
    int framesRendered() const { return m_frames; }

signals:
    void statsChanged();
    // Windows affiche désormais ce fond (setSystemWallpaper terminé).
    void systemWallpaperApplied(const QString &url);

private:
    void refreshStats();

    struct FrameEntry { FrameSurface *surface = nullptr; bool pending = false; qreal x = 0, w = 0, shown = 0, r = 0; };
    QHash<QQuickWindow *, FrameEntry> m_frameSurfaces;
    QString m_stats;
    int m_frames = 0;
    quint64 m_lastCpu = 0;
    qint64 m_lastWall = 0;
};

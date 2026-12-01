#pragma once

#include <QObject>
#include <QQmlEngine>
#include <QVariantList>
#include <QStringList>

#include <QHash>
#include <QQuickWindow>

class BlurSurface;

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

    // Fait partager à la fenêtre un seul périphérique D3D11 pour tout le processus (à appeler avant le premier
    // affichage). Sans cela, chaque fenêtre crée le sien (~15–20 Mo chacun).
    Q_INVOKABLE void shareGraphicsDevice(QQuickWindow *window);

    // Fenêtre de cadre : hors barre des tâches et d'Alt+Tab, jamais activée, toujours au-dessus.
    Q_INVOKABLE void prepareOverlay(QQuickWindow *window);

    // Zone cliquable de la fenêtre de cadre : tout l'écran moins le trou du cadre (rectangle arrondi), plus les
    // rectangles des tiroirs (x, y, width, height, radius), en pixels logiques. Le reste laisse passer les clics.
    Q_INVOKABLE void setInputShape(QQuickWindow *window, qreal frame, qreal frameRadius, const QVariantList &drawers);

    // Fenêtre de fond : placée derrière les icônes du bureau, dans le WorkerW de l'Explorateur (accord du
    // propriétaire, 1er déc. 2026). Renvoie la structure trouvée, ou une chaîne vide en cas d'échec.
    Q_INVOKABLE QString attachToDesktop(QQuickWindow *window);

    // Les images du dossier Images\Wallpapers (ou Images\Wallpaper), en URL file:///.
    Q_INVOKABLE QStringList wallpapers() const;

    // Compte des images rendues par une fenêtre (pour vérifier qu'on ne rend rien au repos).
    Q_INVOKABLE void watchFrames(QQuickWindow *window);

    // Forme du cadre + tiroir (voir FrameShape), en chemin SVG pour PathSvg. Pixels logiques.
    Q_INVOKABLE QString framePath(qreal width, qreal height, qreal frame, qreal frameRadius, qreal drawerX,
                                  qreal drawerWidth, qreal drawerShown, qreal drawerRadius) const;

    // Flou sous la fenêtre de cadre, à la même forme. `enabled` faux : le flou est masqué.
    Q_INVOKABLE void updateBlur(QQuickWindow *window, bool enabled, qreal frame, qreal frameRadius, qreal drawerX,
                                qreal drawerWidth, qreal drawerShown, qreal drawerRadius);

    QString stats() const { return m_stats; }
    int framesRendered() const { return m_frames; }

signals:
    void statsChanged();

private:
    void refreshStats();

    QHash<QQuickWindow *, BlurSurface *> m_blurs;
    QString m_stats;
    int m_frames = 0;
    quint64 m_lastCpu = 0;
    qint64 m_lastWall = 0;
};

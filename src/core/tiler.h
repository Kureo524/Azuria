#pragma once

#include <QColor>
#include <QElapsedTimer>
#include <QEasingCurve>
#include <QHash>
#include <QList>
#include <QObject>
#include <QRect>
#include <QSet>
#include <QSize>
#include <QTimer>
#include <atomic>
#include <thread>

#include "config.h"
#include "gameguard.h"
#include "standins.h"

// Pavage des fenêtres (docs/plan-refonte.md, phase 2). Porté du premier Azuria (src/Azuria.Shell/Native/Tiler.cs),
// même logique ; les sondages sont remplacés par des événements (§0.3).
//
// Sur chaque écran, les fenêtres d'applis remplissent la zone de travail (l'intérieur du cadre), avec une marge
// contre le cadre et un espace entre elles, en spirale (tiling::dwindle). Ordre d'arrivée conservé. Le glissé ne
// sert qu'à réordonner un écran : une fenêtre lâchée sur une autre du même écran échange sa place avec elle ;
// lâchée ailleurs, elle revient à sa place. Seule sur son écran, elle ne se glisse pas. Un redimensionnement à la
// main est annulé. L'aimantation de Windows (Snap) est coupée tant que le pavage est actif.
//
// Seules les fenêtres « normales » sont pavées : redimensionnables, avec un bouton agrandir, sans propriétaire,
// pas toujours au-dessus, pas réduites. Une fenêtre agrandie à la main est laissée telle quelle ; une fenêtre qui
// s'ouvre agrandie rejoint le pavage. Une fenêtre pavée qui passe en plein écran garde sa case. Une fenêtre trop
// grande pour sa case (taille minimale de l'appli) devient flottante : centrée par-dessus, puis libre.
//
// La fenêtre active prend un contour de la couleur `primary` du schéma (DWMWA_BORDER_COLOR). Le focus suit la
// souris (option) : le curseur qui se pose 100 ms sur une fenêtre d'appli l'active.
//
// Garde-fous Vanguard (CLAUDE.md) : on ne fait que lire la position des fenêtres et les déplacer avec les API
// documentées. Les notifications viennent de SetWinEventHook hors contexte : rien n'est chargé dans les autres
// processus. Aucun jeu n'est touché, et tout s'arrête (crochets retirés) tant qu'un jeu ou une appli plein écran
// est au premier plan.
namespace azuria {

class Tiler : public QObject
{
    Q_OBJECT

public:
    Tiler(Config *config, GameGuard *game, QObject *parent = nullptr);
    ~Tiler() override;

    // Couleur du contour de la fenêtre active.
    void setBorderColor(const QColor &color);
    // La zone de travail ou les écrans ont changé (cadre reconstruit, réservations) : tout se recale.
    void relayout();

    // Appelé par les WinEvents (fonction libre).
    void onEvent(quint32 event, quintptr hwnd, long idObject, long idChild);

private:
    struct Move { quintptr h; QRect from, to; };

    void readConfig();
    void updateHooks();
    void updateSnap(bool tiling);
    void schedule();
    void reconcile();
    void forget(quintptr h);
    QList<quintptr> tiledOn(quintptr monitor) const;
    bool shared(quintptr h) const;
    void dropped(quintptr h);
    void apply();
    void animate(const QList<Move> &moves);
    void step();
    void finishAnimation();
    void followMouse();
    void focus(quintptr h);
    bool tileable(quintptr h, bool allowZoomed, bool allowFull) const;
    bool isGame(quintptr h) const;
    void startTicker();
    void stopTicker();

    Config *m_config;
    GameGuard *m_game;
    StandIns m_standIns;

    bool m_tiling = true;
    bool m_focusFollows = true;
    bool m_suspended = false;
    bool m_snapWasOn = false;
    bool m_snapOff = false;
    QColor m_border;

    QList<void *> m_hooks;            // crochets du pavage
    void *m_cursorHook = nullptr;     // déplacements du curseur (focus qui suit la souris)
    QList<quintptr> m_order;          // fenêtres pavées, ordre d'arrivée
    QHash<quintptr, quintptr> m_monitorOf;
    QHash<quintptr, QRect> m_tiles;   // dernière place donnée
    QHash<quintptr, QSize> m_floor;   // taille minimale imposée par l'appli
    QSet<quintptr> m_candidates;      // apparues, à examiner
    QSet<quintptr> m_fresh;           // nouvelles : on les sort de l'agrandi
    QSet<quintptr> m_full;            // pavées, actuellement en plein écran
    QSet<quintptr> m_floating;        // trop grandes pour leur case : hors du pavage (tiling::floating)
    mutable QHash<quint32, bool> m_gamePid;
    quintptr m_dragged = 0;
    quintptr m_focused = 0;
    bool m_fitting = false;

    QTimer m_debounce;   // regroupe les événements (un seul pavage pour une rafale)
    QTimer m_settle;     // seconde passe : beaucoup d'applis se replacent juste après s'être affichées
    QTimer m_fit;        // après un pavage : une appli a-t-elle refusé sa place (taille minimale) ?
    QTimer m_dwell;      // le curseur s'est posé : le focus suit

    // Animation en cours : cadencée par DWM (DwmFlush), dans un fil à part qui réveille le fil principal.
    QList<Move> m_moves;
    QSet<quintptr> m_doubled;
    QElapsedTimer m_clock;
    QEasingCurve m_easing;
    int m_duration = 0;
    int m_tail = 0;                   // images laissées à la vraie fenêtre pour se redessiner sous sa doublure
    std::thread m_ticker;
    std::atomic<bool> m_ticking{false};
    std::atomic<bool> m_tickQueued{false};
};

} // namespace azuria

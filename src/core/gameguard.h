#pragma once

#include <QHash>
#include <QObject>
#include <QRect>
#include <QString>

// Devant un jeu, Azuria s'efface (docs/plan-refonte.md §0.2, CLAUDE.md : priorité à Vanguard). GameGuard dit si
// l'appli au premier plan est un jeu ou occupe tout son écran, en suivant les événements de Windows (WinEvents
// hors contexte, rien n'est injecté), sans sondage.
namespace azuria {

namespace game {

// Chemin d'exe situé dans un dossier de jeux connu (Riot, Vanguard, Steam, Epic, Battle.net, EA, Ubisoft, Xbox,
// GOG), ou listé dans `extraFolders` (fragments de chemin, insensibles à la casse).
bool isGamePath(const QString &exePath, const QStringList &extraFolders = {});

// La fenêtre couvre tout l'écran (plein écran exclusif ou fenêtré sans bord).
bool coversMonitor(const QRect &window, const QRect &monitor);

} // namespace game

class GameGuard : public QObject
{
    Q_OBJECT
    // Un jeu est au premier plan (en plein écran ou non) : couper hooks, survols, miniatures et entrées simulées.
    Q_PROPERTY(bool gameActive READ gameActive NOTIFY changed)
    // L'appli au premier plan couvre tout son écran : masquer les fenêtres d'Azuria sur cet écran.
    Q_PROPERTY(bool fullscreen READ fullscreen NOTIFY changed)
    // Exe au premier plan (diagnostic, galerie).
    Q_PROPERTY(QString foregroundExe READ foregroundExe NOTIFY changed)

public:
    explicit GameGuard(QObject *parent = nullptr);
    ~GameGuard() override;

    bool gameActive() const { return m_game; }
    bool fullscreen() const { return m_fullscreen; }
    QString foregroundExe() const { return m_exe; }

    // Réévalue la fenêtre au premier plan (appelé par les WinEvents).
    void evaluate();

signals:
    void changed();

private:
    QString exeOf(quint32 pid);

    void *m_hooks[2] = {nullptr, nullptr};  // premier plan ; déplacements du processus au premier plan
    quint32 m_locationPid = 0;
    QHash<quint32, QString> m_exeByPid;
    bool m_game = false;
    bool m_fullscreen = false;
    QString m_exe;
};

} // namespace azuria

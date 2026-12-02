#include "gameguard.h"

#include <QCoreApplication>
#include <QDir>
#include <QPointer>

#include <windows.h>
#include <shellapi.h>

namespace azuria {

namespace game {

bool isGamePath(const QString &exePath, const QStringList &extraFolders)
{
    // Dossiers d'installation par défaut des lanceurs. Liste volontairement large : se taire devant un jeu
    // manqué coûte moins cher que d'agir pendant une partie.
    static const QStringList folders = {
        QStringLiteral("\\riot games\\"),    QStringLiteral("\\riot vanguard\\"), QStringLiteral("\\steamapps\\"),
        QStringLiteral("\\epic games\\"),    QStringLiteral("\\battle.net\\"),    QStringLiteral("\\blizzard\\"),
        QStringLiteral("\\ea games\\"),      QStringLiteral("\\electronic arts\\"), QStringLiteral("\\ubisoft\\"),
        QStringLiteral("\\xboxgames\\"),     QStringLiteral("\\gog galaxy\\games\\"), QStringLiteral("\\gog games\\"),
        // Jeux Blizzard (Battle.net) : chacun dans son propre dossier, pas sous celui du lanceur.
        QStringLiteral("\\overwatch\\"),     QStringLiteral("\\world of warcraft\\"), QStringLiteral("\\diablo iv\\"),
        QStringLiteral("\\diablo iii\\"),    QStringLiteral("\\diablo ii resurrected\\"),
        QStringLiteral("\\hearthstone\\"),   QStringLiteral("\\heroes of the storm\\"),
        QStringLiteral("\\starcraft\\"),     QStringLiteral("\\starcraft ii\\"),  QStringLiteral("\\call of duty\\"),
    };
    // Les lanceurs eux-mêmes sont des fenêtres ordinaires (Chromium, Qt…) : ils se pavent, et Azuria ne s'efface
    // pas devant eux. Les jeux qu'ils lancent ont leur propre exe. Exception : rien de Riot ni de Vanguard n'est
    // jamais touché (CLAUDE.md, priorité Vanguard), lanceur compris.
    static const QStringList launchers = {
        QStringLiteral("battle.net.exe"),       QStringLiteral("battle.net launcher.exe"),
        QStringLiteral("epicgameslauncher.exe"), QStringLiteral("eadesktop.exe"),
        QStringLiteral("upc.exe"),              QStringLiteral("ubisoftconnect.exe"),
        QStringLiteral("galaxyclient.exe"),
    };
    const QString path = QDir::toNativeSeparators(exePath).toLower();
    if (path.isEmpty())
        return false;
    if (launchers.contains(path.section(u'\\', -1)))
        return false;
    for (const QString &folder : folders)
        if (path.contains(folder))
            return true;
    for (const QString &extra : extraFolders)
        if (!extra.isEmpty() && path.contains(QDir::toNativeSeparators(extra).toLower()))
            return true;
    return false;
}

bool coversMonitor(const QRect &window, const QRect &monitor)
{
    return monitor.isValid() && window.contains(monitor);
}

} // namespace game

namespace {

QPointer<GameGuard> g_guard; // les WinEvents arrivent par une fonction libre

void CALLBACK onWinEvent(HWINEVENTHOOK, DWORD event, HWND hwnd, LONG idObject, LONG, DWORD, DWORD)
{
    if (!g_guard)
        return;
    // Déplacement ou redimensionnement : seulement celui de la fenêtre au premier plan (entrée/sortie du plein écran).
    if (event == EVENT_OBJECT_LOCATIONCHANGE && (idObject != OBJID_WINDOW || hwnd != GetForegroundWindow()))
        return;
    g_guard->evaluate();
}

QString classOf(HWND hwnd)
{
    wchar_t name[64] = {};
    GetClassNameW(hwnd, name, 64);
    return QString::fromWCharArray(name);
}

} // namespace

GameGuard::GameGuard(QObject *parent) : QObject(parent)
{
    g_guard = this;
    // Hors contexte : Windows nous prévient dans notre propre processus ; rien n'est chargé chez les autres.
    const DWORD flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    m_hooks[0] = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, nullptr, onWinEvent, 0, 0, flags);
    evaluate();
}

GameGuard::~GameGuard()
{
    for (void *hook : m_hooks)
        if (hook)
            UnhookWinEvent(static_cast<HWINEVENTHOOK>(hook));
}

QString GameGuard::exeOf(quint32 pid)
{
    if (auto it = m_exeByPid.constFind(pid); it != m_exeByPid.constEnd())
        return *it;
    QString path;
    // Droit minimal (lire le chemin de l'exe), handle refermé aussitôt, résultat gardé par PID.
    if (HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid)) {
        wchar_t buffer[MAX_PATH * 2];
        DWORD size = DWORD(std::size(buffer));
        if (QueryFullProcessImageNameW(process, 0, buffer, &size))
            path = QString::fromWCharArray(buffer, int(size));
        CloseHandle(process);
    }
    if (m_exeByPid.size() > 512)
        m_exeByPid.clear();
    m_exeByPid.insert(pid, path);
    return path;
}

void GameGuard::evaluate()
{
    bool game = false;
    bool fullscreen = false;
    QString exe;

    HWND fg = GetForegroundWindow();
    DWORD pid = 0;
    if (fg)
        GetWindowThreadProcessId(fg, &pid);

    // Les déplacements ne sont suivis que pour le processus au premier plan (entrée ou sortie du plein écran) :
    // suivis partout, ils arriveraient à chaque mouvement de souris.
    if (pid != m_locationPid) {
        if (m_hooks[1])
            UnhookWinEvent(static_cast<HWINEVENTHOOK>(m_hooks[1]));
        m_hooks[1] = pid ? SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, nullptr,
                                           onWinEvent, pid, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)
                         : nullptr;
        m_locationPid = pid;
    }
    static const QStringList shell = {QStringLiteral("Progman"), QStringLiteral("WorkerW"),
                                      QStringLiteral("Shell_TrayWnd"), QStringLiteral("Shell_SecondaryTrayWnd")};
    if (fg && pid != GetCurrentProcessId() && !shell.contains(classOf(fg))) {
        exe = exeOf(pid);
        game = game::isGamePath(exe);
        RECT r{};
        MONITORINFO mi{};
        mi.cbSize = sizeof(mi);
        if (GetWindowRect(fg, &r) && GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mi))
            fullscreen = game::coversMonitor(QRect(QPoint(r.left, r.top), QPoint(r.right - 1, r.bottom - 1)),
                                             QRect(QPoint(mi.rcMonitor.left, mi.rcMonitor.top),
                                                   QPoint(mi.rcMonitor.right - 1, mi.rcMonitor.bottom - 1)));
        // Direct3D exclusif ou mode présentation, selon Windows.
        QUERY_USER_NOTIFICATION_STATE state{};
        if (SUCCEEDED(SHQueryUserNotificationState(&state)) && state == QUNS_RUNNING_D3D_FULL_SCREEN) {
            fullscreen = true;
            game = true;
        }
    }
    if (game == m_game && fullscreen == m_fullscreen && exe == m_exe)
        return;
    m_game = game;
    m_fullscreen = fullscreen;
    m_exe = exe;
    emit changed();
}

} // namespace azuria

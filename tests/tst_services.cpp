#include <QTest>

#include "desktops.h"
#include "gameguard.h"

using namespace azuria;

class TestServices : public QObject
{
    Q_OBJECT

private slots:
    void knownGameFolders()
    {
        QVERIFY(game::isGamePath(R"(C:\Riot Games\League of Legends\Game\League of Legends.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Program Files\Riot Vanguard\vgtray.exe)"));
        QVERIFY(game::isGamePath(R"(D:\SteamLibrary\steamapps\common\Hades\Hades.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Program Files\Epic Games\Fortnite\FortniteClient.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Program Files (x86)\Battle.net\Agent\Agent.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Program Files\EA Games\Apex\r5apex.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\games\x.exe)"));
        QVERIFY(game::isGamePath(R"(C:\XboxGames\Halo Infinite\Content\HaloInfinite.exe)"));
        QVERIFY(game::isGamePath("c:/riot games/valorant/live/valorant.exe")); // casse et séparateurs
    }

    void ordinaryAppsAreNotGames()
    {
        QVERIFY(!game::isGamePath(R"(C:\Program Files\Mozilla Firefox\firefox.exe)"));
        QVERIFY(!game::isGamePath(R"(C:\Windows\explorer.exe)"));
        QVERIFY(!game::isGamePath(R"(C:\Program Files\WindowsApps\Microsoft.WindowsTerminal\wt.exe)"));
        QVERIFY(!game::isGamePath(""));
    }

    void launchersAreNotGamesExceptRiot()
    {
        QVERIFY(!game::isGamePath(R"(C:\Program Files (x86)\Battle.net\Battle.net.exe)"));
        QVERIFY(!game::isGamePath(R"(C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe)"));
        QVERIFY(!game::isGamePath(R"(C:\Program Files\Electronic Arts\EA Desktop\EA Desktop\EADesktop.exe)"));
        QVERIFY(!game::isGamePath(R"(C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\upc.exe)"));
        // Les jeux Blizzard, dans leurs propres dossiers.
        QVERIFY(game::isGamePath(R"(C:\Program Files (x86)\Overwatch\_retail_\Overwatch.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Program Files (x86)\Call of Duty\_retail_\cod.exe)"));
        // Riot : intouchable, lanceur compris.
        QVERIFY(game::isGamePath(R"(C:\Riot Games\Riot Client\RiotClientServices.exe)"));
        QVERIFY(game::isGamePath(R"(C:\Riot Games\League of Legends\LeagueClientUx.exe)"));
    }

    void extraFoldersFromConfig()
    {
        QVERIFY(!game::isGamePath(R"(E:\Jeux\Minecraft\javaw.exe)"));
        QVERIFY(game::isGamePath(R"(E:\Jeux\Minecraft\javaw.exe)", {R"(E:\Jeux\)"}));
    }

    void fullscreenCoverage()
    {
        const QRect monitor(0, 0, 1920, 1080);
        QVERIFY(game::coversMonitor(QRect(0, 0, 1920, 1080), monitor));
        QVERIFY(game::coversMonitor(QRect(-8, -8, 1936, 1096), monitor));   // fenêtre agrandie à bords invisibles
        QVERIFY(!game::coversMonitor(QRect(0, 0, 1920, 1040), monitor));   // barre des tâches visible
        QVERIFY(!game::coversMonitor(QRect(100, 100, 800, 600), monitor));
        const QRect left(-2560, -337, 2560, 1600);                         // écran à gauche, coordonnées négatives
        QVERIFY(game::coversMonitor(left, left));
        QVERIFY(!game::coversMonitor(QRect(0, 0, 1920, 1080), left));
    }

    void desktopIds()
    {
        QByteArray ids;
        for (char c : {'a', 'b', 'c'})
            ids += QByteArray(16, c);
        const QList<QByteArray> split = desktops::splitIds(ids);
        QCOMPARE(split.size(), 3);
        QCOMPARE(desktops::indexOf(split, QByteArray(16, 'b')), 1);
        QCOMPARE(desktops::indexOf(split, QByteArray(16, 'z')), -1);
        QCOMPARE(desktops::splitIds(QByteArray(20, 'x')).size(), 1); // octets en trop ignorés
        QVERIFY(desktops::splitIds({}).isEmpty());
    }
};

QTEST_GUILESS_MAIN(TestServices)
#include "tst_services.moc"

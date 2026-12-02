#include <QFileInfo>
#include <QTest>

#include "cli.h"

using namespace azuria::cli;

class TestCli : public QObject
{
    Q_OBJECT

private slots:
    void noArgumentsRunsTheShell()
    {
        QVERIFY(parse({}).isRun());
    }

    void shellCommands()
    {
        const Command toggle = parse({"shell", "toggle", "dashboard"});
        QVERIFY(toggle.isValid());
        QCOMPARE(toggle.group, QStringLiteral("shell"));
        QCOMPARE(toggle.action, QStringLiteral("toggle"));
        QCOMPARE(toggle.options.value("panel").toString(), QStringLiteral("dashboard"));

        QVERIFY(parse({"shell", "gallery"}).isValid());
        QVERIFY(parse({"shell", "quit"}).isValid());
        QVERIFY(!parse({"shell", "toggle", "frigo"}).isValid());
        QVERIFY(!parse({"shell", "toggle"}).isValid());
        QVERIFY(!parse({"shell", "gallery", "en-trop"}).isValid());
        QVERIFY(!parse({"shell", "danse"}).isValid());
    }

    void wallpaperCommands()
    {
        const Command file = parse({"wallpaper", "-f", "C:/fond.png"});
        QVERIFY(file.isValid());
        QCOMPARE(file.action, QStringLiteral("file"));
        // Un chemin relatif est rendu absolu chez le client (le shell tourne ailleurs).
        QVERIFY(QFileInfo(parse({"wallpaper", "-f", "fond.png"}).options.value("file").toString()).isAbsolute());
        QCOMPARE(file.options.value("file").toString(), QStringLiteral("C:/fond.png"));
        QCOMPARE(parse({"wallpaper", "-r"}).action, QStringLiteral("random"));
        QVERIFY(!parse({"wallpaper"}).isValid());
        QVERIFY(!parse({"wallpaper", "-f"}).isValid());
    }

    void schemeCommands()
    {
        const Command c = parse({"scheme", "set", "-n", "#8fa4cc", "-v", "vibrant", "-m", "light"});
        QVERIFY2(c.isValid(), qPrintable(c.error));
        QCOMPARE(c.options.value("name").toString(), QStringLiteral("#8fa4cc"));
        QCOMPARE(c.options.value("variant").toString(), QStringLiteral("vibrant"));
        QCOMPARE(c.options.value("mode").toString(), QStringLiteral("light"));

        QVERIFY(parse({"scheme", "set", "-n", "dynamic"}).isValid());
        QVERIFY(!parse({"scheme", "set"}).isValid());                       // rien à régler
        QVERIFY(!parse({"scheme", "set", "-v", "fluo"}).isValid());          // variante inconnue
        QVERIFY(!parse({"scheme", "set", "-m", "gris"}).isValid());          // mode inconnu
        QVERIFY(!parse({"scheme", "set", "-n", "rouge"}).isValid());         // ni dynamic ni #rrggbb
        QVERIFY(!parse({"scheme", "set", "-n"}).isValid());                  // valeur manquante
        QVERIFY(!parse({"scheme", "set", "-x", "1"}).isValid());             // option inconnue
    }

    void helpAndVersion()
    {
        QCOMPARE(parse({"--help"}).group, QStringLiteral("help"));
        QCOMPARE(parse({"--version"}).group, QStringLiteral("version"));
        QVERIFY(!usage().isEmpty());
        QVERIFY(!parse({"bonjour"}).isValid());
    }

    // Une commande traverse l'IPC en JSON sans rien perdre.
    void jsonRoundTrip()
    {
        const Command c = parse({"scheme", "set", "-v", "rainbow"});
        const Command back = Command::fromJson(c.toJson());
        QCOMPARE(back.group, c.group);
        QCOMPARE(back.action, c.action);
        QCOMPARE(back.options, c.options);
    }
};

QTEST_GUILESS_MAIN(TestCli)
#include "tst_cli.moc"

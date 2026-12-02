#include <QFile>
#include <QTemporaryDir>
#include <QTest>

#include "wallpaper.h"

using namespace azuria;

class TestWallpaper : public QObject
{
    Q_OBJECT

private slots:
    void listsOnlyImagesSortedByName()
    {
        QTemporaryDir dir;
        QVERIFY(dir.isValid());
        for (const char *name : {"b.png", "A.jpg", "c.webp", "notes.txt", "d.JPEG"}) {
            QFile f(dir.filePath(QString::fromLatin1(name)));
            QVERIFY(f.open(QIODevice::WriteOnly));
        }
        const QStringList files = wallpaper::list(dir.path());
        QCOMPARE(files.size(), 4);
        QVERIFY(files[0].endsWith(QStringLiteral("A.jpg")));
        QVERIFY(files[1].endsWith(QStringLiteral("b.png")));
        QVERIFY(files[2].endsWith(QStringLiteral("c.webp")));
        QVERIFY(files[3].endsWith(QStringLiteral("d.JPEG")));
    }

    void configuredFolderWinsAndMissingOneGivesNothing()
    {
        QTemporaryDir dir;
        QCOMPARE(wallpaper::folder(dir.path()), dir.path());
        QVERIFY(wallpaper::folder(dir.path() + QStringLiteral("/absent")).isEmpty());
        QVERIFY(wallpaper::list(QString()).isEmpty());
    }

    void thumbnailIsInvalidatedWhenTheImageChanges()
    {
        const QDateTime t = QDateTime::fromSecsSinceEpoch(1'700'000'000);
        const QString a = wallpaper::thumbnailFile("C:/cache", "C:/Images/fond.jpg", t, 1000);
        QCOMPARE(wallpaper::thumbnailFile("C:/cache", "c:\\images\\FOND.jpg", t, 1000), a); // même fichier
        QVERIFY(wallpaper::thumbnailFile("C:/cache", "C:/Images/fond.jpg", t.addSecs(1), 1000) != a);
        QVERIFY(wallpaper::thumbnailFile("C:/cache", "C:/Images/fond.jpg", t, 1001) != a);
        QVERIFY(a.startsWith(QStringLiteral("C:/cache/")) && a.endsWith(QStringLiteral(".jpg")));
    }
};

QTEST_GUILESS_MAIN(TestWallpaper)
#include "tst_wallpaper.moc"

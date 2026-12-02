#include <QTest>

#include "tiling.h"

using namespace azuria;

class TestTiling : public QObject
{
    Q_OBJECT

private slots:
    void oneWindowTakesTheWholeArea()
    {
        const QRect area(10, 10, 1000, 600);
        QCOMPARE(tiling::dwindle(area, {QSize()}, 10), QList<QRect>{area});
    }

    void twoWindowsSideBySide()
    {
        const auto r = tiling::dwindle(QRect(0, 0, 1010, 600), {QSize(), QSize()}, 10);
        QCOMPARE(r.size(), 2);
        QCOMPARE(r[0], QRect(0, 0, 500, 600));
        QCOMPARE(r[1], QRect(510, 0, 500, 600));
    }

    void thirdWindowSplitsTheSecondInTheLongestDirection()
    {
        const auto r = tiling::dwindle(QRect(0, 0, 1010, 610), {QSize(), QSize(), QSize()}, 10);
        QCOMPARE(r.size(), 3);
        QCOMPARE(r[0], QRect(0, 0, 500, 610));
        // Reste : 500 × 610, plus haut que large : coupé en hauteur.
        QCOMPARE(r[1], QRect(510, 0, 500, 300));
        QCOMPARE(r[2], QRect(510, 310, 500, 300));
    }

    void tilesNeverOverlapAndStayInside()
    {
        const QRect area(13, 13, 1894, 994);
        for (int n = 1; n <= 8; ++n) {
            const auto r = tiling::dwindle(area, QList<QSize>(n), 10);
            QCOMPARE(r.size(), n);
            for (int i = 0; i < n; ++i) {
                QVERIFY(area.contains(r[i]));
                for (int j = i + 1; j < n; ++j)
                    QVERIFY(!r[i].intersects(r[j]));
            }
        }
    }

    void minimumSizeIsTakenFromTheNeighbour()
    {
        // La première appli veut 700 px : elle les a, la seconde prend le reste.
        const auto r = tiling::dwindle(QRect(0, 0, 1010, 600), {QSize(700, 0), QSize()}, 10);
        QCOMPARE(r[0].width(), 700);
        QCOMPARE(r[1], QRect(710, 0, 300, 600));
    }

    void shareStaysBetweenAQuarterAndThreeQuarters()
    {
        QCOMPARE(tiling::share(1010, 10, 0, 0), 500);
        QCOMPARE(tiling::share(1010, 10, 990, 0), 750);
        QCOMPARE(tiling::share(1010, 10, 0, 990), 250);
    }

    void fitKeepsTheMinimumInsideTheArea()
    {
        const QRect area(0, 0, 1000, 600);
        // Case de droite trop petite pour un minimum de 400 : la fenêtre recule vers la gauche.
        QCOMPARE(tiling::fit(QRect(800, 0, 200, 600), QSize(400, 0), area), QRect(600, 0, 400, 600));
        // Minimum plus grand que la zone : ramené à la zone.
        QCOMPARE(tiling::fit(QRect(0, 0, 500, 600), QSize(2000, 900), area), QRect(0, 0, 1000, 600));
    }

    void tooBigWindowFloats()
    {
        // Écran du portable : la zone fait 1868 px de large, une moitié ~929. Battle.net veut 1250 × 800.
        const QRect area(26, 26, 1868, 968);
        const QSize battleNet(1250, 800);
        QCOMPARE(tiling::floating(area, {battleNet, QSize(), QSize()}, 10), (QList<bool>{true, false, false}));
        // Seule sur l'écran, elle tient : pavée.
        QCOMPARE(tiling::floating(area, {battleNet}, 10), QList<bool>{false});
        // Deux trop grandes : la première flotte, la seconde, désormais seule, tient.
        QCOMPARE(tiling::floating(area, {battleNet, battleNet}, 10), (QList<bool>{true, false}));
        // Un minimum qui tient dans sa case ne fait rien flotter.
        QCOMPARE(tiling::floating(area, {QSize(700, 600), QSize()}, 10), (QList<bool>{false, false}));
    }

    void floatingWindowIsCentredAtItsMinimum()
    {
        const QRect area(26, 26, 1868, 968);
        QCOMPARE(tiling::centered(area, QSize(1250, 800)), QRect(335, 110, 1250, 800));
        QCOMPARE(tiling::centered(area, QSize(4000, 3000)), area);
    }
};

QTEST_GUILESS_MAIN(TestTiling)
#include "tst_tiling.moc"

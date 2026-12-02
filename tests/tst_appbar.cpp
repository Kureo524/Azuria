#include <QTest>

#include "appbar.h"

using namespace azuria;

// Bandes réservées par le cadre (phase 2) : collées au bord, de l'épaisseur demandée, y compris pour un écran
// secondaire en coordonnées négatives.
class TestAppBar : public QObject
{
    Q_OBJECT

private slots:
    void bandsOfPrimaryScreen()
    {
        const QRect m(0, 0, 1920, 1080);
        QCOMPARE(appbar::band(m, Edge::Left, 13), QRect(0, 0, 13, 1080));
        QCOMPARE(appbar::band(m, Edge::Top, 13), QRect(0, 0, 1920, 13));
        QCOMPARE(appbar::band(m, Edge::Right, 13), QRect(1907, 0, 13, 1080));
        QCOMPARE(appbar::band(m, Edge::Bottom, 13), QRect(0, 1067, 1920, 13));
    }

    void bandsOfScreenOnTheLeft()
    {
        // Deuxième écran à gauche du premier, 2560×1600.
        const QRect m(-2560, -200, 2560, 1600);
        QCOMPARE(appbar::band(m, Edge::Left, 15), QRect(-2560, -200, 15, 1600));
        QCOMPARE(appbar::band(m, Edge::Right, 15), QRect(-15, -200, 15, 1600));
        QCOMPARE(appbar::band(m, Edge::Bottom, 15), QRect(-2560, 1385, 2560, 15));
    }
};

QTEST_GUILESS_MAIN(TestAppBar)
#include "tst_appbar.moc"

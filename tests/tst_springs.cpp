#include <QTest>

#include "springs.h"

using namespace azuria;

class TestSprings : public QObject
{
    Q_OBJECT

private slots:
    void boundsOfEveryCurve()
    {
        for (const QString &name : springs::names()) {
            const QEasingCurve c = springs::curve(name);
            QCOMPARE(c.valueForProgress(0.0), 0.0);
            QCOMPARE(c.valueForProgress(1.0), 1.0);
        }
    }

    // Le ressort spatialDefault reproduit le mouvement mesuré sur la vidéo de Caelestia (docs/da.md §7) :
    // 20 / 55 / 80 / 93 / 99 % du trajet à 33 / 66 / 100 / 133 / 166 ms. Tolérance de 5 points.
    void spatialDefaultMatchesCaelestia()
    {
        const struct { double ms, expected; } samples[] = {
            {33, 0.20}, {66, 0.55}, {100, 0.80}, {133, 0.93}, {166, 0.99}};
        for (const auto &s : samples) {
            const double v = springs::positionAt(700, 0.9, s.ms / 1000.0);
            QVERIFY2(qAbs(v - s.expected) <= 0.05,
                     qPrintable(QStringLiteral("%1 ms : %2 au lieu de %3").arg(s.ms).arg(v).arg(s.expected)));
        }
    }

    void settlesWithinDuration()
    {
        for (const QString &name : springs::names()) {
            const QEasingCurve c = springs::curve(name);
            // Sur les derniers 5 % de la durée, la valeur reste à moins de 0,2 % de la cible.
            for (int i = 95; i < 100; ++i)
                QVERIFY2(qAbs(c.valueForProgress(i / 100.0) - 1.0) < 0.002, qPrintable(name));
        }
    }

    void criticalSpringsNeverOvershoot()
    {
        for (const QString &name : {QStringLiteral("effectsFast"), QStringLiteral("effectsDefault"),
                                    QStringLiteral("effectsSlow")}) {
            const QEasingCurve c = springs::curve(name);
            double previous = 0;
            for (int i = 0; i <= 200; ++i) {
                const double v = c.valueForProgress(i / 200.0);
                QVERIFY(v <= 1.0 + 1e-9);
                QVERIFY(v >= previous - 1e-9); // amortissement critique : monotone
                previous = v;
            }
        }
    }

    void durationsAreOrdered()
    {
        QVERIFY(springs::durationMs("spatialFast") < springs::durationMs("spatialDefault"));
        QVERIFY(springs::durationMs("spatialDefault") < springs::durationMs("spatialSlow"));
        QVERIFY(springs::durationMs("spatialDefault") > 200);
        QVERIFY(springs::durationMs("spatialDefault") < 500);
        // Nom inconnu : spatialDefault.
        QCOMPARE(springs::durationMs("inconnu"), springs::durationMs("spatialDefault"));
    }
};

QTEST_GUILESS_MAIN(TestSprings)
#include "tst_springs.moc"

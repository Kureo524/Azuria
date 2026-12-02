#include <QHash>
#include <QPainter>
#include <QTest>

#include "scheme.h"

using namespace azuria;

namespace {

QHash<QString, QColor> roles(QRgb source, const QString &variant, bool dark)
{
    QHash<QString, QColor> out;
    for (const auto &[name, color] : scheme::generate(source, variant, dark))
        out.insert(name, color);
    return out;
}

double tone(const QHash<QString, QColor> &r, const char *role)
{
    return scheme::toneOf(r.value(QLatin1StringView(role)).rgb());
}

} // namespace

class TestScheme : public QObject
{
    Q_OBJECT

private slots:
    void everyVariantGivesEveryRole()
    {
        const QStringList names = scheme::roleNames();
        QVERIFY(names.contains("primary"));
        QVERIFY(names.contains("surfaceContainerHighest"));
        for (const QString &variant : scheme::variants()) {
            const auto r = roles(0xFF4285F4, variant, true);
            QCOMPARE(r.size(), names.size());
            for (const QString &name : names)
                QVERIFY2(r.value(name).isValid(), qPrintable(variant + u' ' + name));
        }
    }

    // Tons de la spécification M3 en sombre (valeurs de référence des tests de la bibliothèque, variante
    // monochrome, source 0xff0000ff).
    void monochromeDarkMatchesSpec()
    {
        const auto r = roles(0xFF0000FF, "monochrome", true);
        QVERIFY(qAbs(tone(r, "primary") - 100.0) <= 1.0);
        QVERIFY(qAbs(tone(r, "onPrimary") - 10.0) <= 1.0);
        QVERIFY(qAbs(tone(r, "primaryContainer") - 85.0) <= 1.0);
        QVERIFY(qAbs(tone(r, "secondary") - 80.0) <= 1.0);
        QVERIFY(qAbs(tone(r, "secondaryContainer") - 30.0) <= 1.0);
        QVERIFY(qAbs(tone(r, "tertiary") - 90.0) <= 1.0);
    }

    // Sombre : surfaces foncées, texte clair ; clair : l'inverse.
    void darkAndLightSurfaces()
    {
        const auto dark = roles(0xFF6750A4, "tonalSpot", true);
        const auto light = roles(0xFF6750A4, "tonalSpot", false);
        QVERIFY(tone(dark, "surface") < 15);
        QVERIFY(tone(dark, "onSurface") > 85);
        QVERIFY(tone(light, "surface") > 85);
        QVERIFY(tone(light, "onSurface") < 15);
        // Les conteneurs montent d'un ton à chaque niveau en sombre.
        QVERIFY(tone(dark, "surfaceContainerLow") < tone(dark, "surfaceContainer"));
        QVERIFY(tone(dark, "surfaceContainer") < tone(dark, "surfaceContainerHigh"));
        QVERIFY(tone(dark, "surfaceContainerHigh") < tone(dark, "surfaceContainerHighest"));
    }

    void unknownVariantIsTonalSpot()
    {
        QCOMPARE(roles(0xFF386A20, "inconnue", true), roles(0xFF386A20, "tonalSpot", true));
    }

    // La couleur source d'une image majoritairement d'une teinte en garde la teinte.
    void sourceFromImageKeepsDominantHue()
    {
        QImage image(200, 120, QImage::Format_ARGB32);
        image.fill(QColor("#1e5aa8"));       // bleu dominant
        QPainter p(&image);
        p.fillRect(0, 0, 40, 40, QColor("#d0d0d0"));
        p.end();
        const QColor source = QColor::fromRgb(scheme::sourceFromImage(image));
        QVERIFY2(source.hslHue() > 190 && source.hslHue() < 240, qPrintable(source.name()));
    }

    void emptyImageFallsBack()
    {
        QCOMPARE(scheme::sourceFromImage(QImage()), QRgb(0xFF4285F4));
    }
};

QTEST_MAIN(TestScheme)
#include "tst_scheme.moc"

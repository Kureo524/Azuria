#include <QTest>

#include <cmath>
#include <numbers>

#include "spectrum.h"

using namespace azuria;

namespace {

// Bloc d'une sinusoïde d'amplitude `amp`, fenêtré (Hann), passé à la FFT.
std::vector<std::complex<float>> sineSpectrum(double freq, double amp, int rate, int n)
{
    std::vector<std::complex<float>> data(static_cast<size_t>(n));
    for (int i = 0; i < n; ++i) {
        const double hann = 0.5 - 0.5 * std::cos(2 * std::numbers::pi * i / (n - 1));
        data[size_t(i)] = {float(amp * std::sin(2 * std::numbers::pi * freq * i / rate) * hann), 0.0f};
    }
    spectrum::fft(data);
    return data;
}

} // namespace

class TestSpectrum : public QObject
{
    Q_OBJECT

private slots:
    void fftFindsTheFrequencyOfASine()
    {
        // 48 kHz, 2048 points : une case = 23,4 Hz. 1 kHz tombe vers la case 42,7.
        const auto s = sineSpectrum(1000, 1.0, 48000, 2048);
        int best = 0;
        for (int i = 1; i < 1024; ++i)
            if (std::abs(s[size_t(i)]) > std::abs(s[size_t(best)]))
                best = i;
        QVERIFY(best == 42 || best == 43);
    }

    void bandEdgesAreStrictlyIncreasing()
    {
        for (int bands : {10, 60, 200}) {
            const QList<int> e = spectrum::bandEdges(48000, 2048, bands, 40, 16000);
            QCOMPARE(e.size(), bands + 1);
            for (int k = 0; k < bands; ++k)
                QVERIFY(e[k] < e[k + 1]);
            QVERIFY(e.last() <= 1024);
        }
    }

    void aLoudSineLightsItsBandOnly()
    {
        const QList<int> edges = spectrum::bandEdges(48000, 2048, 60, 40, 16000);
        const QList<float> lv = spectrum::levels(sineSpectrum(1000, 0.5, 48000, 2048), edges, 2048);
        QCOMPARE(lv.size(), 60);
        int loudest = 0;
        for (int i = 1; i < 60; ++i)
            if (lv[i] > lv[loudest])
                loudest = i;
        // La bande allumée contient 1 kHz.
        QVERIFY(edges[loudest] * 48000.0 / 2048 <= 1030);
        QVERIFY(edges[loudest + 1] * 48000.0 / 2048 >= 970);
        // -6 dB pleine échelle : presque en haut de l'échelle (-70 à -10 dB).
        QVERIFY(lv[loudest] > 0.9f);
        // Loin de 1 kHz, presque rien (fuite de la fenêtre seulement).
        QVERIFY(lv[0] < 0.2f);
        QVERIFY(lv[59] < 0.2f);
    }

    void silenceIsZero()
    {
        std::vector<std::complex<float>> zeros(2048);
        const QList<float> lv = spectrum::levels(zeros, spectrum::bandEdges(48000, 2048, 60, 40, 16000), 2048);
        for (float v : lv)
            QCOMPARE(v, 0.0f);
    }
};

QTEST_GUILESS_MAIN(TestSpectrum)
#include "tst_spectrum.moc"

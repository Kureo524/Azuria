#pragma once

#include <QList>
#include <QObject>
#include <atomic>
#include <complex>
#include <thread>
#include <vector>

// Visualiseur audio du bureau (docs/plan-refonte.md, phase 3) : ce que joue la sortie son par défaut, capturé en
// « loopback » (WASAPI, API documentée : on écoute le mélange de Windows, rien n'est lu dans les autres
// processus), découpé en bandes de fréquences.
namespace azuria {

namespace spectrum {

// FFT radix 2 en place ; la taille doit être une puissance de 2.
void fft(std::vector<std::complex<float>> &data);
// Bornes (indices de cases FFT) de `bands` bandes logarithmiques entre `fMin` et `fMax` Hz. Chaque bande a au moins
// une case ; renvoie bands + 1 bornes croissantes.
QList<int> bandEdges(int sampleRate, int fftSize, int bands, double fMin, double fMax);
// Niveau de chaque bande, de 0 à 1 (échelle en décibels, de -70 à -10 dB pleine échelle), à partir des modules de
// la FFT d'un bloc de `fftSize` échantillons fenêtrés (Hann).
QList<float> levels(const std::vector<std::complex<float>> &spectrum, const QList<int> &edges, int fftSize);

} // namespace spectrum

class AudioSpectrum : public QObject
{
    Q_OBJECT
    // Niveaux des bandes, de 0 à 1, lissés (montée rapide, descente plus lente).
    Q_PROPERTY(QList<qreal> levels READ levels NOTIFY levelsChanged)
    // Un son joue (des niveaux non nuls ces dernières secondes).
    Q_PROPERTY(bool playing READ playing NOTIFY playingChanged)

public:
    static constexpr int kBands = 60;

    explicit AudioSpectrum(QObject *parent = nullptr);
    ~AudioSpectrum() override;

    QList<qreal> levels() const { return m_levels; }
    bool playing() const { return m_playing; }

    // Capture en marche seulement quand le visualiseur est visible : arrêtée, aucun fil ne tourne.
    void setRunning(bool running);

signals:
    void levelsChanged();
    void playingChanged();

private:
    void capture();
    void publish(const QList<float> &levels);

    std::thread m_thread;
    std::atomic<bool> m_run{false};
    QList<qreal> m_levels;
    bool m_playing = false;
    int m_silentFrames = 1 << 20;   // part du silence : « son détecté » attend un vrai son
};

} // namespace azuria

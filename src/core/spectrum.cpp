#include "spectrum.h"

#include <QElapsedTimer>
#include <QPointer>
#include <QtGlobal>

#include <windows.h>
#include <audioclient.h>
#include <mmdeviceapi.h>
#include <ksmedia.h>

#include <algorithm>
#include <cmath>
#include <numbers>

namespace azuria {

namespace spectrum {

void fft(std::vector<std::complex<float>> &a)
{
    const size_t n = a.size();
    for (size_t i = 1, j = 0; i < n; ++i) {
        size_t bit = n >> 1;
        for (; j & bit; bit >>= 1)
            j ^= bit;
        j ^= bit;
        if (i < j)
            std::swap(a[i], a[j]);
    }
    for (size_t len = 2; len <= n; len <<= 1) {
        const float angle = -2.0f * std::numbers::pi_v<float> / float(len);
        const std::complex<float> step(std::cos(angle), std::sin(angle));
        for (size_t i = 0; i < n; i += len) {
            std::complex<float> w(1.0f, 0.0f);
            for (size_t k = 0; k < len / 2; ++k) {
                const std::complex<float> u = a[i + k], v = a[i + k + len / 2] * w;
                a[i + k] = u + v;
                a[i + k + len / 2] = u - v;
                w *= step;
            }
        }
    }
}

QList<int> bandEdges(int sampleRate, int fftSize, int bands, double fMin, double fMax)
{
    QList<int> edges;
    const int last = fftSize / 2;
    for (int k = 0; k <= bands; ++k) {
        const double f = fMin * std::pow(fMax / fMin, double(k) / bands);
        int bin = int(std::lround(f * fftSize / sampleRate));
        if (!edges.isEmpty())
            bin = std::max(bin, edges.last() + 1);
        edges.append(std::min(bin, last));
    }
    // Trop de bandes pour la résolution : on repousse depuis la fin pour garder des bornes croissantes.
    for (int k = bands - 1; k >= 0; --k)
        edges[k] = std::min(edges[k], edges[k + 1] - 1);
    return edges;
}

QList<float> levels(const std::vector<std::complex<float>> &spectrum, const QList<int> &edges, int fftSize)
{
    QList<float> out;
    // Fenêtre de Hann : son gain moyen est 1/2, d'où l'amplitude d'une sinusoïde pleine échelle = |X| * 4 / N.
    const float scale = 4.0f / float(fftSize);
    for (qsizetype b = 0; b + 1 < edges.size(); ++b) {
        float peak = 0;
        for (int i = std::max(0, edges[b]); i < edges[b + 1] && i < int(spectrum.size()); ++i)
            peak = std::max(peak, std::abs(spectrum[size_t(i)]) * scale);
        const float db = 20.0f * std::log10(peak + 1e-9f);
        out.append(std::clamp((db + 70.0f) / 60.0f, 0.0f, 1.0f));
    }
    return out;
}

} // namespace spectrum

namespace {

constexpr int kFftSize = 2048;
constexpr int kFrameMs = 16;           // ~60 relevés par seconde
constexpr float kDecay = 0.86f;        // descente par relevé
constexpr int kSilentFrames = 90;      // ~1,5 s sans son : plus rien n'est publié (aucune image rendue)

template <typename T>
void release(T *&p)
{
    if (p) {
        p->Release();
        p = nullptr;
    }
}

bool isFloat(const WAVEFORMATEX *wf)
{
    // KSDATAFORMAT_SUBTYPE_IEEE_FLOAT (ksmedia.h), écrit ici pour ne pas lier ksuser.lib.
    static const GUID kFloat = {0x00000003, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}};
    if (wf->wFormatTag == WAVE_FORMAT_IEEE_FLOAT)
        return wf->wBitsPerSample == 32;
    if (wf->wFormatTag == WAVE_FORMAT_EXTENSIBLE) {
        const auto *ex = reinterpret_cast<const WAVEFORMATEXTENSIBLE *>(wf);
        return ex->SubFormat == kFloat && wf->wBitsPerSample == 32;
    }
    return false;
}

} // namespace

AudioSpectrum::AudioSpectrum(QObject *parent) : QObject(parent)
{
    m_levels = QList<qreal>(kBands, 0.0);
}

AudioSpectrum::~AudioSpectrum()
{
    setRunning(false);
}

void AudioSpectrum::setRunning(bool running)
{
    if (running == m_run)
        return;
    // AZURIA_TRACE_SPECTRE=1 (diagnostic) : marche et arrêt de la capture.
    if (qEnvironmentVariableIsSet("AZURIA_TRACE_SPECTRE"))
        qInfo("Visualiseur : capture %s", running ? "en marche" : "arrêtée");
    if (running) {
        if (m_thread.joinable())
            m_thread.join();
        m_run = true;
        m_thread = std::thread([this] { capture(); });
    } else {
        m_run = false;
        if (m_thread.joinable())
            m_thread.join();
        m_levels = QList<qreal>(kBands, 0.0); // tout redescend
        m_silentFrames = 1 << 20;
        emit levelsChanged();
        if (m_playing) {
            m_playing = false;
            emit playingChanged();
        }
    }
}

// Fil de capture : relève le mélange de la sortie par défaut toutes les 10 ms, tant que le visualiseur est visible.
void AudioSpectrum::capture()
{
    if (FAILED(CoInitializeEx(nullptr, COINIT_MULTITHREADED)))
        return;
    IMMDeviceEnumerator *enumerator = nullptr;
    IMMDevice *device = nullptr;
    IAudioClient *client = nullptr;
    IAudioCaptureClient *captureClient = nullptr;
    WAVEFORMATEX *format = nullptr;
    bool started = false;

    if (SUCCEEDED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&enumerator)))
        && SUCCEEDED(enumerator->GetDefaultAudioEndpoint(eRender, eConsole, &device))
        && SUCCEEDED(device->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, reinterpret_cast<void **>(&client)))
        && SUCCEEDED(client->GetMixFormat(&format)) && isFloat(format)
        && SUCCEEDED(client->Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 200000, 0, format,
                                        nullptr))
        && SUCCEEDED(client->GetService(IID_PPV_ARGS(&captureClient))) && SUCCEEDED(client->Start())) {
        started = true;
    } else {
        qWarning("Visualiseur : capture de la sortie son impossible (format ou périphérique).");
    }

    if (started) {
        const int channels = format->nChannels;
        const QList<int> edges = spectrum::bandEdges(int(format->nSamplesPerSec), kFftSize, kBands, 40.0, 16000.0);
        std::vector<float> ring(kFftSize, 0.0f);
        size_t head = 0;
        bool fresh = false;
        std::vector<std::complex<float>> work(kFftSize);
        QElapsedTimer clock;
        clock.start();
        while (m_run) {
            Sleep(10);
            UINT32 packet = 0;
            while (SUCCEEDED(captureClient->GetNextPacketSize(&packet)) && packet > 0) {
                BYTE *data = nullptr;
                UINT32 frames = 0;
                DWORD flags = 0;
                if (FAILED(captureClient->GetBuffer(&data, &frames, &flags, nullptr, nullptr)))
                    break;
                const auto *samples = reinterpret_cast<const float *>(data);
                for (UINT32 f = 0; f < frames; ++f) {
                    float mono = 0;
                    if (!(flags & AUDCLNT_BUFFERFLAGS_SILENT))
                        for (int c = 0; c < channels; ++c)
                            mono += samples[f * channels + c];
                    ring[head] = mono / float(channels);
                    head = (head + 1) % kFftSize;
                }
                captureClient->ReleaseBuffer(frames);
                fresh = true;
            }
            if (clock.elapsed() < kFrameMs)
                continue;
            clock.restart();
            QList<float> lv(kBands, 0.0f);
            if (fresh) {
                for (int i = 0; i < kFftSize; ++i) {
                    const float hann = 0.5f - 0.5f * std::cos(2.0f * std::numbers::pi_v<float> * i / (kFftSize - 1));
                    work[size_t(i)] = {ring[(head + size_t(i)) % kFftSize] * hann, 0.0f};
                }
                spectrum::fft(work);
                lv = spectrum::levels(work, edges, kFftSize);
                fresh = false;
            }
            QPointer<AudioSpectrum> self(this);
            QMetaObject::invokeMethod(this, [self, lv] {
                if (self)
                    self->publish(lv);
            }, Qt::QueuedConnection);
        }
        client->Stop();
    }
    CoTaskMemFree(format);
    release(captureClient);
    release(client);
    release(device);
    release(enumerator);
    CoUninitialize();
}

// Fil principal : lissage, puis publication seulement si quelque chose bouge (au silence, plus aucune image).
void AudioSpectrum::publish(const QList<float> &raw)
{
    bool moving = false;
    float loudest = 0;
    for (int i = 0; i < kBands && i < raw.size(); ++i) {
        const qreal next = std::max(qreal(raw[i]), m_levels[i] * kDecay);
        const qreal snapped = next < 0.01 ? 0.0 : next;
        if (snapped != m_levels[i])
            moving = true;
        m_levels[i] = snapped;
        loudest = std::max(loudest, raw[i]);
    }
    m_silentFrames = loudest > 0.02f ? 0 : std::min(m_silentFrames + 1, 1 << 20);
    const bool playing = m_silentFrames < kSilentFrames;
    if (playing != m_playing) {
        m_playing = playing;
        if (qEnvironmentVariableIsSet("AZURIA_TRACE_SPECTRE"))
            qInfo("Visualiseur : %s (bande la plus forte %.2f)", playing ? "son détecté" : "silence", loudest);
        emit playingChanged();
    }
    if (moving)
        emit levelsChanged();
}

} // namespace azuria

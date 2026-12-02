#include "wallpapercache.h"

#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QImage>
#include <QImageReader>
#include <QPointer>
#include <QSaveFile>
#include <QStandardPaths>
#include <QThreadPool>
#include <QUrl>
#include <QtEndian>

#include <algorithm>
#include <mutex>
#include <thread>
#include <vector>

#include "bc7enc.h"

namespace {

constexpr quint32 GL_COMPRESSED_RGBA_BPTC_UNORM = 0x8E8C;
constexpr quint32 GL_RGBA = 0x1908;

// Décode `path` pour couvrir `target` (pixels physiques), recadré au centre, en RGBA 8 bits.
QImage decodeCover(const QString &path, QSize target)
{
    QImageReader reader(path);
    reader.setAutoTransform(true);
    const QSize full = reader.size();
    if (!full.isValid() || target.isEmpty())
        return {};

    const qreal scale = std::max(qreal(target.width()) / full.width(), qreal(target.height()) / full.height());
    const QSize scaled(qCeil(full.width() * scale), qCeil(full.height() * scale));

    QImage image;
    if (reader.supportsOption(QImageIOHandler::ScaledSize)) {
        reader.setScaledSize(scaled); // JPEG : décodage directement réduit
        image = reader.read();
    } else {
        image = reader.read();        // PNG, WebP : décodage complet, puis réduction
        if (!image.isNull() && image.size() != scaled)
            image = image.scaled(scaled, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    }
    if (image.isNull())
        return {};
    const QRect crop((image.width() - target.width()) / 2, (image.height() - target.height()) / 2,
                     target.width(), target.height());
    return image.copy(crop).convertToFormat(QImage::Format_RGBA8888);
}

// Compresse une image RGBA (dimensions multiples de 4) en blocs BC7, sur plusieurs fils.
QByteArray encodeBc7(const QImage &image)
{
    static std::once_flag once;
    std::call_once(once, [] { bc7enc_compress_block_init(); });

    const int bw = image.width() / 4;
    const int bh = image.height() / 4;
    QByteArray out(qsizetype(bw) * bh * BC7ENC_BLOCK_SIZE, Qt::Uninitialized);

    bc7enc_compress_block_params params;
    bc7enc_compress_block_params_init(&params);
    params.m_max_partitions_mode = 16; // bon compromis qualité / temps pour une photo

    const int threads = std::clamp(int(std::thread::hardware_concurrency()) / 2, 1, 8);
    std::vector<std::thread> pool;
    for (int t = 0; t < threads; ++t) {
        pool.emplace_back([&, t] {
            quint8 pixels[16 * 4];
            for (int by = t; by < bh; by += threads) {
                for (int bx = 0; bx < bw; ++bx) {
                    for (int row = 0; row < 4; ++row)
                        memcpy(pixels + row * 16, image.constScanLine(by * 4 + row) + bx * 16, 16);
                    bc7enc_compress_block(out.data() + (qsizetype(by) * bw + bx) * BC7ENC_BLOCK_SIZE, pixels, &params);
                }
            }
        });
    }
    for (auto &th : pool)
        th.join();
    return out;
}

// Fichier KTX 1 à un seul niveau, que Qt Quick sait charger comme texture compressée (`Image`).
bool writeKtx(const QString &file, int width, int height, const QByteArray &blocks)
{
    QSaveFile f(file);
    if (!f.open(QIODevice::WriteOnly))
        return false;
    static const char id[12] = {char(0xAB), 'K', 'T', 'X', ' ', '1', '1', char(0xBB), '\r', '\n', '\x1A', '\n'};
    f.write(id, 12);
    const quint32 header[13] = {
        0x04030201,                     // endianness
        0, 1, 0,                        // glType, glTypeSize, glFormat (compressé)
        GL_COMPRESSED_RGBA_BPTC_UNORM,  // glInternalFormat
        GL_RGBA,                        // glBaseInternalFormat
        quint32(width), quint32(height), 0,
        0, 1, 1,                        // tableaux, faces, niveaux
        0,                              // clé/valeur
    };
    f.write(reinterpret_cast<const char *>(header), sizeof(header));
    const quint32 size = quint32(blocks.size());
    f.write(reinterpret_cast<const char *>(&size), 4);
    f.write(blocks);
    return f.commit();
}

QString cacheFile(const QString &path, int width, int height)
{
    const QFileInfo info(path);
    QCryptographicHash hash(QCryptographicHash::Sha1);
    hash.addData(QStringLiteral("%1|%2|%3|%4x%5|bc7-v1")
                     .arg(info.absoluteFilePath())
                     .arg(info.lastModified().toMSecsSinceEpoch())
                     .arg(info.size())
                     .arg(width)
                     .arg(height)
                     .toUtf8());
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) // %LOCALAPPDATA%
                        + QStringLiteral("/Azuria/cache/fonds");
    QDir().mkpath(dir);
    return dir + u'/' + QString::fromLatin1(hash.result().toHex()) + QStringLiteral(".ktx");
}

} // namespace

WallpaperCache::WallpaperCache(QObject *parent) : QObject(parent) {}

void WallpaperCache::prepare(const QString &source, int width, int height)
{
    // Les blocs BC font 4×4 : on arrondit au multiple de 4 supérieur (quelques pixels de plus, invisibles).
    const int w = (width + 3) / 4 * 4;
    const int h = (height + 3) / 4 * 4;
    const QString path = QUrl(source).toLocalFile();
    QPointer<WallpaperCache> self(this);

    QThreadPool::globalInstance()->start([self, source, path, width, height, w, h] {
        QElapsedTimer timer;
        timer.start();
        const QString ktx = cacheFile(path, w, h);
        bool ok = QFile::exists(ktx);
        if (!ok) {
            const QImage image = decodeCover(path, QSize(w, h));
            ok = !image.isNull() && writeKtx(ktx, w, h, encodeBc7(image));
        }
        const int ms = int(timer.elapsed());
        const QString url = ok ? QUrl::fromLocalFile(ktx).toString() : QString();
        QMetaObject::invokeMethod(QCoreApplication::instance(), [self, source, width, height, url, ms] {
            if (self)
                emit self->prepared(source, width, height, url, ms);
        }, Qt::QueuedConnection);
    });
}

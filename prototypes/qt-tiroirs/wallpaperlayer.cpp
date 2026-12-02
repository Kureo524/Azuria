#include "wallpaperlayer.h"

#include <QCoreApplication>
#include <QFile>
#include <QPointer>
#include <QQuickWindow>
#include <QSGSimpleTextureNode>
#include <QSGTexture>
#include <rhi/qrhi.h>
#include <QThreadPool>
#include <QDebug>

#include <d3d11.h>

namespace {

// Lit un KTX 1 à un niveau écrit par WallpaperCache : dimensions et blocs BC7.
bool readKtx(const QString &path, QSize *size, QByteArray *blocks)
{
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly))
        return false;
    const QByteArray all = f.readAll();
    constexpr int headerSize = 12 + 13 * 4;
    if (all.size() < headerSize + 4)
        return false;
    const auto *h = reinterpret_cast<const quint32 *>(all.constData() + 12);
    if (h[0] != 0x04030201 || h[4] != 0x8E8C)
        return false;
    const int width = int(h[6]);
    const int height = int(h[7]);
    const quint32 bytesOfKeyValue = h[12];
    const qsizetype offset = headerSize + bytesOfKeyValue;
    const quint32 imageSize = *reinterpret_cast<const quint32 *>(all.constData() + offset);
    if (width % 4 || height % 4 || imageSize != quint32((width / 4) * (height / 4) * 16)
        || all.size() < offset + 4 + qsizetype(imageSize))
        return false;
    *size = QSize(width, height);
    *blocks = all.mid(offset + 4, imageSize);
    return true;
}

// Nœud qui possède la texture D3D11 et son enveloppe Qt.
class Bc7Node : public QSGSimpleTextureNode
{
public:
    ~Bc7Node() override { reset(); }
    void reset()
    {
        delete m_texture;
        m_texture = nullptr;
        if (m_native) {
            m_native->Release();
            m_native = nullptr;
        }
    }
    void adopt(ID3D11Texture2D *native, QSGTexture *texture)
    {
        setTexture(texture); // avant reset : le nœud ne doit jamais pointer une texture détruite
        reset();
        m_native = native;
        m_texture = texture;
    }

private:
    ID3D11Texture2D *m_native = nullptr;
    QSGTexture *m_texture = nullptr;
};

} // namespace

WallpaperLayer::WallpaperLayer(QQuickItem *parent) : QQuickItem(parent)
{
    setFlag(ItemHasContents, true);
}

void WallpaperLayer::setFile(const QUrl &file)
{
    if (file == m_file)
        return;
    m_file = file;
    emit fileChanged();
    setReady(false);
    const int generation = ++m_generation;
    m_blocks.clear();
    if (m_file.isEmpty()) {
        m_blocks.clear();
        m_drop = true;
        update();
        return;
    }
    const QString path = m_file.toLocalFile();
    QPointer<WallpaperLayer> self(this);
    QThreadPool::globalInstance()->start([self, path, generation] {
        QSize size;
        QByteArray blocks;
        if (!readKtx(path, &size, &blocks))
            qWarning() << "Fond illisible :" << path;
        QMetaObject::invokeMethod(QCoreApplication::instance(), [self, size, blocks = std::move(blocks), generation]() mutable {
            if (!self || generation != self->m_generation || blocks.isEmpty())
                return;
            self->m_size = size;
            self->m_blocks = std::move(blocks);
            self->update();
        }, Qt::QueuedConnection);
    });
}

QSGNode *WallpaperLayer::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *)
{
    auto *node = static_cast<Bc7Node *>(oldNode);
    // Une demande de vidage peut rester en attente (fenêtre masquée : pas de synchronisation) ; elle ne doit pas
    // empêcher la nouvelle image d'arriver (« Fond suivant » qui ne marchait qu'une fois sur deux).
    if (m_drop) {
        m_drop = false;
        delete node;
        node = nullptr;
        if (m_blocks.isEmpty())
            return nullptr;
    }
    if (!m_blocks.isEmpty()) {
        auto *ri = window()->rendererInterface();
        auto *device = static_cast<ID3D11Device *>(ri->getResource(window(), QSGRendererInterface::DeviceResource));
        ID3D11Texture2D *native = nullptr;
        if (device) {
            D3D11_TEXTURE2D_DESC desc{};
            desc.Width = UINT(m_size.width());
            desc.Height = UINT(m_size.height());
            desc.MipLevels = 1;
            desc.ArraySize = 1;
            desc.Format = DXGI_FORMAT_BC7_UNORM;
            desc.SampleDesc.Count = 1;
            desc.Usage = D3D11_USAGE_IMMUTABLE;
            desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;
            D3D11_SUBRESOURCE_DATA data{};
            data.pSysMem = m_blocks.constData();
            data.SysMemPitch = UINT(m_size.width() / 4 * 16); // une ligne de blocs
            if (FAILED(device->CreateTexture2D(&desc, &data, &native)))
                native = nullptr;
        }
        m_blocks = QByteArray(); // libéré : seule reste la texture compressée
        // Enveloppe RHI au bon format (fromNative suppose du RGBA8), puis texture Qt Quick qui la possède.
        QRhiTexture *rhiTexture = nullptr;
        if (native) {
            rhiTexture = window()->rhi()->newTexture(QRhiTexture::BC7, m_size);
            if (!rhiTexture->createFrom({quint64(native), 0})) {
                delete rhiTexture;
                rhiTexture = nullptr;
                native->Release();
                native = nullptr;
            }
        }
        if (native) {
            QSGTexture *texture = window()->createTextureFromRhiTexture(rhiTexture, QQuickWindow::TextureIsOpaque);
            if (!node) {
                node = new Bc7Node;
                node->setFiltering(QSGTexture::Linear);
            }
            node->adopt(native, texture);
            QMetaObject::invokeMethod(this, [this] { setReady(true); }, Qt::QueuedConnection);
        } else {
            qWarning("Création de la texture BC7 impossible");
        }
    }
    if (node)
        node->setRect(boundingRect());
    return node;
}

void WallpaperLayer::setReady(bool ready)
{
    if (ready == m_ready)
        return;
    m_ready = ready;
    emit readyChanged();
}

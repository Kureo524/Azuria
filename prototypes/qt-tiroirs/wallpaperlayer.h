#pragma once

#include <QByteArray>
#include <QQuickItem>
#include <QSize>
#include <QUrl>

// Affiche un fond préparé par WallpaperCache (fichier KTX en BC7). Le fichier est lu hors du fil principal, la
// texture BC7 est créée directement sur le périphérique D3D11 de la fenêtre (Qt Quick ne sait pas lire le BC7
// depuis un fichier), puis les données en mémoire sont libérées : il ne reste que la texture compressée.
class WallpaperLayer : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT

    Q_PROPERTY(QUrl file READ file WRITE setFile NOTIFY fileChanged)
    Q_PROPERTY(bool ready READ isReady NOTIFY readyChanged)

public:
    explicit WallpaperLayer(QQuickItem *parent = nullptr);

    QUrl file() const { return m_file; }
    void setFile(const QUrl &file);
    bool isReady() const { return m_ready; }

signals:
    void fileChanged();
    void readyChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *) override;

private:
    void setReady(bool ready);

    QUrl m_file;
    QByteArray m_blocks;   // blocs BC7 en attente d'envoi au GPU ; vidés juste après
    QSize m_size;
    bool m_drop = false;
    bool m_ready = false;
    int m_generation = 0;
};

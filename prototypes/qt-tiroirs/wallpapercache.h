#pragma once

#include <QObject>
#include <QQmlEngine>
#include <QString>

// Prépare un fond d'écran pour l'affichage le plus léger possible : décodé hors du fil principal, recadré à la
// taille de l'écran, compressé en BC7 (4 fois plus petit qu'une texture RGBA, décompressé par le GPU) et mis en
// cache sur disque au format KTX. La deuxième fois, il est prêt tout de suite.
class WallpaperCache : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

public:
    explicit WallpaperCache(QObject *parent = nullptr);

    // `source` : URL file:/// de l'image ; `width`, `height` : taille de l'écran en pixels physiques.
    // Émet `prepared(source, width, height, ktxUrl)` (ktxUrl vide en cas d'échec).
    Q_INVOKABLE void prepare(const QString &source, int width, int height);

signals:
    void prepared(const QString &source, int width, int height, const QString &ktxUrl, int encodeMs);
};

#pragma once

#include <QDateTime>
#include <QObject>
#include <QSet>
#include <QString>
#include <QStringList>

#include "config.h"

// Fonds d'écran (docs/plan-refonte.md, phase 3). Au repos, c'est Windows qui affiche le fond, posé pour tous les
// bureaux virtuels : c'est lui que montre l'animation de changement de bureau (Ctrl+Win+flèche). Le fondu d'un
// changement est fait par le shell (fenêtre de fondu dans le WorkerW, src/shell/wallpaper) ; ce service garde la
// liste, les miniatures, et donne le fond à Windows une fois le fondu fini.
namespace azuria {

namespace wallpaper {

// Dossier des fonds : `configured` s'il est donné ; sinon Images\Wallpapers, ou Images\Wallpaper (comme le premier
// Azuria). Vide si aucun n'existe.
QString folder(const QString &configured);
// Les images du dossier (png, jpg, jpeg, webp, bmp), triées par nom, en chemins absolus.
QStringList list(const QString &folder);
// Fichier de miniature (≈ 320 px, JPEG) dans `cacheDir` : son nom dépend du chemin, de la date et de la taille de
// l'image, ce qui l'invalide quand l'image change.
QString thumbnailFile(const QString &cacheDir, const QString &path, const QDateTime &modified, qint64 size);

} // namespace wallpaper

class WallpaperService : public QObject
{
    Q_OBJECT
    // Fond affiché par Windows (chemin absolu).
    Q_PROPERTY(QString current READ current NOTIFY currentChanged)
    // Fond demandé : les fenêtres de fondu de chaque écran le suivent.
    Q_PROPERTY(QString requested READ requested NOTIFY requestedChanged)
    Q_PROPERTY(QStringList wallpapers READ wallpapers NOTIFY wallpapersChanged)

public:
    explicit WallpaperService(Config *config, QObject *parent = nullptr);

    QString current() const { return m_current; }
    QString requested() const { return m_requested; }
    QStringList wallpapers() const { return m_list; }

    // Demande un fond (fichier image existant). Faux si le fichier est introuvable ou n'est pas une image lisible.
    Q_INVOKABLE bool request(const QString &path);
    // Un fond au hasard dans le dossier, autre que l'actuel. Faux si le dossier est vide.
    Q_INVOKABLE bool requestRandom();
    // Le fondu de l'écran est fini : Windows reçoit le fond, une seule fois pour tous les écrans, en tâche de fond.
    // `applied(path)` est émis quand il l'a posé (tout de suite s'il l'avait déjà).
    Q_INVOKABLE void commit(const QString &path);

    // Miniature d'un fond, en URL file:///. Vide si elle n'est pas encore prête : elle est alors générée en tâche
    // de fond, et `thumbnailReady` est émis.
    Q_INVOKABLE QString thumbnail(const QString &path);

    void refreshList();

signals:
    void currentChanged();
    void requestedChanged();
    void wallpapersChanged();
    void applied(const QString &path);
    void thumbnailReady(const QString &path, const QString &url);

private:
    Config *m_config;
    QString m_current;
    QString m_requested;
    QString m_applying;   // pose en cours chez Windows
    QString m_pending;    // demandée pendant la pose en cours : posée juste après
    QStringList m_list;
    QSet<QString> m_thumbsPending;
};

} // namespace azuria

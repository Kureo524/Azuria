#pragma once

#include <QFileSystemWatcher>
#include <QJsonObject>
#include <QObject>
#include <QStringList>
#include <QTimer>
#include <QVariant>

// Configuration d'Azuria : %APPDATA%\Azuria\shell.json (docs/config.md).
//
// Les valeurs par défaut sont fusionnées avec le fichier : une clé absente, ou d'un type différent de celui par
// défaut, garde sa valeur par défaut (et l'écart est signalé dans warnings()). Le fichier est relu à chaud quand
// il change sur le disque.
namespace azuria {

class Config : public QObject
{
    Q_OBJECT

public:
    explicit Config(const QString &path = defaultPath(), QObject *parent = nullptr);

    static QString defaultPath();
    static QJsonObject defaults();

    // Fusion pure (testable) : `user` par-dessus `base`, en gardant les types de `base`. Les écarts sont ajoutés à
    // `warnings` sous la forme « chemin.de.la.clé : raison ».
    static QJsonObject merge(const QJsonObject &base, const QJsonObject &user, QStringList *warnings,
                             const QString &prefix = {});

    // Lit le fichier (le crée avec les valeurs par défaut s'il n'existe pas, en reprenant les réglages de l'ancien
    // shell C# s'il y en a) et surveille ses changements.
    void load();

    QJsonObject values() const { return m_values; }
    QStringList warnings() const { return m_warnings; }
    QString path() const { return m_path; }

    // Valeur par chemin pointé : « appearance.variant ». QVariant invalide si le chemin n'existe pas.
    QVariant value(const QString &dottedPath) const;
    // Écrit une valeur dans le fichier (le rechargement suit, par la surveillance du fichier).
    bool setValue(const QString &dottedPath, const QVariant &value);

signals:
    void changed();

private:
    void reload();
    void watch();

    QString m_path;
    QJsonObject m_values;
    QStringList m_warnings;
    QFileSystemWatcher m_watcher;
    QTimer m_debounce;
};

} // namespace azuria

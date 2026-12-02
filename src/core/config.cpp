#include "config.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QSaveFile>
#include <QStandardPaths>

namespace azuria {

namespace {

QJsonObject readJsonObject(const QString &path, QString *error)
{
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly)) {
        if (error)
            *error = QStringLiteral("illisible");
        return {};
    }
    QByteArray bytes = f.readAll();
    if (bytes.startsWith("\xEF\xBB\xBF")) // marque d'ordre des octets (Bloc-notes, PowerShell) : refusée par Qt
        bytes.remove(0, 3);
    QJsonParseError parse{};
    const QJsonDocument doc = QJsonDocument::fromJson(bytes, &parse);
    if (parse.error != QJsonParseError::NoError || !doc.isObject()) {
        if (error)
            *error = parse.error != QJsonParseError::NoError
                         ? QStringLiteral("JSON invalide (%1, position %2)").arg(parse.errorString()).arg(parse.offset)
                         : QStringLiteral("la racine doit être un objet");
        return {};
    }
    return doc.object();
}

bool writeJsonObject(const QString &path, const QJsonObject &object)
{
    QDir().mkpath(QFileInfo(path).absolutePath());
    QSaveFile f(path);
    if (!f.open(QIODevice::WriteOnly))
        return false;
    f.write(QJsonDocument(object).toJson(QJsonDocument::Indented));
    return f.commit();
}

bool sameKind(const QJsonValue &a, const QJsonValue &b)
{
    if (a.type() == b.type())
        return true;
    return a.isDouble() && b.isDouble();
}

QJsonObject setPath(QJsonObject object, const QStringList &keys, int index, const QJsonValue &value)
{
    const QString &key = keys.at(index);
    if (index == keys.size() - 1) {
        object.insert(key, value);
        return object;
    }
    object.insert(key, setPath(object.value(key).toObject(), keys, index + 1, value));
    return object;
}

} // namespace

Config::Config(const QString &path, QObject *parent) : QObject(parent), m_path(path)
{
    // L'Explorateur et les éditeurs écrivent souvent un fichier en plusieurs fois : on attend qu'il soit stable.
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(150);
    connect(&m_debounce, &QTimer::timeout, this, &Config::reload);
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, &m_debounce, qOverload<>(&QTimer::start));
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, &m_debounce, qOverload<>(&QTimer::start));
    m_values = defaults();
}

QString Config::defaultPath()
{
    // %APPDATA%\Azuria (itinérant), comme l'ancien shell : GenericConfigLocation donnerait %LOCALAPPDATA%.
    const QString roaming = qEnvironmentVariable("APPDATA");
    const QString base = roaming.isEmpty() ? QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation)
                                           : roaming;
    return QDir(base).filePath(QStringLiteral("Azuria/shell.json"));
}

QJsonObject Config::defaults()
{
    return QJsonObject{
        {"appearance", QJsonObject{
             // "dynamic" : couleur tirée du fond d'écran ; sinon une couleur "#rrggbb".
             {"scheme", "dynamic"},
             {"variant", "tonalSpot"},
             {"mode", "dark"},
             {"anim", QJsonObject{{"scale", 1.0}}},
             {"transparency", QJsonObject{{"enabled", false}, {"base", 0.85}, {"layers", 0.4}}},
         }},
        {"border", QJsonObject{{"thickness", 10}, {"rounding", 25}}},
        // Barre verticale (docs/plan-refonte.md, phase 4), à gauche de l'écran principal.
        {"bar", QJsonObject{{"persistent", true}, {"width", 48}, {"workspaces", 5}}},
        // Bureau (docs/plan-refonte.md, phase 3) : coûtent une fenêtre permanente, donc désactivés par défaut.
        {"background", QJsonObject{{"clock", false}, {"visualiser", false}}},
        {"paths", QJsonObject{{"wallpaperDir", ""}}},
        {"tiling", QJsonObject{{"enabled", true}, {"focusFollowsMouse", true}}},
        {"general", QJsonObject{{"startWithWindows", false}}},
    };
}

QJsonObject Config::merge(const QJsonObject &base, const QJsonObject &user, QStringList *warnings,
                          const QString &prefix)
{
    QJsonObject out = base;
    for (auto it = user.begin(); it != user.end(); ++it) {
        const QString path = prefix.isEmpty() ? it.key() : prefix + u'.' + it.key();
        if (!base.contains(it.key())) {
            if (warnings)
                *warnings << QStringLiteral("%1 : clé inconnue, ignorée").arg(path);
            continue;
        }
        const QJsonValue def = base.value(it.key());
        if (!sameKind(def, it.value())) {
            if (warnings)
                *warnings << QStringLiteral("%1 : type inattendu, valeur par défaut gardée").arg(path);
            continue;
        }
        if (def.isObject())
            out.insert(it.key(), merge(def.toObject(), it.value().toObject(), warnings, path));
        else
            out.insert(it.key(), it.value());
    }
    return out;
}

void Config::load()
{
    if (!QFileInfo::exists(m_path)) {
        QJsonObject initial = defaults();
        // Reprise des réglages de l'ancien shell C# (settings.json, même dossier) : pavage et focus.
        const QString legacy = QFileInfo(m_path).absoluteDir().filePath(QStringLiteral("settings.json"));
        QString error;
        const QJsonObject old = readJsonObject(legacy, &error);
        if (!old.isEmpty()) {
            QJsonObject tiling = initial.value("tiling").toObject();
            if (old.value("Tiling").isBool())
                tiling.insert("enabled", old.value("Tiling"));
            if (old.value("FocusFollowsMouse").isBool())
                tiling.insert("focusFollowsMouse", old.value("FocusFollowsMouse"));
            initial.insert("tiling", tiling);
        }
        writeJsonObject(m_path, initial);
    }
    reload();
    watch();
}

void Config::reload()
{
    QString error;
    const QJsonObject user = readJsonObject(m_path, &error);
    QStringList warnings;
    if (!error.isEmpty())
        warnings << QStringLiteral("%1 : %2, valeurs par défaut utilisées").arg(m_path, error);
    const QJsonObject merged = merge(defaults(), user, &warnings);
    m_warnings = warnings;
    watch(); // un fichier remplacé (écriture atomique) n'est plus surveillé
    if (merged == m_values)
        return;
    m_values = merged;
    emit changed();
}

void Config::watch()
{
    if (!m_watcher.files().contains(m_path) && QFileInfo::exists(m_path))
        m_watcher.addPath(m_path);
    const QString dir = QFileInfo(m_path).absolutePath();
    if (!m_watcher.directories().contains(dir) && QFileInfo::exists(dir))
        m_watcher.addPath(dir);
}

QVariant Config::value(const QString &dottedPath) const
{
    QJsonValue v = m_values;
    for (const QString &key : dottedPath.split(u'.')) {
        if (!v.isObject() || !v.toObject().contains(key))
            return {};
        v = v.toObject().value(key);
    }
    return v.toVariant();
}

bool Config::setValue(const QString &dottedPath, const QVariant &value)
{
    QString error;
    QJsonObject user = readJsonObject(m_path, &error);
    user = setPath(user, dottedPath.split(u'.'), 0, QJsonValue::fromVariant(value));
    if (!writeJsonObject(m_path, user))
        return false;
    reload();
    return true;
}

} // namespace azuria

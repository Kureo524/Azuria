#include "cli.h"

#include <QFileInfo>

#include "scheme.h"

namespace azuria::cli {

const QStringList &panels()
{
    static const QStringList list = {QStringLiteral("bar"),     QStringLiteral("dashboard"),
                                     QStringLiteral("launcher"), QStringLiteral("sidebar"),
                                     QStringLiteral("utilities"), QStringLiteral("session")};
    return list;
}

QString usage()
{
    return QStringLiteral(
        "Usage :\n"
        "  azuria                                  lance le shell\n"
        "  azuria shell toggle <panneau>           ouvre ou range un panneau (%1)\n"
        "  azuria shell gallery                    ouvre la galerie des composants\n"
        "  azuria shell quit                       quitte le shell\n"
        "  azuria wallpaper -f <fichier>           change de fond d'écran\n"
        "  azuria wallpaper -r                     fond d'écran au hasard\n"
        "  azuria scheme set [-n dynamic|#rrggbb] [-v <variante>] [-m dark|light]\n"
        "                                          règle le schéma de couleurs (variantes : %2)\n"
        "  azuria --help | --version\n")
        .arg(panels().join(QStringLiteral(", ")), scheme::variants().join(QStringLiteral(", ")));
}

namespace {

Command fail(const QString &message)
{
    Command c;
    c.error = message;
    return c;
}

// Lit des options « -x valeur » ; `allowed` associe chaque option à sa clé.
bool readOptions(const QStringList &args, int from, const QList<QPair<QString, QString>> &allowed,
                 QVariantMap *out, QString *error)
{
    for (int i = from; i < args.size(); ++i) {
        QString key;
        for (const auto &[flag, name] : allowed)
            if (args.at(i) == flag)
                key = name;
        if (key.isEmpty()) {
            *error = QStringLiteral("option inconnue : %1").arg(args.at(i));
            return false;
        }
        if (i + 1 >= args.size()) {
            *error = QStringLiteral("valeur manquante après %1").arg(args.at(i));
            return false;
        }
        out->insert(key, args.at(++i));
    }
    return true;
}

} // namespace

Command parse(const QStringList &args)
{
    if (args.isEmpty())
        return {};
    const QString first = args.first();
    if (first == QLatin1StringView("--help") || first == QLatin1StringView("-h") || first == QLatin1StringView("help"))
        return Command{QStringLiteral("help"), {}, {}, {}};
    if (first == QLatin1StringView("--version") || first == QLatin1StringView("-v"))
        return Command{QStringLiteral("version"), {}, {}, {}};

    if (first == QLatin1StringView("shell")) {
        const QString action = args.value(1);
        if (action == QLatin1StringView("toggle")) {
            const QString panel = args.value(2);
            if (!panels().contains(panel))
                return fail(QStringLiteral("panneau inconnu : « %1 » (attendu : %2)")
                                .arg(panel, panels().join(QStringLiteral(", "))));
            if (args.size() > 3)
                return fail(QStringLiteral("argument en trop : %1").arg(args.at(3)));
            return Command{QStringLiteral("shell"), action, {{QStringLiteral("panel"), panel}}, {}};
        }
        if (action == QLatin1StringView("gallery") || action == QLatin1StringView("quit")) {
            if (args.size() > 2)
                return fail(QStringLiteral("argument en trop : %1").arg(args.at(2)));
            return Command{QStringLiteral("shell"), action, {}, {}};
        }
        return fail(QStringLiteral("action inconnue pour « shell » : « %1 »").arg(action));
    }

    if (first == QLatin1StringView("wallpaper")) {
        if (args.value(1) == QLatin1StringView("-r") && args.size() == 2)
            return Command{QStringLiteral("wallpaper"), QStringLiteral("random"), {}, {}};
        if (args.value(1) == QLatin1StringView("-f")) {
            if (args.size() != 3)
                return fail(QStringLiteral("usage : azuria wallpaper -f <fichier>"));
            // Chemin absolu, résolu ici : le shell ne tourne pas dans le dossier de la console.
            return Command{QStringLiteral("wallpaper"), QStringLiteral("file"),
                           {{QStringLiteral("file"), QFileInfo(args.at(2)).absoluteFilePath()}}, {}};
        }
        return fail(QStringLiteral("usage : azuria wallpaper -f <fichier> | -r"));
    }

    if (first == QLatin1StringView("scheme")) {
        if (args.value(1) != QLatin1StringView("set"))
            return fail(QStringLiteral("usage : azuria scheme set [-n …] [-v …] [-m …]"));
        Command c{QStringLiteral("scheme"), QStringLiteral("set"), {}, {}};
        QString error;
        if (!readOptions(args, 2, {{"-n", "name"}, {"-v", "variant"}, {"-m", "mode"}}, &c.options, &error))
            return fail(error);
        if (c.options.isEmpty())
            return fail(QStringLiteral("rien à régler : donnez -n, -v ou -m"));
        const QString name = c.options.value("name").toString();
        if (c.options.contains("name") && name != QLatin1StringView("dynamic")
            && !(name.startsWith(u'#') && name.size() == 7 && QColor::isValidColorName(name)))
            return fail(QStringLiteral("schéma inconnu : « %1 » (attendu : dynamic ou #rrggbb)").arg(name));
        const QString variant = c.options.value("variant").toString();
        if (c.options.contains("variant") && !scheme::isVariant(variant))
            return fail(QStringLiteral("variante inconnue : « %1 »").arg(variant));
        const QString mode = c.options.value("mode").toString();
        if (c.options.contains("mode") && mode != QLatin1StringView("dark") && mode != QLatin1StringView("light"))
            return fail(QStringLiteral("mode inconnu : « %1 » (attendu : dark ou light)").arg(mode));
        return c;
    }

    return fail(QStringLiteral("commande inconnue : « %1 »").arg(first));
}

QJsonObject Command::toJson() const
{
    return QJsonObject{{"group", group}, {"action", action}, {"options", QJsonObject::fromVariantMap(options)}};
}

Command Command::fromJson(const QJsonObject &json)
{
    return Command{json.value("group").toString(), json.value("action").toString(),
                   json.value("options").toObject().toVariantMap(), {}};
}

} // namespace azuria::cli

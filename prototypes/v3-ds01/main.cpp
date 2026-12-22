// Scène de référence DS-01 en Qt Quick : cadre, launcher et satellite, sur un fond dessiné.
//
//   ds01.exe                          plein écran, interactif ; enregistrer DESIGN_TOKENS.json l'actualise en direct
//   ds01.exe --window                 dans une fenêtre
//   ds01.exe --tokens fichier.json    autres jetons
//   ds01.exe --render dossier --size 1536x864     une image par état, plus checks.json ; l'échelle vient de
//                                                 QT_SCALE_FACTOR (voir render.ps1)

#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileSystemWatcher>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QSurfaceFormat>
#include <QTimer>

// Une seule source pour les jetons. Un fichier invalide (en cours d'écriture, faute de frappe) ne casse rien : on garde
// les valeurs précédentes et on montre l'erreur.
class TokenStore : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantMap values READ values NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)

public:
    explicit TokenStore(const QString &path) : m_path(path)
    {
        load();
        m_watcher.addPath(path);
        connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, [this] {
            // Beaucoup d'éditeurs remplacent le fichier : il faut le surveiller à nouveau.
            QTimer::singleShot(15, this, [this] {
                load();
                if (!m_watcher.files().contains(m_path))
                    m_watcher.addPath(m_path);
            });
        });
    }
    QVariantMap values() const { return m_values; }
    QString error() const { return m_error; }

signals:
    void changed();

private:
    void load()
    {
        QFile f(m_path);
        QJsonParseError e{};
        const QJsonDocument doc = f.open(QIODevice::ReadOnly) ? QJsonDocument::fromJson(f.readAll(), &e) : QJsonDocument();
        m_error = doc.isObject() ? QString() : QStringLiteral("%1 : %2").arg(m_path, e.errorString());
        if (doc.isObject())
            m_values = doc.object().toVariantMap();
        emit changed();
    }
    QString m_path, m_error;
    QVariantMap m_values;
    QFileSystemWatcher m_watcher;
};

int main(int argc, char *argv[])
{
    // Captures : boucle synchrone. Avec la boucle à fil séparé, une fenêtre hors de l'écran perd des formes.
    bool capture = false;
    for (int i = 1; i < argc; ++i)
        capture |= !qstrcmp(argv[i], "--render");
    qputenv("QSG_RENDER_LOOP", capture ? "basic" : "threaded");
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Direct3D11);
    QSurfaceFormat format;
    format.setSamples(8);
    QSurfaceFormat::setDefaultFormat(format);
    QGuiApplication app(argc, argv);
    const QStringList args = app.arguments();
    auto value = [&](const char *name, const QString &fallback) {
        const int i = args.indexOf(QLatin1String(name));
        return i >= 0 && i + 1 < args.size() ? args[i + 1] : fallback;
    };
    const QString beside = QCoreApplication::applicationDirPath() + "/assets";
    const QString assets = QDir(beside).exists() ? beside : QStringLiteral(DS01_DIR);
    for (const char *font : {"/fonts/Inter-Regular.ttf", "/fonts/Inter-Medium.ttf"})
        if (QFontDatabase::addApplicationFont(assets + font) < 0)
            qFatal("police introuvable : %s", font);

    TokenStore tokens(value("--tokens", assets + "/DESIGN_TOKENS.json"));
    if (tokens.values().isEmpty())
        qFatal("%s", qPrintable(tokens.error()));

    const QString out = value("--render", {});
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("TokenStore", &tokens);
    QVariantMap initial{{"still", !out.isEmpty()}};
    if (!out.isEmpty()) {  // dès la création : une fenêtre redimensionnée après coup gardait un contenu minuscule
        const QStringList size = value("--size", "1920x1080").split('x');
        // Un seul pixel sur l'écran, dans le coin : Qt ne dessine pas toutes les formes d'une fenêtre jamais exposée.
        const QRect screen = app.primaryScreen()->geometry();
        initial.insert({{"width", size[0].toInt()}, {"height", size[1].toInt()}, {"x", screen.right()}, {"y", screen.bottom()}});
    }
    engine.setInitialProperties(initial);
    engine.loadFromModule("Ds01", "Main");
    if (engine.rootObjects().isEmpty())
        return 1;
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());

    if (out.isEmpty()) {
        args.contains("--window") ? window->showNormal() : window->showFullScreen();
        return app.exec();
    }

    // Rendu hors de l'écran, à l'échelle demandée : même moteur, mêmes shaders que la version interactive.
    QDir().mkpath(out);
    window->setFlags(Qt::FramelessWindowHint | Qt::Tool | Qt::WindowDoesNotAcceptFocus);
    window->show();
    // Fenêtre de la taille exacte de l'écran, placée en dehors : Windows n'envoie pas de redimensionnement.
    window->contentItem()->setSize(window->size());
    QVariantMap checks;
    QTimer::singleShot(600, window, [&] {
        const QVariantList poses = window->property("poses").toList();
        for (const QVariant &p : poses) {
            const QString name = p.toMap()["name"].toString();
            QMetaObject::invokeMethod(window, "pose", Q_ARG(QVariant, p));
            for (int i = 0; i < 4; ++i)  // laisse les vues se mettre en page
                QCoreApplication::processEvents(QEventLoop::AllEvents, 30);
            const QImage image = window->grabWindow();
            if (!image.save(out + "/" + name + ".png"))
                qFatal("image non écrite : %s", qPrintable(name));
            // Ce qui est vraiment dessiné, pas seulement ce qui est calculé.
            QVariant probes;
            QMetaObject::invokeMethod(window, "probes", Q_RETURN_ARG(QVariant, probes));
            const double dpr = image.devicePixelRatio();
            QVariantList pixels;
            for (const QVariant &v : probes.value<QJSValue>().toVariant().toList()) {
                const QVariantMap m = v.toMap();
                const QRect area = QRectF(m["x"].toDouble() * dpr, m["y"].toDouble() * dpr, qMax(1.0, m["w"].toDouble() * dpr), qMax(1.0, m["h"].toDouble() * dpr)).toRect() & image.rect();
                const QColor want(m["color"].toString());
                int hits = 0;
                for (int y = area.top(); y <= area.bottom(); ++y)
                    for (int x = area.left(); x <= area.right(); ++x) {
                        const QColor c = image.pixelColor(x, y);
                        hits += qAbs(c.red() - want.red()) + qAbs(c.green() - want.green()) + qAbs(c.blue() - want.blue()) <= 24;
                    }
                const double share = area.isEmpty() ? 0 : double(hits) / (area.width() * area.height());
                pixels.append(QVariantMap{{"name", "pixels : " + m["name"].toString()}, {"ok", share >= m["min"].toDouble()}, {"detail", QString::number(share, 'f', 3)}});
            }
            QVariant result;
            QMetaObject::invokeMethod(window, "check", Q_RETURN_ARG(QVariant, result));
            checks[name] = result.value<QJSValue>().toVariant().toList() + pixels;
        }
        QFile f(out + "/checks.json");
        if (f.open(QIODevice::WriteOnly))
            f.write(QJsonDocument(QJsonObject::fromVariantMap(checks)).toJson());
        QCoreApplication::quit();
    });
    return app.exec();
}

#include "main.moc"

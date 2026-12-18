// Scène de référence S1-b, implémentation Qt Quick. Voir ../README.md (SCENE_REFERENCE).
//
//   s1b-qt.exe                       scène interactive : Ctrl+Alt+Espace ouvre ou ferme le launcher
//   s1b-qt.exe --translucent         variante translucide (M02), sans flou : voir README
//   s1b-qt.exe --bench sortie.json   rejoue le scénario du banc, écrit les mesures, puis quitte
//   s1b-qt.exe --pose satellite      état figé pour une capture (favorites, search, commands, satellite)

#include "catalog.h"
#include "nativeframe.h"
#include "shell.h"

#include <QFile>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>

int main(int argc, char *argv[])
{
    // Boucle de rendu dans un fil dédié : la boucle « basic » plafonnait à ~60 i/s (leçon de la V2).
    qputenv("QSG_RENDER_LOOP", "threaded");
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Direct3D11);
    QQuickWindow::setDefaultAlphaBuffer(true);
    QGuiApplication app(argc, argv);

    const QStringList args = app.arguments();
    const bool translucent = args.contains("--translucent");
    const int benchAt = args.indexOf("--bench");

    const QString shared = QStringLiteral(SCENE_SHARED_DIR);
    for (const char *font : {"/fonts/Inter-Regular.ttf", "/fonts/Inter-Medium.ttf"})
        if (QFontDatabase::addApplicationFont(shared + font) < 0)
            qFatal("police introuvable : %s", font);

    // Le design system est lu tel quel depuis DESIGN_TOKENS.json : une seule source.
    QFile tokensFile(shared + "/DESIGN_TOKENS.json");
    if (!tokensFile.open(QIODevice::ReadOnly))
        qFatal("DESIGN_TOKENS.json introuvable");
    const QVariantMap tokens = QJsonDocument::fromJson(tokensFile.readAll()).toVariant().toMap();
    const QVariantMap frame = tokens["frame"].toMap();
    const QString obsidian = tokens["color"].toMap()["surface"].toMap()["obsidian"].toString();

    NativeFrames frames(frame["thickness"].toFloat(), tokens["radius"].toMap()["window"].toFloat(),
                        obsidian.mid(1).toUInt(nullptr, 16));
    Catalog catalog(shared + "/catalog.json");
    Shell shell(frames.monitors(), translucent);

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("Ds", tokens);
    engine.rootContext()->setContextProperty("Catalog", &catalog);
    engine.rootContext()->setContextProperty("Shell", &shell);
    engine.loadFromModule("Scene", "Launcher");
    if (engine.rootObjects().isEmpty())
        return 1;
    auto *launcher = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    launcher->setPersistentGraphics(true);  // réouverture « chaude » (leçon de la V2)
    shell.attach(launcher);
    if (benchAt >= 0 && benchAt + 1 < args.size())
        shell.startBench(args[benchAt + 1]);
    const int poseAt = args.indexOf("--pose");
    if (poseAt >= 0 && poseAt + 1 < args.size())
        shell.startPose(args[poseAt + 1]);
    return app.exec();
}

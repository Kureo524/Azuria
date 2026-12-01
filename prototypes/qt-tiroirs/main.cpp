#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QSGRendererInterface>

int main(int argc, char *argv[])
{
    // D3D11 : le RHI de Qt passe par DirectComposition pour les fenêtres translucides.
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Direct3D11);
    // Canal alpha pour toutes les fenêtres : le cadre est transparent hors de sa forme.
    QQuickWindow::setDefaultAlphaBuffer(true);
    // Une seule boucle de rendu dans le fil principal : les fenêtres partagent un périphérique D3D11
    // (Native::shareGraphicsDevice), dont le contexte immédiat ne doit pas être utilisé par plusieurs fils.
    if (!qEnvironmentVariableIsSet("QSG_RENDER_LOOP"))
        qputenv("QSG_RENDER_LOOP", "basic");

    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("qt-tiroirs"));

    QQmlApplicationEngine engine;
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app,
                     [] { QCoreApplication::exit(1); }, Qt::QueuedConnection);
    engine.loadFromModule("Tiroirs", "Main");
    return app.exec();
}

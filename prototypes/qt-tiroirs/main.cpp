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

    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("qt-tiroirs"));

    QQmlApplicationEngine engine;
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app,
                     [] { QCoreApplication::exit(1); }, Qt::QueuedConnection);
    engine.loadFromModule("Tiroirs", "Main");
    return app.exec();
}

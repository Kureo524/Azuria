#include "shim.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJsonDocument>
#include <QtGui/QFontDatabase>
#include <QtQml/QQmlContext>

#include <algorithm>

void prepareQt()
{
    qputenv("QSG_RENDER_LOOP", "threaded");
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Direct3D11);
    QQuickWindow::setDefaultAlphaBuffer(true);
}

bool addFont(const QString &path)
{
    return QFontDatabase::addApplicationFont(path) >= 0;
}

void setContextObject(QQmlApplicationEngine &engine, const QString &name, QObject *object)
{
    engine.rootContext()->setContextProperty(name, object);
}

bool setContextJson(QQmlApplicationEngine &engine, const QString &name, const QByteArray &json)
{
    const QJsonDocument doc = QJsonDocument::fromJson(json);
    engine.rootContext()->setContextProperty(name, doc.toVariant());
    return !doc.isNull();
}

QQuickWindow *loadWindow(QQmlApplicationEngine &engine, const QString &module, const QString &type)
{
    engine.loadFromModule(module, type);
    if (engine.rootObjects().isEmpty())
        return nullptr;
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    if (window)
        window->setPersistentGraphics(true);
    return window;
}

void onFrameSwapped(QQuickWindow *window, rust::Fn<void()> callback)
{
    // Fil de rendu : le rappel Rust ne touche qu'à un verrou à lui.
    QObject::connect(window, &QQuickWindow::frameSwapped, window, [callback] { callback(); }, Qt::DirectConnection);
}

void quitApp(int code)
{
    QCoreApplication::exit(code);
}

void orderByIndex(QQuickItem &rows)
{
    QList<QQuickItem *> items;
    for (QQuickItem *item : rows.childItems())
        if (item->property("index").isValid())
            items.append(item);
    std::sort(items.begin(), items.end(), [](QQuickItem *a, QQuickItem *b) { return a->property("index").toInt() < b->property("index").toInt(); });
    for (int i = 1; i < items.size(); ++i)
        items[i]->stackAfter(items[i - 1]);
}

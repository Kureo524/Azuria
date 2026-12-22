#pragma once

// Le peu de C++ que CXX-Qt 0.10 ne couvre pas : réglages de QQuickWindow, polices, propriétés de contexte, chargement
// d'un module et horodatage des images.

#include <QtCore/QString>
#include <QtQml/QQmlApplicationEngine>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

#include "rust/cxx.h"

void prepareQt();
bool addFont(const QString &path);
void setContextObject(QQmlApplicationEngine &engine, const QString &name, QObject *object);
bool setContextJson(QQmlApplicationEngine &engine, const QString &name, const QByteArray &json);
QQuickWindow *loadWindow(QQmlApplicationEngine &engine, const QString &module, const QString &type);
void onFrameSwapped(QQuickWindow *window, rust::Fn<void()> callback);
void quitApp(int code);
void orderByIndex(QQuickItem &rows);

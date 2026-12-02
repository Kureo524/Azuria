#pragma once

#include <QJsonObject>
#include <QString>
#include <QStringList>
#include <QVariantMap>

// Ligne de commande d'Azuria (docs/plan-refonte.md, phase 1). Sans argument, l'exe lance le shell ; avec une
// commande, il la transmet au shell déjà lancé (IPC) :
//
//   azuria shell toggle <bar|dashboard|launcher|sidebar|utilities|session>
//   azuria shell gallery | quit
//   azuria wallpaper -f <fichier> | -r
//   azuria scheme set [-n dynamic|#rrggbb] [-v <variante>] [-m dark|light]
//   azuria --help | --version
namespace azuria::cli {

struct Command
{
    QString group;        // "", "shell", "wallpaper", "scheme", "help", "version"
    QString action;       // "toggle", "gallery", "quit", "set", "file", "random"
    QVariantMap options;  // panel, file, name, variant, mode
    QString error;        // non vide : commande invalide (message pour l'utilisateur)

    bool isRun() const { return group.isEmpty() && error.isEmpty(); }
    bool isValid() const { return error.isEmpty(); }

    QJsonObject toJson() const;
    static Command fromJson(const QJsonObject &json);
};

// `arguments` sans le nom de l'exe.
Command parse(const QStringList &arguments);
QString usage();

const QStringList &panels();

} // namespace azuria::cli

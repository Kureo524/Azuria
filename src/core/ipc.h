#pragma once

#include <QLocalServer>
#include <QObject>
#include <functional>

#include "cli.h"

// Canal entre le shell lancé et la ligne de commande : un tube nommé propre à l'utilisateur. Une commande = une
// ligne JSON ; la réponse = une ligne JSON {"ok": bool, "message": "…"}. Sert aussi à garantir une seule instance :
// si le tube répond, le shell tourne déjà.
namespace azuria::ipc {

QString serverName();

struct Reply
{
    bool ok = false;
    QString message;
};

// Envoie une commande au shell lancé. `delivered` faux : aucun shell ne répond.
Reply send(const cli::Command &command, int timeoutMs = 2000, bool *delivered = nullptr);

class Server : public QObject
{
    Q_OBJECT

public:
    using Handler = std::function<Reply(const cli::Command &)>;

    explicit Server(Handler handler, QObject *parent = nullptr);
    // Faux si un autre shell tient déjà le tube.
    bool listen();

private:
    void onConnection();

    Handler m_handler;
    QLocalServer m_server;
};

} // namespace azuria::ipc

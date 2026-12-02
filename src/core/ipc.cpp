#include "ipc.h"

#include <QJsonDocument>
#include <QLocalSocket>

namespace azuria::ipc {

QString serverName()
{
    // Un tube par utilisateur : deux sessions ouvertes sur la même machine ne se voient pas.
    const QString user = qEnvironmentVariable("USERNAME", QStringLiteral("utilisateur"));
    return QStringLiteral("azuria-%1").arg(user.toLower());
}

Reply send(const cli::Command &command, int timeoutMs, bool *delivered)
{
    if (delivered)
        *delivered = false;
    QLocalSocket socket;
    socket.connectToServer(serverName());
    if (!socket.waitForConnected(timeoutMs))
        return {false, QStringLiteral("Azuria ne tourne pas.")};
    socket.write(QJsonDocument(command.toJson()).toJson(QJsonDocument::Compact) + '\n');
    socket.flush();
    if (delivered)
        *delivered = true;
    while (!socket.canReadLine()) {
        if (!socket.waitForReadyRead(timeoutMs))
            return {false, QStringLiteral("Azuria n'a pas répondu.")};
    }
    const QJsonObject reply = QJsonDocument::fromJson(socket.readLine()).object();
    return {reply.value("ok").toBool(), reply.value("message").toString()};
}

Server::Server(Handler handler, QObject *parent) : QObject(parent), m_handler(std::move(handler))
{
    m_server.setSocketOptions(QLocalServer::UserAccessOption);
    connect(&m_server, &QLocalServer::newConnection, this, &Server::onConnection);
}

bool Server::listen()
{
    return m_server.listen(serverName());
}

void Server::onConnection()
{
    while (QLocalSocket *socket = m_server.nextPendingConnection()) {
        connect(socket, &QLocalSocket::disconnected, socket, &QObject::deleteLater);
        connect(socket, &QLocalSocket::readyRead, this, [this, socket] {
            while (socket->canReadLine()) {
                const QJsonObject json = QJsonDocument::fromJson(socket->readLine()).object();
                const Reply reply = m_handler(cli::Command::fromJson(json));
                const QJsonObject out{{"ok", reply.ok}, {"message", reply.message}};
                socket->write(QJsonDocument(out).toJson(QJsonDocument::Compact) + '\n');
                socket->flush();
            }
        });
    }
}

} // namespace azuria::ipc

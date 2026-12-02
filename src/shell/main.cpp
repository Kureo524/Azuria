#include <QGuiApplication>
#include <QTimer>
#include <QQuickWindow>
#include <QSGRendererInterface>

#include <cstdio>

#include <windows.h>
#include <psapi.h>

#include "cli.h"
#include "ipc.h"
#include "shell.h"

namespace {

// AZURIA_TRACE_MEMOIRE=1 : mémoire privée à chaque étape du démarrage (diagnostic).
void traceMemory(const char *step)
{
    if (!qEnvironmentVariableIsSet("AZURIA_TRACE_MEMOIRE"))
        return;
    PROCESS_MEMORY_COUNTERS_EX pmc{};
    pmc.cb = sizeof(pmc);
    GetProcessMemoryInfo(GetCurrentProcess(), reinterpret_cast<PROCESS_MEMORY_COUNTERS *>(&pmc), sizeof(pmc));
    qInfo("mémoire privée %6.1f Mo : %s", pmc.PrivateUsage / 1048576.0, step);
}

// L'exe est une application fenêtrée : pour la ligne de commande, on écrit dans la console qui l'a lancé.
void print(const QString &text, bool error = false)
{
    if (AttachConsole(ATTACH_PARENT_PROCESS)) {
        FILE *out = nullptr;
        freopen_s(&out, error ? "CONOUT$" : "CONOUT$", "w", error ? stderr : stdout);
        const QByteArray bytes = (text + u'\n').toUtf8();
        SetConsoleOutputCP(CP_UTF8);
        fwrite(bytes.constData(), 1, size_t(bytes.size()), error ? stderr : stdout);
        fflush(error ? stderr : stdout);
    }
}

} // namespace

int main(int argc, char *argv[])
{
    // D3D11 : le RHI de Qt passe par DirectComposition pour les fenêtres translucides (docs/techno.md).
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Direct3D11);
    QQuickWindow::setDefaultAlphaBuffer(true);

    traceMemory("début");
    QGuiApplication app(argc, argv);
    traceMemory("QGuiApplication");
    app.setApplicationName(QStringLiteral("Azuria"));
    app.setOrganizationName(QStringLiteral("Azuria"));
    app.setApplicationVersion(QStringLiteral(AZURIA_VERSION));
    app.setQuitOnLastWindowClosed(false); // le shell vit sans fenêtre ouverte (la galerie se ferme)

    const azuria::cli::Command command = azuria::cli::parse(app.arguments().mid(1));
    if (!command.isValid()) {
        print(command.error + QStringLiteral("\n\n") + azuria::cli::usage(), true);
        return 2;
    }
    if (command.group == QLatin1StringView("help")) {
        print(azuria::cli::usage());
        return 0;
    }
    if (command.group == QLatin1StringView("version")) {
        print(QStringLiteral("Azuria %1").arg(app.applicationVersion()));
        return 0;
    }
    if (!command.isRun()) {
        bool delivered = false;
        const azuria::ipc::Reply reply = azuria::ipc::send(command, 2000, &delivered);
        print(reply.message, !reply.ok);
        return reply.ok ? 0 : 1;
    }

    // Une seule instance (comme l'ancien shell) : le mutex est relâché par Windows à la sortie du processus.
    HANDLE mutex = CreateMutexW(nullptr, TRUE, L"Local\\Azuria.Qt");
    if (GetLastError() == ERROR_ALREADY_EXISTS) {
        print(QStringLiteral("Azuria tourne déjà."));
        return 0;
    }

    Shell shell;
    traceMemory("Shell construit");
    if (!shell.start()) {
        print(QStringLiteral("Le canal de commande d'Azuria est déjà pris."), true);
        return 1;
    }
    traceMemory("Shell démarré");
    QTimer::singleShot(5000, [] { traceMemory("5 s après"); });
    const int code = app.exec();
    if (mutex)
        CloseHandle(mutex);
    return code;
}

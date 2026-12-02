import QtQuick

// Racine du banc d'essai : par écran, un tiroir (au-dessus, avec le cadre dessiné par le compositeur) et une
// fenêtre de fond (dans le WorkerW, visible seulement pendant un changement de fond).
QtObject {
    id: root

    // Fond d'écran partagé par tous les écrans.
    property var wallpapers: Native.wallpapers()
    property int wallpaperIndex: 0
    readonly property string wallpaper: wallpapers.length > 0 ? wallpapers[wallpaperIndex % wallpapers.length] : ""

    // Au démarrage, Windows reçoit le fond choisi ; ensuite, chaque fenêtre de fond le lui donne après son fondu.
    Component.onCompleted: if (wallpaper !== "") Native.setSystemWallpaper(wallpaper)

    function nextWallpaper() {
        if (wallpapers.length > 0)
            wallpaperIndex = (wallpaperIndex + 1) % wallpapers.length
    }

    property Instantiator backgrounds: Instantiator {
        model: Qt.application.arguments.indexOf("--sans-fond") >= 0 ? [] : Qt.application.screens
        delegate: BackgroundController {
            required property var modelData
            targetScreen: modelData
            source: Qt.application.arguments.indexOf("--fond-vide") >= 0 ? "" : root.wallpaper
        }
    }

    property Instantiator frames: Instantiator {
        model: Qt.application.arguments.indexOf("--sans-cadre") >= 0 ? [] : Qt.application.screens
        delegate: DrawerWindow {
            required property var modelData
            targetScreen: modelData
            wallpaperName: root.wallpaper.split("/").pop()
            onNextWallpaperRequested: root.nextWallpaper()
            onQuitRequested: Qt.quit()
        }
    }
}

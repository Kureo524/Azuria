import QtQuick

// Racine du banc d'essai : un fond (dans le WorkerW) et un cadre (au-dessus) par écran.
QtObject {
    id: root

    // Fond d'écran partagé par tous les écrans.
    property var wallpapers: Native.wallpapers()
    property int wallpaperIndex: 0
    readonly property string wallpaper: wallpapers.length > 0 ? wallpapers[wallpaperIndex % wallpapers.length] : ""

    function nextWallpaper() {
        if (wallpapers.length > 0)
            wallpaperIndex = (wallpaperIndex + 1) % wallpapers.length
    }

    property Instantiator backgrounds: Instantiator {
        model: Qt.application.arguments.indexOf("--sans-fond") >= 0 ? [] : Qt.application.screens
        delegate: BackgroundWindow {
            required property var modelData
            targetScreen: modelData
            source: Qt.application.arguments.indexOf("--fond-vide") >= 0 ? "" : root.wallpaper
        }
    }

    property Instantiator frames: Instantiator {
        model: Qt.application.arguments.indexOf("--sans-cadre") >= 0 ? [] : Qt.application.screens
        delegate: FrameWindow {
            required property var modelData
            targetScreen: modelData
            wallpaperName: root.wallpaper.split("/").pop()
            onNextWallpaperRequested: root.nextWallpaper()
            onQuitRequested: Qt.quit()
        }
    }
}

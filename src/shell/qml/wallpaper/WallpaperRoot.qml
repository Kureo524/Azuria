import QtQuick

// Racine des fonds : un contrôleur de fondu par écran, recréé quand un écran est branché ou débranché.
QtObject {
    property Instantiator screens: Instantiator {
        model: Qt.application.screens
        delegate: WallpaperFade {}
    }
}

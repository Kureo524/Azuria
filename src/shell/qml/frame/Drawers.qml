import QtQuick

// Racine des tiroirs : un jeu de tiroirs par écran, recréé quand un écran est branché ou débranché. Le cadre
// lui-même est dessiné par le compositeur (FrameService, en C++).
QtObject {
    property Instantiator screens: Instantiator {
        model: Qt.application.screens
        delegate: ScreenDrawers {}
    }
}

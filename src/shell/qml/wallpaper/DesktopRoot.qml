import QtQuick
import Azuria.Native

// Une fenêtre de bureau par écran, seulement quand l'horloge ou le visualiseur est coché, et hors jeu.
QtObject {
    property Instantiator screens: Instantiator {
        active: Shell.desktopActive
        model: Qt.application.screens
        delegate: DesktopLayer {}
    }
}

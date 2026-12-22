import QtQuick

Rectangle {
    // Un nombre entier de pixels physiques : à 125 et 150 %, un filet d'un DIP ne s'étale pas sur deux pixels.
    height: Math.max(1, Math.round(Theme.stroke.width * Theme.dpr)) / Theme.dpr
    color: Qt.alpha(Theme.stroke.hairline, 0.7)
}

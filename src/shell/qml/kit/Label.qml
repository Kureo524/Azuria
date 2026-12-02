import QtQuick
import Azuria.Native

// Texte de la DA : Google Sans Flex, couleur onSurface par défaut, taille de l'échelle M3.
Text {
    color: Theme.onSurface
    font.family: Tokens.font.sans
    font.pixelSize: Tokens.font.bodyMedium
    elide: Text.ElideRight
}

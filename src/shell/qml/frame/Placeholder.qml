import QtQuick
import Azuria.Native

// Contenu provisoire d'un tiroir, en attendant la phase qui le remplit (docs/plan-refonte.md).
Item {
    id: root
    property string icon
    property string title
    property string phase

    anchors.fill: parent

    Column {
        anchors.centerIn: parent
        width: parent.width - 2 * Tokens.spacing.xxl
        spacing: Tokens.spacing.sm

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: root.icon
            size: 32
            fill: 1
            color: Theme.primary
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            text: root.title
            color: Theme.onSurface
            font.pixelSize: Tokens.font.titleLarge
            font.weight: Font.Medium
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: root.phase
            color: Theme.onSurfaceVariant
            font.pixelSize: Tokens.font.bodyMedium
        }
    }
}

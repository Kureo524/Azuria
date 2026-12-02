import QtQuick
import Azuria.Native

// La barre, sur l'écran principal seulement (docs/da.md §8), si elle est permanente (bar.persistent).
QtObject {
    property Instantiator screens: Instantiator {
        active: Frames.barWidth > 0
        model: Qt.application.screens
        delegate: QtObject {
            id: slot
            required property var modelData
            property var bar: null
            property Component component: Component { Bar {} }
            Component.onCompleted: if (Frames.isBarScreen(modelData))
                bar = component.createObject(null, { targetScreen: modelData })
            Component.onDestruction: if (bar) bar.destroy()
        }
    }
}

import QtQuick

// Menu contextuel satellite : les trois points quittent le slot, voyagent vers l'espace libre, puis s'étendent en un
// panneau indépendant. `progress` va de 0 (points dans le slot) à 1 (panneau ouvert) ; il est piloté par un ressort,
// donc interruptible et réversible.
Item {
    id: root
    property real progress: 0
    property real originX: 0
    property real originY: 0
    property real anchorX: 0       // bord gauche du panneau
    property real centerY: 0       // centre vertical du panneau
    property real panelW: 220
    property var entry: ({})
    signal actionTriggered(string action)

    readonly property real panelH: actions.y + actions.height + 8
    readonly property real travel: Math.min(1, progress / 0.35)
    readonly property real grow: Math.max(0, Math.min(1, (progress - 0.3) / 0.7))
    function lerp(a, b, k) { return a + (b - a) * k }

    visible: progress > 0.001
    Accessible.role: Accessible.PopupMenu
    Accessible.name: "Actions pour " + (entry.name || "")

    // Les trois points en voyage.
    Row {
        spacing: 3
        opacity: 1 - root.grow * 2
        x: root.lerp(root.originX, root.anchorX + 8, root.travel) - width / 2
        y: root.lerp(root.originY, root.centerY, root.travel) - height / 2
        Repeater {
            model: 3
            Rectangle { width: 3; height: 3; radius: 1.5; color: Ds.color.text.secondary }
        }
    }
    // Le panneau qui naît des points.
    Rectangle {
        id: panel
        readonly property real w: root.lerp(14, root.panelW, root.grow)
        readonly property real h: root.lerp(6, root.panelH, root.grow * root.grow * (3 - 2 * root.grow))
        x: root.anchorX
        y: root.centerY - h / 2
        width: w; height: h
        radius: root.lerp(3, Ds.radius.panel, root.grow)
        color: Shell.translucent ? Qt.alpha(Ds.color.surface.obsidian, Ds.material.translucent.tintOpacity)
                                 : Ds.color.surface.obsidian
        opacity: Math.min(1, root.grow * 4)
        clip: true

        Item {
            width: root.panelW; height: root.panelH
            opacity: Math.max(0, (root.grow - 0.6) / 0.4)
            Row {
                id: header
                x: 16; y: 14
                spacing: 12
                Image {
                    width: 28; height: 28
                    source: root.entry.icon ? Shell.iconBase + root.entry.icon + ".png" : ""
                    sourceSize: Qt.size(28 * Screen.devicePixelRatio, 28 * Screen.devicePixelRatio)
                    mipmap: true
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        width: root.panelW - 72
                        text: root.entry.name || ""
                        elide: Text.ElideRight
                        color: Ds.color.text.primary
                        font { family: "Inter"; pixelSize: Ds.type.entryTitle.size; weight: Font.Medium }
                        renderType: Text.NativeRendering
                    }
                    Text {
                        text: "Actions disponibles"
                        color: Ds.color.text.secondary
                        font { family: "Inter"; pixelSize: Ds.type.description.size }
                        renderType: Text.NativeRendering
                    }
                }
            }
            Rectangle { x: 16; y: header.y + header.height + 8; width: root.panelW - 32; height: 1; color: Ds.color.surface.steel }
            Column {
                id: actions
                x: 8; y: header.y + header.height + 17
                width: root.panelW - 16
                Repeater {
                    model: ["Ouvrir", "Exécuter en administrateur", "Ouvrir l'emplacement",
                            root.entry.favorite ? "Retirer des favoris" : "Ajouter aux favoris"]
                    Item {
                        id: action
                        required property string modelData
                        width: actions.width; height: 36
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: modelData
                        Rectangle {
                            anchors.fill: parent
                            radius: Ds.radius.control
                            color: actionHover.hovered ? Ds.color.state.hover : "transparent"
                            Behavior on color { ColorAnimation { duration: Ds.motionMs.hover } }
                        }
                        Text {
                            x: 12
                            anchors.verticalCenter: parent.verticalCenter
                            text: action.modelData
                            color: Ds.color.text.primary
                            font { family: "Inter"; pixelSize: Ds.type.body.size }
                            renderType: Text.NativeRendering
                        }
                        HoverHandler { id: actionHover }
                        TapHandler { onTapped: root.actionTriggered(action.modelData) }
                    }
                }
            }
        }
    }
}

import QtQuick
import Azuria.Native

// Bureaux virtuels de la barre (docs/plan-refonte.md, phase 4), par groupes de bar.workspaces (5) : 1-5, 6-10…,
// le groupe affiché est celui du bureau courant. Un bureau occupé a un fond tonal ; l'indicateur du bureau actif
// s'étire vers la cible puis se rétracte (docs/da.md §7) : le bord avant suit le ressort spatialFast, le bord
// arrière part ~80 ms plus tard. La molette change de bureau.
Item {
    id: root

    // Cases affichées : un groupe de bar.workspaces bureaux, celui du bureau courant.
    readonly property int count: Math.max(1, Frames.workspaces)
    readonly property int offset: Math.floor(Desktops.current / count) * count
    readonly property real slot: 28            // hauteur d'un bureau
    readonly property real pill: 28            // largeur de la colonne
    readonly property int current: Desktops.current - offset   // case du bureau courant dans le groupe

    implicitWidth: pill
    implicitHeight: count * slot

    // Bords de l'indicateur (en pixels, dans la colonne).
    property real edgeTop: current * slot
    property real edgeBottom: (current + 1) * slot
    property int shown: current

    // Changement de groupe : l'indicateur se place sans traverser la colonne.
    onOffsetChanged: {
        lead.stop()
        trail.stop()
        shown = current
        edgeTop = current * slot
        edgeBottom = (current + 1) * slot
    }

    onCurrentChanged: {
        if (current === shown)
            return
        const down = current > shown
        shown = current
        lead.stop()
        trail.stop()
        lead.property = down ? "edgeBottom" : "edgeTop"
        lead.to = down ? (current + 1) * slot : current * slot
        trailMove.property = down ? "edgeTop" : "edgeBottom"
        trailMove.to = down ? current * slot : (current + 1) * slot
        lead.start()
        trail.start()
    }
    NumberAnimation {
        id: lead
        target: root
        duration: Motion.duration("spatialFast")
        easing: Motion.spring("spatialFast")
    }
    SequentialAnimation {
        id: trail
        PauseAnimation { duration: Motion.scale > 0 ? 80 : 0 }
        NumberAnimation {
            id: trailMove
            target: root
            duration: Motion.duration("spatialFast")
            easing: Motion.spring("spatialFast")
        }
    }

    // Fond tonal des bureaux occupés.
    Repeater {
        model: root.count
        Rectangle {
            required property int index
            x: 0
            y: index * root.slot + 2
            width: root.pill
            height: root.slot - 4
            radius: width / 2
            color: Theme.secondaryContainer
            opacity: Windows.occupied.indexOf(root.offset + index) >= 0 ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Tokens.duration.short4 } }
        }
    }

    // L'indicateur du bureau actif.
    Rectangle {
        x: 0
        y: root.edgeTop + 2
        width: root.pill
        height: Math.max(root.pill - 4, root.edgeBottom - root.edgeTop - 4)
        radius: width / 2
        color: Theme.primary
        visible: root.current < root.count
    }

    // Numéros (point pour un bureau vide), au-dessus de tout.
    Repeater {
        model: root.count
        Item {
            id: cell
            required property int index
            y: index * root.slot
            width: root.pill
            height: root.slot
            readonly property bool active: index === root.current
            readonly property bool occupied: Windows.occupied.indexOf(root.offset + index) >= 0

            Text {
                anchors.centerIn: parent
                text: root.offset + cell.index + 1
                visible: cell.active || cell.occupied
                color: cell.active ? Theme.onPrimary : Theme.onSecondaryContainer
                font.family: Tokens.font.clock
                font.pixelSize: Tokens.font.labelMedium
                font.weight: Font.Medium
            }
            Rectangle {
                anchors.centerIn: parent
                visible: !cell.active && !cell.occupied
                width: 6; height: 6; radius: 3
                color: Theme.outline
            }
            MouseArea {
                anchors.fill: parent
                onClicked: Desktops.switchTo(root.offset + cell.index)
            }
        }
    }

    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            // D'un groupe à l'autre, sans créer de bureau au-delà du dernier groupe affiché.
            const step = event.angleDelta.y > 0 ? -1 : 1
            const last = Math.max(Desktops.count, root.offset + root.count) - 1
            const next = Math.max(0, Math.min(last, Desktops.current + step))
            if (next !== Desktops.current)
                Desktops.switchTo(next)
        }
    }
}
